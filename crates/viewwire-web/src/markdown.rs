//! Rich text as the subset of Markdown that a rich text field's value is
//! written in, and back: lines of styled text, each a paragraph, a
//! heading, a line of code, or an item of a list.
//!
//! Each line of the Markdown is one block, so that an empty line is an
//! empty paragraph and nothing is lost between the two forms: what
//! [`parse`] reads from what [`write`] wrote is what was written.

/// What a line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Title,
    Heading,
    Subheading,
    /// A line of a fenced code block, shown monospaced.
    Code,
    /// An item of a list marked with `*`.
    Bulleted,
    /// An item of a list marked with `-`.
    Dashed,
    Numbered,
    /// An item of a checklist, and whether it is checked.
    Check(bool),
}

impl BlockKind {
    pub fn is_list(self) -> bool {
        matches!(
            self,
            BlockKind::Bulleted | BlockKind::Dashed | BlockKind::Numbered | BlockKind::Check(_)
        )
    }
}

/// The styles of a run of text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub underline: bool,
}

/// A run of text of the same styles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub marks: Marks,
}

/// A line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: BlockKind,
    /// How deeply a list item is nested, from 0.
    pub depth: u32,
    pub spans: Vec<Span>,
}

impl Block {
    pub fn new(kind: BlockKind) -> Block {
        Block {
            kind,
            depth: 0,
            spans: Vec::new(),
        }
    }

    /// Adds text with `marks`, joining the last run if it has the same.
    pub fn push(&mut self, text: &str, marks: Marks) {
        if text.is_empty() {
            return;
        }
        match self.spans.last_mut() {
            Some(last) if last.marks == marks => last.text.push_str(text),
            _ => self.spans.push(Span {
                text: text.to_owned(),
                marks,
            }),
        }
    }

    /// The text without its styles.
    pub fn plain(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

/// The deepest a list item nests.
pub const MAX_DEPTH: u32 = 16;
const FENCE: &str = "```";

/// The blocks of `markdown`.
pub fn parse(markdown: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    // The fence that opened the code block the line is in, if it is in one.
    let mut fence: Option<usize> = None;
    for line in markdown.split('\n') {
        if let Some(length) = fence_length(line) {
            match fence {
                None => {
                    fence = Some(length);
                    continue;
                }
                // As in CommonMark, a fence at least as long closes it.
                Some(opened) if length >= opened => {
                    fence = None;
                    continue;
                }
                Some(_) => {}
            }
        }
        if fence.is_some() {
            let mut block = Block::new(BlockKind::Code);
            block.push(line, Marks::default());
            blocks.push(block);
            continue;
        }
        blocks.push(parse_line(line));
    }
    blocks
}

/// How many backticks `line` is, if it is a fence: three or more, and
/// nothing else.
fn fence_length(line: &str) -> Option<usize> {
    (line.len() >= FENCE.len() && line.bytes().all(|b| b == b'`')).then_some(line.len())
}

fn parse_line(line: &str) -> Block {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[indent..];
    let list = [
        ("- [ ] ", BlockKind::Check(false)),
        ("- [x] ", BlockKind::Check(true)),
        ("* ", BlockKind::Bulleted),
        ("- ", BlockKind::Dashed),
    ];
    for (marker, kind) in list {
        if let Some(text) = rest.strip_prefix(marker) {
            return inline(kind, (indent as u32 / 2).min(MAX_DEPTH), text);
        }
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0
        && let Some(text) = rest[digits..].strip_prefix(". ")
    {
        return inline(
            BlockKind::Numbered,
            (indent as u32 / 2).min(MAX_DEPTH),
            text,
        );
    }
    // Spaces before anything else are text.
    for (marker, kind) in [
        ("### ", BlockKind::Subheading),
        ("## ", BlockKind::Heading),
        ("# ", BlockKind::Title),
    ] {
        if let Some(text) = line.strip_prefix(marker) {
            return inline(kind, 0, text);
        }
    }
    inline(BlockKind::Paragraph, 0, line)
}

/// A block of `kind` whose text is the inline Markdown `text`.
fn inline(kind: BlockKind, depth: u32, text: &str) -> Block {
    let mut block = Block::new(kind);
    block.depth = depth;
    // The styles open, innermost last.
    let mut open: Vec<Mark> = Vec::new();
    let marks = |open: &[Mark]| Marks {
        bold: open.contains(&Mark::Bold),
        italic: open.contains(&Mark::Italic),
        strike: open.contains(&Mark::Strike),
        underline: open.contains(&Mark::Underline),
    };
    let mut rest = text;
    let mut plain = String::new();
    let flush = |plain: &mut String, block: &mut Block, open: &[Mark]| {
        block.push(plain, marks(open));
        plain.clear();
    };
    while let Some(c) = rest.chars().next() {
        if c == '\\'
            && let Some(next) = rest[1..].chars().next()
        {
            plain.push(next);
            rest = &rest[1 + next.len_utf8()..];
            continue;
        }
        if c == '*' {
            let run = rest.len() - rest.trim_start_matches('*').len();
            flush(&mut plain, &mut block, &open);
            let mut left = run;
            // Closes what is open, innermost first, then opens the rest:
            // bold before italic, as `write` does.
            while left > 0 {
                match open.last() {
                    Some(Mark::Italic) => {
                        open.pop();
                        left -= 1;
                    }
                    Some(Mark::Bold) if left >= 2 => {
                        open.pop();
                        left -= 2;
                    }
                    _ => break,
                }
            }
            while left > 0 {
                if left >= 2 && !open.contains(&Mark::Bold) {
                    open.push(Mark::Bold);
                    left -= 2;
                } else if !open.contains(&Mark::Italic) {
                    open.push(Mark::Italic);
                    left -= 1;
                } else {
                    plain.push_str(&"*".repeat(left));
                    left = 0;
                }
            }
            rest = &rest[run..];
            continue;
        }
        let toggles = [
            ("~~", Mark::Strike, Mark::Strike),
            ("<u>", Mark::Underline, Mark::Underline),
        ];
        if let Some((token, mark)) = toggles
            .iter()
            .find(|(token, _, _)| rest.starts_with(token))
            .map(|(token, mark, _)| (*token, *mark))
        {
            let opens = mark != Mark::Strike || !open.contains(&Mark::Strike);
            if opens && !open.contains(&mark) {
                flush(&mut plain, &mut block, &open);
                open.push(mark);
                rest = &rest[token.len()..];
                continue;
            }
        }
        let closers = [("~~", Mark::Strike), ("</u>", Mark::Underline)];
        if let Some((token, mark)) = closers
            .iter()
            .find(|(token, mark)| rest.starts_with(token) && open.contains(mark))
        {
            flush(&mut plain, &mut block, &open);
            open.retain(|other| other != mark);
            rest = &rest[token.len()..];
            continue;
        }
        plain.push(c);
        rest = &rest[c.len_utf8()..];
    }
    flush(&mut plain, &mut block, &open);
    block
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    Strike,
    Underline,
}

impl Mark {
    const ORDER: [Mark; 4] = [Mark::Bold, Mark::Italic, Mark::Strike, Mark::Underline];

    fn of(self, marks: Marks) -> bool {
        match self {
            Mark::Bold => marks.bold,
            Mark::Italic => marks.italic,
            Mark::Strike => marks.strike,
            Mark::Underline => marks.underline,
        }
    }

    fn opener(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::Strike => "~~",
            Mark::Underline => "<u>",
        }
    }

    fn closer(self) -> &'static str {
        match self {
            Mark::Underline => "</u>",
            other => other.opener(),
        }
    }
}

/// The Markdown of `blocks`.
pub fn write(blocks: &[Block]) -> String {
    let mut lines: Vec<String> = Vec::new();
    // The fence of the code block being written, if one is.
    let mut fence: Option<String> = None;
    // The number of the next item of a numbered list, at each depth.
    let mut numbers: Vec<u32> = Vec::new();
    for (index, block) in blocks.iter().enumerate() {
        let code = block.kind == BlockKind::Code;
        if code != fence.is_some() {
            if let Some(fence) = fence.take() {
                lines.push(fence);
            } else {
                // Longer than any line of the block that is only
                // backticks, so that such a line is code, not its end.
                let longest = blocks[index..]
                    .iter()
                    .take_while(|block| block.kind == BlockKind::Code)
                    .filter_map(|block| fence_length(&block.plain()))
                    .max()
                    .map_or(FENCE.len(), |longest| longest + 1);
                let opening = "`".repeat(longest);
                lines.push(opening.clone());
                fence = Some(opening);
            }
        }
        if code {
            lines.push(block.plain());
            continue;
        }
        let depth = block.depth.min(MAX_DEPTH) as usize;
        if block.kind == BlockKind::Numbered {
            numbers.truncate(depth + 1);
            numbers.resize(depth + 1, 0);
            numbers[depth] += 1;
        } else if block.kind.is_list() {
            numbers.truncate(depth);
        } else {
            numbers.clear();
        }
        let indent = "  ".repeat(depth);
        let prefix = match block.kind {
            BlockKind::Paragraph | BlockKind::Code => String::new(),
            BlockKind::Title => "# ".to_owned(),
            BlockKind::Heading => "## ".to_owned(),
            BlockKind::Subheading => "### ".to_owned(),
            BlockKind::Bulleted => format!("{indent}* "),
            BlockKind::Dashed => format!("{indent}- "),
            BlockKind::Numbered => format!("{indent}{}. ", numbers[depth]),
            BlockKind::Check(false) => format!("{indent}- [ ] "),
            BlockKind::Check(true) => format!("{indent}- [x] "),
        };
        let text = write_inline(&block.spans);
        // A paragraph that would read as something else starts with an
        // escape.
        // So does a dashed item that would read as a checklist's.
        let guarded = match block.kind {
            BlockKind::Paragraph => needs_guard(&text),
            BlockKind::Dashed => text.starts_with("[ ] ") || text.starts_with("[x] "),
            _ => false,
        };
        let mut text = if guarded { format!("\\{text}") } else { text };
        // A paragraph that starts with italic text that starts with a
        // space would read as a bulleted item: the space is escaped, as
        // the `*` cannot be.
        let indent = text.len() - text.trim_start_matches(' ').len();
        if block.kind == BlockKind::Paragraph && text[indent..].starts_with("* ") {
            text.insert(indent + 1, '\\');
        }
        lines.push(prefix + &text);
    }
    lines.extend(fence);
    lines.join("\n")
}

/// Whether a paragraph's text would be read as a block of another kind:
/// a heading, a fence, or a list item, which may be indented. A `*` is
/// escaped already.
fn needs_guard(text: &str) -> bool {
    let trimmed = text.trim_start_matches(' ');
    let digits = trimmed.len()
        - trimmed
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .len();
    text.starts_with('#')
        || text == FENCE
        || trimmed.starts_with("- ")
        || (digits > 0 && trimmed[digits..].starts_with(". "))
}

fn write_inline(spans: &[Span]) -> String {
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    for span in spans {
        // The marks are always open in the order of `Mark::ORDER`, bold
        // outside italic, which is how `parse` reads a run of `*`: italic
        // text that turns bold too closes its `*` and opens `***`, since
        // `*a**b***` would read as italic alone. So what is open is kept
        // as far as it is the start of what the span needs, and the rest
        // is closed from the innermost out and opened again.
        let wanted: Vec<Mark> = Mark::ORDER
            .into_iter()
            .filter(|mark| mark.of(span.marks))
            .collect();
        let kept = open
            .iter()
            .zip(&wanted)
            .take_while(|(open, wanted)| open == wanted)
            .count();
        for mark in open.drain(kept..).rev() {
            out.push_str(mark.closer());
        }
        for &mark in &wanted[kept..] {
            out.push_str(mark.opener());
            open.push(mark);
        }
        escape(&span.text, &mut out);
    }
    for mark in open.into_iter().rev() {
        out.push_str(mark.closer());
    }
    out
}

fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        if matches!(c, '\\' | '*' | '~' | '<' | '`') {
            out.push('\\');
        }
        out.push(c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(markdown: &str) {
        assert_eq!(write(&parse(markdown)), markdown, "{markdown:?}");
    }

    #[test]
    fn every_kind_of_line_survives() {
        round_trip(
            "# Trip\n## Packing\n### Clothes\nTake a coat.\n\n```\nlet x = 1;\n  indented\n```\n\
             * shirt\n  * blue\n- dashed\n1. first\n2. second\n  1. nested\n- [ ] passport\n- [x] tickets",
        );
    }

    #[test]
    fn styles_survive() {
        round_trip("**bold** *italic* ~~struck~~ <u>under</u>");
        round_trip("***both*** and **bold *then italic***");
        round_trip("**~~<u>all</u>~~**");
        let all = parse("<u>**~~all~~**</u>");
        let marks = all[0].spans[0].marks;
        assert!(marks.bold && marks.strike && marks.underline && !marks.italic);
        let blocks = parse("**a*b*** c");
        let spans = &blocks[0].spans;
        assert_eq!(spans.len(), 3);
        assert!(spans[0].marks.bold && !spans[0].marks.italic);
        assert!(spans[1].marks.bold && spans[1].marks.italic);
        assert_eq!(spans[2].text, " c");
    }

    #[test]
    fn adjacent_dashed_and_bulleted_lists_stay_apart() {
        let markdown = "- dash\n* bullet\n- dash again";
        round_trip(markdown);
        let kinds: Vec<_> = parse(markdown).iter().map(|block| block.kind).collect();
        assert_eq!(
            kinds,
            [BlockKind::Dashed, BlockKind::Bulleted, BlockKind::Dashed]
        );
    }

    #[test]
    fn underline_is_the_only_html() {
        let blocks = parse("<u>yes</u> <b>no</b>");
        assert!(blocks[0].spans[0].marks.underline);
        assert_eq!(blocks[0].spans[1].text, " <b>no</b>");
        assert!(!blocks[0].spans[1].marks.underline);
    }

    #[test]
    fn text_that_looks_like_markup_is_escaped() {
        let mut block = Block::new(BlockKind::Paragraph);
        block.push("# not a title, 2 * 3 < 4 ~~ \\", Marks::default());
        let mut list = Block::new(BlockKind::Paragraph);
        list.push("- not a list", Marks::default());
        let mut number = Block::new(BlockKind::Paragraph);
        number.push("1. not numbered", Marks::default());
        let mut indented = Block::new(BlockKind::Paragraph);
        indented.push("  - nor this", Marks::default());
        let blocks = vec![block, list, number, indented];
        let markdown = write(&blocks);
        assert_eq!(parse(&markdown), blocks, "{markdown}");
    }

    /// Code holds no styles, so a line made code drops them, as the field
    /// does to what it draws (see blocks.rs); styles of text in a heading
    /// survive, though bold is drawn as the heading is.
    #[test]
    fn code_holds_no_styles_and_headings_hold_them() {
        let mut code = Block::new(BlockKind::Code);
        code.push("x ", Marks::default());
        let bold = Marks {
            bold: true,
            ..Marks::default()
        };
        code.push("y", bold);
        assert_eq!(write(&[code]), "```\nx y\n```");
        assert_eq!(parse("```\nx **y**\n```")[0].plain(), "x **y**");
        round_trip("# x **y**\n## *a* ~~b~~ <u>c</u>");
    }

    #[test]
    fn the_reported_lines_survive() {
        // What the field gives once a checklist on a title and a list on
        // one line of a title of two make what the Markdown can say.
        round_trip("# T\n- [ ] a");
        round_trip("# T\n# a\n* b");
    }

    #[test]
    fn numbers_restart_after_another_block() {
        let mut blocks = parse("1. a\n1. b\nx\n7. c");
        assert_eq!(write(&blocks), "1. a\n2. b\nx\n1. c");
        blocks.truncate(1);
        assert_eq!(write(&blocks), "1. a");
    }

    /// Rich text that each read back as something else.
    #[test]
    fn what_once_read_back_otherwise_survives() {
        let line = |kind, spans: &[(&str, Marks)]| {
            let mut block = Block::new(kind);
            for (text, marks) in spans {
                block.push(text, *marks);
            }
            block
        };
        let italic = Marks {
            italic: true,
            ..Marks::default()
        };
        let both = Marks {
            bold: true,
            ..italic
        };
        let plain = Marks::default();
        for blocks in [
            // Italic text that turns bold too lost its bold.
            vec![line(BlockKind::Paragraph, &[("a", italic), ("b", both)])],
            // A dashed item read as a checklist's.
            vec![line(BlockKind::Dashed, &[("[x] done", plain)])],
            // Italic text that starts with a space read as a bulleted item.
            vec![line(BlockKind::Paragraph, &[(" a", italic)])],
            // A line of code of backticks alone ended the code.
            vec![
                line(BlockKind::Code, &[("```", plain)]),
                line(BlockKind::Code, &[("````", plain)]),
                line(BlockKind::Paragraph, &[("after", plain)]),
            ],
        ] {
            let markdown = write(&blocks);
            assert_eq!(parse(&markdown), blocks, "{markdown:?}");
        }
        assert_eq!(parse("````\n```\n````")[0].plain(), "```");
    }

    /// SplitMix64, for the documents of the next test, from a fixed seed
    /// so that a failure is the same on every run.
    struct Random(u64);

    impl Random {
        fn below(&mut self, n: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) % n as u64) as usize
        }
    }

    /// Text made mostly of what Markdown reads as markup.
    fn random_text(random: &mut Random) -> String {
        const PIECES: [&str; 22] = [
            "a", " ", "  ", "*", "**", "~", "~~", "<u>", "</u>", "<", "\\", "`", "```", "#", "# ",
            "- ", "* ", "1. ", "[ ] ", "[x] ", ".", "é",
        ];
        (0..random.below(5))
            .map(|_| PIECES[random.below(PIECES.len())])
            .collect()
    }

    fn random_block(random: &mut Random) -> Block {
        const KINDS: [BlockKind; 10] = [
            BlockKind::Paragraph,
            BlockKind::Title,
            BlockKind::Heading,
            BlockKind::Subheading,
            BlockKind::Code,
            BlockKind::Bulleted,
            BlockKind::Dashed,
            BlockKind::Numbered,
            BlockKind::Check(false),
            BlockKind::Check(true),
        ];
        let mut block = Block::new(KINDS[random.below(KINDS.len())]);
        if block.kind.is_list() {
            block.depth = random.below(3) as u32;
        }
        for _ in 0..random.below(4) {
            let marks = if block.kind == BlockKind::Code {
                Marks::default()
            } else {
                Marks {
                    bold: random.below(2) == 0,
                    italic: random.below(2) == 0,
                    strike: random.below(2) == 0,
                    underline: random.below(2) == 0,
                }
            };
            block.push(&random_text(random), marks);
        }
        block
    }

    /// What [`parse`] reads from what [`write`] wrote is what was written,
    /// for documents of every kind of line holding text that looks like
    /// markup.
    #[test]
    fn random_documents_survive_a_round_trip() {
        /// Picked: many documents of every kind of line, in well under a
        /// second.
        const DOCUMENTS: usize = 3_000;
        let mut random = Random(0x3a7c_d0c5);
        for case in 0..DOCUMENTS {
            let blocks: Vec<Block> = (0..random.below(6) + 1)
                .map(|_| random_block(&mut random))
                .collect();
            let markdown = write(&blocks);
            assert_eq!(parse(&markdown), blocks, "case {case}: {markdown:?}");
        }
    }
}
