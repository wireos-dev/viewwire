# What a rich text field's commands do to its lines

A rich text field is a `contenteditable` element whose value is Markdown
([design decision 31](design-decisions.md#31-text-fields-are-edited-by-the-displays-own-controls)).
An app's commands, such as `heading` or `checklist`, and the keyboard's
shortcuts are the browser's own editing commands, so that they join its
undo history. The browser's commands were made for HTML, which can nest
one block in another; the Markdown cannot. This document says what each
command does to the lines it applies to, what the browser did instead
in v0.9.1, and how the combinations are tested.

## The rules

A line is one block, as in Apple Notes: a title, a heading, a
subheading, body text, a line of code (monospaced), or an item of one
kind of list, bulleted, dashed, numbered, or a checklist.
`crates/viewwire-web/src/blocks.rs` decides what a command does, apart
from the page, and its tests run natively; `rich.rs` does it with the
browser's commands.

| Command | On the lines the selection touches |
|---|---|
| Title, Heading, Subheading, Body, Monospaced | Takes them out of their lists, then makes each a line of that block |
| A list | Takes them out of it if all are its items; otherwise makes body text of the headings and code among them, then makes them all its items |
| Bold, Italic, Underline, Strikethrough | Toggles the style, where a line can show it and has it not already: nowhere in code, and bold nowhere in a heading. On lines that are all such, it does nothing |
| Indent, Outdent, Undo, Redo | As the browser does them |

And after every command:

- Each line is a block of its own. The browser makes one block of
  several lines that it gives a block at once, `<h1>a<br>b</h1>`, which
  the Markdown reads as two titles; the field splits it into
  `<h1>a</h1><h1>b</h1>`, as it builds the same Markdown.
- Code holds no styles: Markdown's fenced code cannot, so a line made
  monospaced loses them, with the browser's `removeFormat`, so that undo
  gives them back.
- A heading holds no weight of the browser's: the browser takes bold
  away from text that is bold because it is in a heading by setting
  `font-weight: normal` on it, which the Markdown cannot say. Bold kept
  from body text that became a heading is drawn as the heading is
  (`display.css`), and shows again when the line is body text again.

## What was wrong

Found in Notes on v0.9.1, and by the matrix below, in Chromium and
WebKit alike:

1. **A list in a heading.** The checklist on a title line made
   `<h1><ul><li>…</li></ul></h1>`: the item was drawn as large and as
   bold as the title, and the Markdown read an empty title before it,
   `# \n- [ ] a`. Every list did so on every heading and on code. The
   browser's list commands keep the block they find around the line.
   Fixed by making the line body text first.
2. **A block in a heading.** The title on two lines made one `<h1>` of
   both, with a `<br>` between them. Body on the second then made
   `<h1>a<br><div>b</div></h1>`: the Markdown said body text, and the
   line was drawn bold as the title. A list on it went into the title
   too, and Bold could not take the bold away, since the browser saw
   bold text and set it normal in a way the Markdown cannot say. This is
   the report "body, then a list, makes the text bold, and it cannot be
   made normal again". Fixed by splitting such blocks into one block a
   line before and after each command.
3. **A line break in a span read as nothing.** The browser takes lines
   out of a list into `<span>a<br></span><span>b</span>`. The reader took
   a `<br>` that ends its span for the one that only holds an empty line
   open, and read `ab`. It now looks for what follows in the whole line.
4. **Styles in code.** Bold made monospaced was drawn bold and kept as
   plain code, so it vanished when the note was opened again. A style in
   code now does nothing, and code made from styled text loses its
   styles.
5. **Bold in a heading.** Bold on text in a heading set it
   `font-weight: normal`, drawn thin and read as nothing, so the
   Markdown did not change. Bold now does nothing in a heading.
6. **Lists of two markers.** A bulleted list on a bulleted item and a
   dashed one took both out of the list in WebKit, which looked only at
   the list the selection started in. Both are now made items of it.
7. **An empty block left behind.** Chromium leaves
   `<div><span></span></div>` after lines it takes out of a block, which
   takes no room and was read as an empty line at the end of the note.
   A block with neither text nor a line break is now no line.
8. **Lists left only where the selection started.** A block command
   took the lines out of their lists only if the selection started in
   a list item, and ran the browser's list command on the whole
   selection: a title on body text and a bulleted item made
   `<h1>a<ul><li>b</li></ul></h1>`. Each list is now left on its own,
   with the selection narrowed to its part in it.
9. **Lines out of order.** The browser's `formatBlock` on a selection
   that holds a line of the block it makes skips that line and gathers
   the others into one block where the first of them was: body on a
   title, body text, and code put the code before the body text. The
   block is now given to each run of lines not of it, from the last.

## The matrix

`scripts/test-rich-text.py` in the `wireos` repository runs it in Notes,
in Chromium and WebKit with Playwright. After each step it checks the
Markdown the display gave the app, and that what the editor draws, each
run of text's font, weight, size, decorations, color, and list, is what
the display draws when it builds that Markdown; after the last, that the
note opened again holds the same Markdown and is drawn the same.

- **One line, `matrix: A to B, with S`**: a line made block A, a word of
  it styled S, the line made B, the style toggled, and the line made A
  again. All 9 blocks to all 9, 81 scenarios, the four styles taking
  turns so that each meets every block on both sides. In three variants:
  the toolbar with the pointer, with touch, and the keyboard's shortcuts
  as on a Mac, where there is one (strikethrough has none), in both
  engines: 486 runs.
- **Four kinds, `lines of four kinds, then B on all`**: a title, body
  text with a bold word, a bulleted item, and code selected together and
  made B twice. The one case the matrix leaves out, a selection across
  blocks of several kinds, which found causes 8 and 9; 9 scenarios, with
  the pointer, in both engines, 18 runs, which run without `--matrix`.
- **Two lines, `two lines: A, then B on one`**: two lines made A at once,
  B on the second, B on the first, and both made A again at once. All 9
  by 9, 81 scenarios, with the pointer, in both engines: 162 runs.

On 2027-01-01 the whole suite with the matrix, 890 runs, passed, but
for two in WebKit: the scenario known to fail there, of undo after a
list made from typed Markdown (see the TODO list), and one two-line run
that timed out while five runs of the suite shared the machine, and
passed when run again alone.

After causes 8 and 9 were fixed, the suite without the matrix, with the
four kinds, passed but for the scenario known to fail in WebKit, 267 of
268 runs; the matrix with the four kinds passed 673 of 674 runs, and
the one left, a two-line run in WebKit that timed out before the note
was opened, passed three times of three when run again alone.

Before the fixes, nearly every one-line scenario with a heading or code
on either side failed, in both engines, for causes 1, 4, and 5; with
those fixed, the two-line scenarios found causes 2, 3, 6, and 7.

A scenario takes about 5 seconds in WebKit and 10 in Chromium, which
draws in software here, so the one-line matrix takes about 7 and 14
minutes a variant. They run only with `--matrix`; with it,
`-k matrix:` or `-k "two lines:"` runs one of them, `-k "matrix: title"`
one row, and `--variant mouse` one variant.

## Not covered

- Nested lists, and lines next to a list of another kind, beyond the
  scenarios written for them.
- Undo after a command that split a block or took styles out of one:
  the splitting and the weights are changes of the page's own, outside
  the browser's undo history, as the marking of lists already was.
- The behavior of Apple Notes, which the rules follow, was not checked
  on a device for each combination; see
  [open question 13](open-questions.md#13-what-do-a-heading-and-code-do-with-a-style-and-a-list).
