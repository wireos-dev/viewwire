//! Text content of a layer. The display lays the text out in the layer's
//! frame with its own fonts, so the app chooses a frame and an alignment
//! rather than measuring the text, or gives a cell width, which puts the
//! text on a grid whatever the fonts.

use viewwire_protocol::v1;

pub use viewwire_protocol::v1::{HorizontalAlignment, VerticalAlignment};

/// A font request. The display uses the closest font it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    /// A family name, or `sans-serif`, `serif`, or `monospace`. Only ASCII
    /// letters, digits, spaces, and hyphens, at most 64 bytes.
    pub family: String,
    /// Em size in logical pixels, greater than 0 and at most 1024.
    pub size: f32,
    /// 1 to 1000; 400 is regular and 700 bold.
    pub weight: u32,
    pub italic: bool,
}

impl Font {
    /// A regular, upright font.
    pub fn new(family: &str, size: f32) -> Font {
        Font {
            family: family.to_owned(),
            size,
            weight: 400,
            italic: false,
        }
    }

    pub fn weight(mut self, weight: u32) -> Font {
        self.weight = weight;
        self
    }

    pub fn italic(mut self) -> Font {
        self.italic = true;
        self
    }
}

impl Default for Font {
    fn default() -> Self {
        Font::new("sans-serif", 16.0)
    }
}

/// A single line of text, placed in its layer's frame by alignment and
/// clipped to it. By default it is left-aligned and vertically centered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Text {
    pub content: String,
    pub font: Font,
    pub horizontal_alignment: HorizontalAlignment,
    pub vertical_alignment: VerticalAlignment,
    /// For monospaced text, such as a terminal's: the width of a cell in
    /// logical pixels, at a multiple of which the display places each
    /// grapheme cluster, two cells for a wide character, whatever font
    /// each glyph comes from. 0, the default, lays the text out with the
    /// font's own advances. At most 1024.
    pub cell_width: f32,
    /// The height of a cell of fixed-pitch text in logical pixels: the
    /// line box, with the font centered in it, in which the display draws
    /// box drawing, block elements, and Braille to the cell's edges. 0,
    /// the default, is the font's line box. Only with a cell width; at
    /// most 1024.
    pub cell_height: f32,
    /// Whether the display reports the size the text takes, to
    /// [`SceneGraphApp::text_size`](crate::SceneGraphApp::text_size).
    pub report_size: bool,
}

impl Text {
    pub fn new(content: &str) -> Text {
        Text {
            content: content.to_owned(),
            ..Text::default()
        }
    }

    pub fn font(mut self, font: Font) -> Text {
        self.font = font;
        self
    }

    pub fn align(mut self, horizontal: HorizontalAlignment) -> Text {
        self.horizontal_alignment = horizontal;
        self
    }

    pub fn align_vertically(mut self, vertical: VerticalAlignment) -> Text {
        self.vertical_alignment = vertical;
        self
    }

    /// Puts the text on a grid of cells `width` logical pixels wide; see
    /// [`Text::cell_width`].
    pub fn cell_width(mut self, width: f32) -> Text {
        self.cell_width = width;
        self
    }

    /// Makes the cells of fixed-pitch text `height` logical pixels high;
    /// see [`Text::cell_height`].
    pub fn cell_height(mut self, height: f32) -> Text {
        self.cell_height = height;
        self
    }

    /// Asks the display to report the size the text takes; see
    /// [`Text::report_size`].
    pub fn report_size(mut self) -> Text {
        self.report_size = true;
        self
    }

    pub(crate) fn into_message(self) -> v1::Text {
        v1::Text {
            content: self.content,
            font: Some(v1::Font {
                family: self.font.family,
                size: self.font.size,
                weight: self.font.weight,
                italic: self.font.italic,
            }),
            horizontal_alignment: self.horizontal_alignment.into(),
            vertical_alignment: self.vertical_alignment.into(),
            cell_width: self.cell_width,
            cell_height: self.cell_height,
            report_size: self.report_size,
        }
    }
}

#[cfg(test)]
mod tests {
    use viewwire_display::Scene;

    use crate::{Props, SceneProxy, rect};

    use super::*;

    #[test]
    fn fixed_pitch_text_that_asks_for_its_size_is_measured() {
        let mut ui = SceneProxy::new();
        let text = Text::new("ls 中")
            .font(Font::new("monospace", 15.0))
            .cell_width(9.0)
            .cell_height(18.0)
            .report_size();
        let layer = ui.create_layer(Props::new().frame(rect(0.0, 0.0, 90.0, 18.0)).text(text));
        ui.set_root(layer);
        let mut scene = Scene::new();
        scene.apply(&ui.take_transaction().unwrap(), 0.0).unwrap();
        let measure = scene.texts_to_measure();
        assert_eq!(measure.len(), 1);
        let (id, text) = &measure[0];
        assert_eq!((*id, text.cell_width), (layer.get(), Some(9.0)));
        assert_eq!(text.fixed_pitch_width(), Some(45.0));
        assert_eq!(text.cell_height, Some(18.0));
    }
}
