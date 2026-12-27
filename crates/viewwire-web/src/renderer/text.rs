//! Text, rasterized by the browser into an offscreen 2D canvas as a white
//! coverage mask, then uploaded by a renderer as a mipmapped texture and
//! drawn tinted with the text color, so that animating the color never
//! rasterizes again. Textures are cached by content, font, and pixel
//! density, and freed when a frame no longer uses them.

use std::collections::HashMap;

use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use viewwire_display::Cell;
use viewwire_display::box_drawing::{self, Segment, Shape};

use super::frame::{Grid, TextSize, TextSource};

/// Upper bound on the size of a text texture in device pixels; text beyond
/// it is cut off.
const MAX_TEXT_TEXTURE: u32 = 4096;

/// An offscreen 2D canvas that text is drawn into.
pub struct Rasterizer {
    pub canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

impl Rasterizer {
    pub fn new() -> Result<Self, JsValue> {
        let (canvas, context) = canvas_2d()?;
        Ok(Rasterizer { canvas, context })
    }

    /// Whether the canvas's context was lost, as happens when the GPU
    /// process restarts: it then draws nothing until the browser restores
    /// it.
    pub fn is_lost(&self) -> bool {
        is_context_lost(&self.context)
    }

    /// Draws `content` in white into the canvas, resized to fit it, or
    /// returns `None` if it has no visible size.
    pub fn rasterize(&self, content: &str, css_font: &str) -> Option<TextSize> {
        let context = &self.context;
        let line = measure(context, content, css_font)?;
        let Line {
            advance, ascent, ..
        } = line;
        // Room for glyphs that reach past their advance, such as italics.
        let padding = line.overhang_left.ceil() + 1.0;
        let width = ((padding + advance + line.overhang_right).ceil() + 1.0) as u32;
        let height = line.height();
        if advance <= 0.0 || height == 0 {
            return None;
        }
        let width = width.min(MAX_TEXT_TEXTURE);
        let height = height.min(MAX_TEXT_TEXTURE);

        // Resizing a canvas clears it and resets its state, including the
        // font, so the font is set again afterwards.
        self.canvas.set_width(width);
        self.canvas.set_height(height);
        context.set_font(css_font);
        context.set_fill_style_str("#fff");
        context.set_text_baseline("alphabetic");
        context.set_text_align("left");
        context
            .fill_text(content, f64::from(padding), f64::from(ascent))
            .ok()?;
        Some(TextSize {
            width,
            height,
            advance,
            padding,
        })
    }
}

impl Rasterizer {
    /// Draws fixed-pitch `content` in white into the canvas, each grapheme
    /// cluster in its cells of `grid`, placed as [`Ink::place`] says, so
    /// that fallback glyphs stay on the grid and whole. Box drawing, block
    /// elements, and Braille are drawn as the shapes
    /// [`box_drawing::shapes`] gives, filling their cells. Returns `None`
    /// if the text has no visible size.
    pub fn rasterize_cells(&self, content: &str, css_font: &str, grid: Grid) -> Option<TextSize> {
        let context = &self.context;
        let cell_width = grid.cell_width;
        // The line box of the whole line, as for proportional text.
        let line = measure(context, content, css_font)?;
        let cells: Vec<Cell> = viewwire_display::cells(content).collect();
        let columns = cells.last().map_or(0, |last| last.column + last.cells);
        let advance = columns as f32 * cell_width;
        let padding = 1.0;
        let width = ((padding + advance).ceil() + 1.0) as u32;
        let height = cell_height(&line, grid.cell_height);
        if advance <= 0.0 || height == 0 {
            return None;
        }
        let light = box_drawing::light_width(grid.em);

        // Resizing a canvas clears it and resets its state.
        self.canvas.set_width(width.min(MAX_TEXT_TEXTURE));
        self.canvas.set_height(height.min(MAX_TEXT_TEXTURE));
        context.set_font(css_font);
        context.set_fill_style_str("#fff");
        context.set_text_baseline("alphabetic");
        context.set_text_align("left");
        let baseline = match grid.cell_height {
            Some(_) => f64::from(cell_baseline(&line, height)),
            None => f64::from(line.ascent),
        };
        for cell in cells {
            if cell.cluster == " " {
                continue;
            }
            let span = f64::from(cell.cells as f32 * cell_width);
            let left = f64::from(padding + cell.column as f32 * cell_width);
            let mut chars = cell.cluster.chars();
            if let (Some(c), None) = (chars.next(), chars.next())
                && box_drawing::is_drawn(c)
            {
                // On whole pixels, so that neighbors meet exactly.
                let (x0, x1) = (left.round(), (left + span).round());
                let shapes = box_drawing::shapes(c, (x1 - x0) as u32, height, light);
                self.draw_shapes(x0, &shapes.unwrap_or_default()).ok()?;
                continue;
            }
            let metrics = context.measure_text(cell.cluster).ok()?;
            let ink = Ink::of(&metrics);
            match ink.place(left, span) {
                Placement::At(x) => context.fill_text(cell.cluster, x, baseline).ok()?,
                Placement::Condensed { x, scale } => {
                    context.save();
                    context.translate(x, baseline).ok()?;
                    context.scale(scale, 1.0).ok()?;
                    context.fill_text(cell.cluster, 0.0, 0.0).ok()?;
                    context.restore();
                }
            }
        }
        Some(TextSize {
            width: width.min(MAX_TEXT_TEXTURE),
            height: height.min(MAX_TEXT_TEXTURE),
            advance,
            padding,
        })
    }
}

impl Rasterizer {
    /// Draws `shapes` of a cell whose left edge is at `x`, in white.
    fn draw_shapes(&self, x: f64, shapes: &[Shape]) -> Result<(), JsValue> {
        let context = &self.context;
        context.set_stroke_style_str("#fff");
        context.set_line_cap("butt");
        for shape in shapes {
            match shape {
                Shape::Rect {
                    x: left,
                    y,
                    width,
                    height,
                    alpha,
                } => {
                    context.set_global_alpha(f64::from(*alpha));
                    context.fill_rect(
                        x + f64::from(*left),
                        f64::from(*y),
                        f64::from(*width),
                        f64::from(*height),
                    );
                    context.set_global_alpha(1.0);
                }
                Shape::Stroke { path, width } => {
                    context.set_line_width(f64::from(*width));
                    context.begin_path();
                    let at = |px: f32| x + f64::from(px);
                    for segment in path {
                        match *segment {
                            Segment::MoveTo(px, py) => context.move_to(at(px), f64::from(py)),
                            Segment::LineTo(px, py) => context.line_to(at(px), f64::from(py)),
                            Segment::CubicTo([x1, y1, x2, y2, px, py]) => context.bezier_curve_to(
                                at(x1),
                                f64::from(y1),
                                at(x2),
                                f64::from(y2),
                                at(px),
                                f64::from(py),
                            ),
                        }
                    }
                    context.stroke();
                }
            }
        }
        Ok(())
    }
}

/// The height of the texture of fixed-pitch text in pixels: the cell
/// height, rounded up to a whole pixel so that rows of cells overlap
/// rather than leave a gap, or without one the line box.
pub fn cell_height(line: &Line, cell_height: Option<f32>) -> u32 {
    match cell_height {
        // Less a little, so that 36.000004 is 36.
        Some(height) => (height - 1e-3).ceil().max(1.0) as u32,
        None => line.height(),
    }
}

/// The baseline of a line of fixed-pitch text in a texture `height`
/// pixels high: the font's ascent and descent are centered in it, on a
/// whole pixel.
pub fn cell_baseline(line: &Line, height: u32) -> f32 {
    let leading = (height as f32 - line.ascent - line.descent) / 2.0;
    leading.round() + line.ascent
}

/// Where a glyph's advance and its ink are, in pixels from its origin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub advance: f64,
    /// How far the ink reaches left of the origin, and right of it.
    pub left: f64,
    pub right: f64,
}

/// Where to draw a glyph in its cells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Placement {
    /// At this origin, as it is.
    At(f64),
    /// At this origin, scaled horizontally by `scale`, below 1.
    Condensed { x: f64, scale: f64 },
}

impl Ink {
    fn of(metrics: &web_sys::TextMetrics) -> Ink {
        let (advance, left, right) = (
            metrics.width(),
            metrics.actual_bounding_box_left(),
            metrics.actual_bounding_box_right(),
        );
        // A browser that does not know where the ink is: the advance.
        if (left + right).is_nan() {
            return Ink {
                advance,
                left: 0.0,
                right: advance,
            };
        }
        Ink {
            advance,
            left,
            right,
        }
    }

    /// Where to draw the glyph in the cells from `left`, `span` wide.
    ///
    /// A glyph that advances no further than the cells is centered in
    /// them, as a monospace font's glyphs are designed to be. A wider one,
    /// as from a fallback font, is condensed horizontally, never clipped
    /// and never spilling into the next cell:
    ///
    /// - If its ink reaches an edge of its advance, as box-drawing and
    ///   block glyphs do to join their neighbors, it is condensed until
    ///   its advance fills the cells, so that it still joins them and its
    ///   strokes keep their place: a junction's stem stays in line with a
    ///   vertical line's.
    /// - Otherwise, as for an arrow, it is moved, unscaled, so that its
    ///   ink lies in the cells, and condensed only as far as its ink is
    ///   wider than them.
    pub fn place(self, left: f64, span: f64) -> Placement {
        let x = left + (span - self.advance) / 2.0;
        if self.advance <= span {
            return Placement::At(x);
        }
        // Within a pixel, which is what a browser rounds the ink to.
        let joins = self.left >= -1.0 || self.right >= self.advance - 1.0;
        if joins {
            let scale = span / self.advance;
            return Placement::Condensed { x: left, scale };
        }
        let width = self.left + self.right;
        if width > span {
            let scale = span / width;
            let x = left + self.left * scale;
            return Placement::Condensed { x, scale };
        }
        let (start, end) = (x - self.left, x + self.right);
        if start < left {
            Placement::At(x + left - start)
        } else if end > left + span {
            Placement::At(x - (end - left - span))
        } else {
            Placement::At(x)
        }
    }
}

/// A line of text as a 2D canvas lays it out, in the canvas's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Its advance width.
    pub advance: f32,
    /// How far the font reaches above and below the baseline.
    pub ascent: f32,
    pub descent: f32,
    /// How far glyphs reach past the start and the end of the advance,
    /// such as italics; never negative.
    pub overhang_left: f32,
    pub overhang_right: f32,
}

impl Line {
    /// The height of the texture the line is drawn into, and of the line
    /// box that alignment places: the ascent and descent, rounded up.
    pub fn height(&self) -> u32 {
        (self.ascent + self.descent).ceil() as u32
    }
}

/// How `context` lays `content` out in `css_font`, as the rasterizer
/// draws it, or `None` if the browser cannot measure it.
pub fn measure(context: &CanvasRenderingContext2d, content: &str, css_font: &str) -> Option<Line> {
    context.set_font(css_font);
    let metrics = context.measure_text(content).ok()?;
    let advance = metrics.width() as f32;
    let mut ascent = metrics.font_bounding_box_ascent() as f32;
    let mut descent = metrics.font_bounding_box_descent() as f32;
    // Older browsers lack font bounding boxes; NaN or 0 falls back to the
    // bounds of the glyphs themselves.
    if (ascent + descent).is_nan() || ascent + descent <= 0.0 {
        ascent = metrics.actual_bounding_box_ascent() as f32;
        descent = metrics.actual_bounding_box_descent() as f32;
    }
    Some(Line {
        advance,
        ascent,
        descent,
        overhang_left: (metrics.actual_bounding_box_left() as f32).max(0.0),
        overhang_right: (metrics.actual_bounding_box_right() as f32 - advance).max(0.0),
    })
}

/// Whether a 2D context was lost. Browsers without `isContextLost` never
/// lose one.
pub fn is_context_lost(context: &CanvasRenderingContext2d) -> bool {
    js_sys::Reflect::get(context, &"isContextLost".into())
        .ok()
        .and_then(|method| method.dyn_into::<js_sys::Function>().ok())
        .and_then(|method| method.call0(context).ok())
        .is_some_and(|lost| lost.is_truthy())
}

/// A new offscreen canvas and its 2D context.
pub fn canvas_2d() -> Result<(HtmlCanvasElement, CanvasRenderingContext2d), JsValue> {
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("no document")?;
    let canvas: HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;
    let context: CanvasRenderingContext2d = canvas
        .get_context("2d")?
        .ok_or("2D canvas is not available")?
        .dyn_into()?;
    Ok((canvas, context))
}

struct Entry<T> {
    texture: T,
    size: TextSize,
    /// The frame in which the texture was last used.
    last_used: u64,
}

/// Text textures of type `T`, by key.
pub struct TextCache<T> {
    entries: HashMap<String, Entry<T>>,
    frame: u64,
}

impl<T> TextCache<T> {
    pub fn new() -> Self {
        TextCache {
            entries: HashMap::new(),
            frame: 0,
        }
    }

    /// Starts a frame: textures not used from now until
    /// [`free_unused`](Self::free_unused) are freed then.
    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    pub fn texture(&self, key: &str) -> Option<&T> {
        self.entries.get(key).map(|entry| &entry.texture)
    }

    /// Frees, with `free`, the textures that this frame did not use.
    pub fn free_unused(&mut self, mut free: impl FnMut(T)) {
        let frame = self.frame;
        let unused: Vec<String> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.last_used != frame)
            .map(|(key, _)| key.clone())
            .collect();
        for key in unused {
            if let Some(entry) = self.entries.remove(&key) {
                free(entry.texture);
            }
        }
    }

    /// A [`TextSource`] that takes textures from this cache, and rasterizes
    /// and uploads, with `upload`, those it lacks.
    pub fn source<'a, U>(&'a mut self, rasterizer: &'a Rasterizer, upload: U) -> Source<'a, T, U>
    where
        U: FnMut(&HtmlCanvasElement, TextSize) -> Option<T>,
    {
        Source {
            cache: self,
            rasterizer,
            upload,
        }
    }
}

pub struct Source<'a, T, U> {
    cache: &'a mut TextCache<T>,
    rasterizer: &'a Rasterizer,
    upload: U,
}

impl<T, U> TextSource for Source<'_, T, U>
where
    U: FnMut(&HtmlCanvasElement, TextSize) -> Option<T>,
{
    fn text(
        &mut self,
        key: &str,
        content: &str,
        css_font: &str,
        grid: Option<Grid>,
    ) -> Option<TextSize> {
        let frame = self.cache.frame;
        if let Some(entry) = self.cache.entries.get_mut(key) {
            entry.last_used = frame;
            return Some(entry.size);
        }
        let size = match grid {
            Some(grid) => self.rasterizer.rasterize_cells(content, css_font, grid),
            None => self.rasterizer.rasterize(content, css_font),
        }?;
        let texture = (self.upload)(&self.rasterizer.canvas, size)?;
        self.cache.entries.insert(
            key.to_owned(),
            Entry {
                texture,
                size,
                last_used: frame,
            },
        );
        Some(size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(advance: f64, left: f64, right: f64) -> Ink {
        Ink {
            advance,
            left,
            right,
        }
    }

    #[test]
    fn a_glyph_of_the_cells_advance_stays_where_its_font_put_it() {
        // An "l" whose ink is right of its center is not centered by ink.
        assert_eq!(
            ink(18.0, -6.0, 10.0).place(100.0, 18.0),
            Placement::At(100.0)
        );
    }

    #[test]
    fn a_narrower_glyph_is_centered() {
        // An ideograph of 30 pixels in two cells of 18.
        assert_eq!(ink(30.0, -1.0, 29.0).place(0.0, 36.0), Placement::At(3.0));
    }

    #[test]
    fn a_wider_glyph_inside_its_advance_is_moved_in_not_scaled() {
        // An arrow advancing 30, its ink 18 wide from 6: centered by its
        // advance, the ink would start at the cell's edge already.
        assert_eq!(ink(30.0, -6.0, 24.0).place(0.0, 18.0), Placement::At(-6.0));
        // A vertical line advancing 21.25 keeps the place of its stroke.
        let line = ink(21.25, -9.0, 12.0).place(0.0, 18.0);
        assert_eq!(line, Placement::At((18.0 - 21.25) / 2.0));
        // Ink further right is moved left into the cells.
        assert_eq!(ink(30.0, -10.0, 26.0).place(0.0, 18.0), Placement::At(-8.0));
        // Ink wider than the cells is condensed to fill them.
        let wide = ink(40.0, -2.0, 38.0).place(0.0, 18.0);
        assert_eq!(
            wide,
            Placement::Condensed {
                x: -1.0,
                scale: 0.5
            }
        );
    }

    #[test]
    fn a_glyph_that_joins_its_neighbors_is_condensed_by_its_advance() {
        // A horizontal line, its ink a little beyond its advance, and a
        // junction whose arm reaches only the right edge.
        for joining in [
            ink(21.25, 1.0, 22.0),
            ink(21.25, -9.0, 22.0),
            ink(21.25, 0.0, 12.0),
        ] {
            let scale = 18.0 / 21.25;
            assert_eq!(
                joining.place(18.0, 18.0),
                Placement::Condensed { x: 18.0, scale }
            );
        }
    }
}
