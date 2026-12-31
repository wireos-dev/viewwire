//! Text and fonts.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthChar;

use super::*;

/// Longest allowed text content, in UTF-8 bytes.
pub const MAX_TEXT_BYTES: usize = 4096;
/// Longest allowed font family name, in bytes.
pub const MAX_FAMILY_BYTES: usize = 64;
/// Largest allowed font size, in logical pixels.
pub const MAX_FONT_SIZE: f32 = 1024.0;
/// Largest allowed cell width, and cell height, of fixed-pitch text, in
/// logical pixels.
pub const MAX_CELL_WIDTH: f32 = 1024.0;

/// Horizontal placement of text in its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HorizontalAlignment {
    #[default]
    Left,
    Center,
    Right,
}

/// Vertical placement of the text's line box in its frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VerticalAlignment {
    #[default]
    Middle,
    Top,
    Bottom,
}

/// A validated font request.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// A family name or a generic family; never empty. Contains only ASCII
    /// letters, digits, spaces, and hyphens.
    pub family: String,
    /// Em size in logical pixels, greater than 0.
    pub size: f32,
    /// 1 to 1000.
    pub weight: u32,
    pub italic: bool,
}

/// The size of a font that says none: 16, the default font size of
/// browsers.
const DEFAULT_FONT_SIZE: f32 = 16.0;
/// The weight of a font that says none: 400, CSS's `normal`.
const DEFAULT_FONT_WEIGHT: u32 = 400;

impl Default for Font {
    fn default() -> Self {
        Font {
            family: "sans-serif".to_owned(),
            size: DEFAULT_FONT_SIZE,
            weight: DEFAULT_FONT_WEIGHT,
            italic: false,
        }
    }
}

impl TryFrom<&v1::Font> for Font {
    type Error = Error;

    fn try_from(font: &v1::Font) -> Result<Self, Error> {
        let family = if font.family.is_empty() {
            "sans-serif".to_owned()
        } else {
            let allowed = |c: char| c.is_ascii_alphanumeric() || c == ' ' || c == '-';
            if font.family.len() > MAX_FAMILY_BYTES || !font.family.chars().all(allowed) {
                return Err(Error::InvalidFontFamily);
            }
            font.family.clone()
        };
        let size = finite(font.size, "font size")?;
        let size = if size == 0.0 { DEFAULT_FONT_SIZE } else { size };
        if !(size > 0.0 && size <= MAX_FONT_SIZE) {
            return Err(Error::OutOfRange("font size"));
        }
        let weight = match font.weight {
            0 => DEFAULT_FONT_WEIGHT,
            1..=1000 => font.weight,
            _ => return Err(Error::OutOfRange("font weight")),
        };
        Ok(Font {
            family,
            size,
            weight,
            italic: font.italic,
        })
    }
}

/// Validated text content of a layer. Never empty: a layer without text has
/// no `Text` at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: String,
    pub font: Font,
    pub horizontal_alignment: HorizontalAlignment,
    pub vertical_alignment: VerticalAlignment,
    /// The width of a cell, in logical pixels, for fixed-pitch text, which
    /// the display places on a grid of cells; see [`cells`]. `None` lays
    /// the text out with the font's own advances. Never 0.
    pub cell_width: Option<f32>,
    /// The height of a cell of fixed-pitch text, in logical pixels: its
    /// line box. `None` makes it the font's line box. Never 0, and only
    /// with a cell width.
    pub cell_height: Option<f32>,
    /// Whether the app asked the display to report the size of the text;
    /// see [`Scene::texts_to_measure`](crate::Scene::texts_to_measure).
    pub report_size: bool,
}

impl Text {
    /// How wide fixed-pitch text is, in logical pixels: as wide as its
    /// cells, whatever its fonts. `None` for text without a cell width,
    /// whose width only its fonts tell.
    pub fn fixed_pitch_width(&self) -> Option<f32> {
        let cell_width = self.cell_width?;
        let cells = cells(&self.content).map(|cell| cell.cells).sum::<u32>();
        Some(cells as f32 * cell_width)
    }
}

/// A grapheme cluster of fixed-pitch text and the cells it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell<'a> {
    /// The cluster.
    pub cluster: &'a str,
    /// The first cell it takes, counted from 0.
    pub column: u32,
    /// How many cells it takes: 2 for a wide character, else 1.
    pub cells: u32,
}

/// The grapheme clusters of `content` on a grid of cells, as fixed-pitch
/// text places them: each at the next cell, taking two cells if its first
/// character has the East_Asian_Width W or F, and otherwise one.
pub fn cells(content: &str) -> impl Iterator<Item = Cell<'_>> {
    content.graphemes(true).scan(0, |column, cluster| {
        let first = cluster.chars().next().unwrap_or(' ');
        let cells = if first.width() == Some(2) { 2 } else { 1 };
        let cell = Cell {
            cluster,
            column: *column,
            cells,
        };
        *column += cells;
        Some(cell)
    })
}

/// Converts a `Text` message: `None` if it has no content, which removes
/// the text. The result is shared because the draw list refers to it.
pub(crate) fn text_from_message(text: &v1::Text) -> Result<Option<Arc<Text>>, Error> {
    if text.content.len() > MAX_TEXT_BYTES {
        return Err(Error::OutOfRange("text length"));
    }
    if text.content.is_empty() {
        return Ok(None);
    }
    let font = text.font.as_ref().map(Font::try_from).transpose()?;
    // Unknown alignment values, from a newer protocol version, fall back to
    // the default.
    let horizontal_alignment = match v1::HorizontalAlignment::try_from(text.horizontal_alignment) {
        Ok(v1::HorizontalAlignment::Center) => HorizontalAlignment::Center,
        Ok(v1::HorizontalAlignment::Right) => HorizontalAlignment::Right,
        _ => HorizontalAlignment::Left,
    };
    let vertical_alignment = match v1::VerticalAlignment::try_from(text.vertical_alignment) {
        Ok(v1::VerticalAlignment::Top) => VerticalAlignment::Top,
        Ok(v1::VerticalAlignment::Bottom) => VerticalAlignment::Bottom,
        _ => VerticalAlignment::Middle,
    };
    let cell_width = finite(text.cell_width, "cell width")?;
    if !(0.0..=MAX_CELL_WIDTH).contains(&cell_width) {
        return Err(Error::OutOfRange("cell width"));
    }
    let cell_height = finite(text.cell_height, "cell height")?;
    if !(0.0..=MAX_CELL_WIDTH).contains(&cell_height) || (cell_height > 0.0 && cell_width == 0.0) {
        return Err(Error::OutOfRange("cell height"));
    }
    Ok(Some(Arc::new(Text {
        content: text.content.clone(),
        font: font.unwrap_or_default(),
        horizontal_alignment,
        vertical_alignment,
        cell_width: (cell_width > 0.0).then_some(cell_width),
        cell_height: (cell_height > 0.0).then_some(cell_height),
        report_size: text.report_size,
    })))
}
