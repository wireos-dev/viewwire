//! Box drawing, block elements, and Braille as shapes that fill a cell of
//! fixed-pitch text.
//!
//! A font's glyphs for these characters are drawn for the font's own line
//! box and advance, so on a grid whose cells are another size the lines
//! of a box do not meet. A display therefore draws them itself, as
//! terminals do, from the shapes this module gives for a cell: lines
//! through the cell's center that reach its edges, in light and heavy
//! weights, doubled, dashed, and with rounded corners; diagonals; blocks,
//! quadrants, and shades; and the dots of Braille.
//!
//! Every coordinate is in whole pixels of the screen, so that a line in
//! one cell continues the line in the next exactly, whatever the scale.
//!
//! The geometry follows Ghostty's sprite font
//! (<https://github.com/ghostty-org/ghostty>, `src/font/sprite/draw/`),
//! copyright (c) 2024 Mitchell Hashimoto and Ghostty contributors, under
//! the MIT license.

/// Whether a character is drawn as shapes in fixed-pitch text: box
/// drawing (U+2500 to U+257F), block elements (U+2580 to U+259F), and
/// Braille patterns (U+2800 to U+28FF).
pub fn is_drawn(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{259F}' | '\u{2800}'..='\u{28FF}')
}

/// The width of a light line, in pixels of the screen, for text whose em
/// is `em` pixels: a sixteenth of it, rounded, and at least 1. A heavy
/// line is twice as wide.
pub fn light_width(em: f32) -> u32 {
    if em.is_finite() {
        ((em / 16.0).round() as u32).max(1)
    } else {
        1
    }
}

/// A shape, in pixels of the screen from the cell's top-left corner,
/// drawn in the text's color.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A rectangle, filled with the color at `alpha` times its own alpha.
    Rect {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        alpha: f32,
    },
    /// A path stroked `width` wide, with flat ends.
    Stroke { path: Vec<Segment>, width: f32 },
}

/// A piece of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    /// A cubic Bézier curve through two control points to the last point.
    CubicTo([f32; 6]),
}

/// The shapes of `c` in a cell `width` by `height` pixels of the screen,
/// with light lines `light` pixels wide, or `None` if the character is
/// not one of those [`is_drawn`] names.
pub fn shapes(c: char, width: u32, height: u32, light: u32) -> Option<Vec<Shape>> {
    let cell = Cell {
        width: width.min(i32::MAX as u32) as i32,
        height: height.min(i32::MAX as u32) as i32,
        light: light.clamp(1, 1 << 16) as i32,
    };
    let mut out = Vec::new();
    match c as u32 {
        code @ 0x2500..=0x257F => cell.box_drawing(code, &mut out),
        code @ 0x2580..=0x259F => cell.block(code, &mut out),
        code @ 0x2800..=0x28FF => cell.braille(code as u8, &mut out),
        _ => return None,
    }
    Some(out)
}

/// Each box-drawing character from U+2500 made of lines from the center
/// to the edges: the style of the line up, right, down, and left, as
/// `.` none, `l` light, `h` heavy, `d` double. `*` marks the characters
/// drawn otherwise: dashes, arcs, and diagonals.
const LINES: [&str; 128] = [
    ".l.l", ".h.h", "l.l.", "h.h.", "*", "*", "*", "*", // 2500
    "*", "*", "*", "*", ".ll.", ".hl.", ".lh.", ".hh.", // 2508
    "..ll", "..lh", "..hl", "..hh", "ll..", "lh..", "hl..", "hh..", // 2510
    "l..l", "l..h", "h..l", "h..h", "lll.", "lhl.", "hll.", "llh.", // 2518
    "hlh.", "hhl.", "lhh.", "hhh.", "l.ll", "l.lh", "h.ll", "l.hl", // 2520
    "h.hl", "h.lh", "l.hh", "h.hh", ".lll", ".llh", ".hll", ".hlh", // 2528
    ".lhl", ".lhh", ".hhl", ".hhh", "ll.l", "ll.h", "lh.l", "lh.h", // 2530
    "hl.l", "hl.h", "hh.l", "hh.h", "llll", "lllh", "lhll", "lhlh", // 2538
    "hlll", "llhl", "hlhl", "hllh", "hhll", "llhh", "lhhl", "hhlh", // 2540
    "lhhh", "hlhh", "hhhl", "hhhh", "*", "*", "*", "*", // 2548
    ".d.d", "d.d.", ".dl.", ".ld.", ".dd.", "..ld", "..dl", "..dd", // 2550
    "ld..", "dl..", "dd..", "l..d", "d..l", "d..d", "ldl.", "dld.", // 2558
    "ddd.", "l.ld", "d.dl", "d.dd", ".dld", ".ldl", ".ddd", "ld.d", // 2560
    "dl.l", "dd.d", "ldld", "dldl", "dddd", "*", "*", "*", // 2568
    "*", "*", "*", "*", "...l", "l...", ".l..", "..l.", // 2570
    "...h", "h...", ".h..", "..h.", ".h.l", "l.h.", ".l.h", "h.l.", // 2578
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Style {
    None,
    Light,
    Heavy,
    Double,
}

impl Style {
    fn from_byte(byte: u8) -> Style {
        match byte {
            b'l' => Style::Light,
            b'h' => Style::Heavy,
            b'd' => Style::Double,
            _ => Style::None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Lines {
    up: Style,
    right: Style,
    down: Style,
    left: Style,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

struct Cell {
    width: i32,
    height: i32,
    light: i32,
}

/// `a - b`, but not below 0, as unsigned arithmetic saturates.
fn minus(a: i32, b: i32) -> i32 {
    (a - b).max(0)
}

fn rect(out: &mut Vec<Shape>, x0: i32, y0: i32, x1: i32, y1: i32, alpha: f32) {
    if x1 > x0 && y1 > y0 {
        out.push(Shape::Rect {
            x: x0,
            y: y0,
            width: x1 - x0,
            height: y1 - y0,
            alpha,
        });
    }
}

impl Cell {
    fn heavy(&self) -> i32 {
        self.light * 2
    }

    fn box_drawing(&self, code: u32, out: &mut Vec<Shape>) {
        let light = self.light;
        let heavy = self.heavy();
        match code {
            0x2504 => self.dashes_across(3, light, light.max(4), out),
            0x2505 => self.dashes_across(3, heavy, light.max(4), out),
            0x2506 => self.dashes_down(3, light, light.max(4), out),
            0x2507 => self.dashes_down(3, heavy, light.max(4), out),
            0x2508 => self.dashes_across(4, light, light.max(4), out),
            0x2509 => self.dashes_across(4, heavy, light.max(4), out),
            0x250A => self.dashes_down(4, light, light.max(4), out),
            0x250B => self.dashes_down(4, heavy, light.max(4), out),
            0x254C => self.dashes_across(2, light, light, out),
            0x254D => self.dashes_across(2, heavy, heavy, out),
            0x254E => self.dashes_down(2, light, heavy, out),
            0x254F => self.dashes_down(2, heavy, heavy, out),
            0x256D => self.arc(Corner::BottomRight, out),
            0x256E => self.arc(Corner::BottomLeft, out),
            0x256F => self.arc(Corner::TopLeft, out),
            0x2570 => self.arc(Corner::TopRight, out),
            0x2571 => self.diagonal(true, out),
            0x2572 => self.diagonal(false, out),
            0x2573 => {
                self.diagonal(true, out);
                self.diagonal(false, out);
            }
            _ => {
                let spec = LINES[(code - 0x2500) as usize].as_bytes();
                if spec.len() == 4 {
                    let lines = Lines {
                        up: Style::from_byte(spec[0]),
                        right: Style::from_byte(spec[1]),
                        down: Style::from_byte(spec[2]),
                        left: Style::from_byte(spec[3]),
                    };
                    self.lines(lines, out);
                }
            }
        }
    }

    /// Lines from the center to the edges, joined where they meet as
    /// Ghostty joins them.
    fn lines(&self, lines: Lines, out: &mut Vec<Shape>) {
        let (w, h) = (self.width, self.height);
        let (light, heavy) = (self.light, self.heavy());
        let h_light_top = minus(h, light) / 2;
        let h_light_bottom = h_light_top + light;
        let h_heavy_top = minus(h, heavy) / 2;
        let h_heavy_bottom = h_heavy_top + heavy;
        let h_double_top = minus(h_light_top, light);
        let h_double_bottom = h_light_bottom + light;
        let v_light_left = minus(w, light) / 2;
        let v_light_right = v_light_left + light;
        let v_heavy_left = minus(w, heavy) / 2;
        let v_heavy_right = v_heavy_left + heavy;
        let v_double_left = minus(v_light_left, light);
        let v_double_right = v_light_right + light;

        use Style::{Double, Heavy, None};
        let Lines {
            up,
            right,
            down,
            left,
        } = lines;
        let up_bottom = if left == Heavy || right == Heavy {
            h_heavy_bottom
        } else if left != right || down == up {
            if left == Double || right == Double {
                h_double_bottom
            } else {
                h_light_bottom
            }
        } else if left == None && right == None {
            h_light_bottom
        } else {
            h_light_top
        };
        let down_top = if left == Heavy || right == Heavy {
            h_heavy_top
        } else if left != right || up == down {
            if left == Double || right == Double {
                h_double_top
            } else {
                h_light_top
            }
        } else if left == None && right == None {
            h_light_top
        } else {
            h_light_bottom
        };
        let left_right = if up == Heavy || down == Heavy {
            v_heavy_right
        } else if up != down || left == right {
            if up == Double || down == Double {
                v_double_right
            } else {
                v_light_right
            }
        } else if up == None && down == None {
            v_light_right
        } else {
            v_light_left
        };
        let right_left = if up == Heavy || down == Heavy {
            v_heavy_left
        } else if up != down || right == left {
            if up == Double || down == Double {
                v_double_left
            } else {
                v_light_left
            }
        } else if up == None && down == None {
            v_light_left
        } else {
            v_light_right
        };

        match up {
            Style::None => {}
            Style::Light => rect(out, v_light_left, 0, v_light_right, up_bottom, 1.0),
            Style::Heavy => rect(out, v_heavy_left, 0, v_heavy_right, up_bottom, 1.0),
            Style::Double => {
                let left_bottom = if left == Double {
                    h_light_top
                } else {
                    up_bottom
                };
                let right_bottom = if right == Double {
                    h_light_top
                } else {
                    up_bottom
                };
                rect(out, v_double_left, 0, v_light_left, left_bottom, 1.0);
                rect(out, v_light_right, 0, v_double_right, right_bottom, 1.0);
            }
        }
        match right {
            Style::None => {}
            Style::Light => rect(out, right_left, h_light_top, w, h_light_bottom, 1.0),
            Style::Heavy => rect(out, right_left, h_heavy_top, w, h_heavy_bottom, 1.0),
            Style::Double => {
                let top_left = if up == Double {
                    v_light_right
                } else {
                    right_left
                };
                let bottom_left = if down == Double {
                    v_light_right
                } else {
                    right_left
                };
                rect(out, top_left, h_double_top, w, h_light_top, 1.0);
                rect(out, bottom_left, h_light_bottom, w, h_double_bottom, 1.0);
            }
        }
        match down {
            Style::None => {}
            Style::Light => rect(out, v_light_left, down_top, v_light_right, h, 1.0),
            Style::Heavy => rect(out, v_heavy_left, down_top, v_heavy_right, h, 1.0),
            Style::Double => {
                let left_top = if left == Double {
                    h_light_bottom
                } else {
                    down_top
                };
                let right_top = if right == Double {
                    h_light_bottom
                } else {
                    down_top
                };
                rect(out, v_double_left, left_top, v_light_left, h, 1.0);
                rect(out, v_light_right, right_top, v_double_right, h, 1.0);
            }
        }
        match left {
            Style::None => {}
            Style::Light => rect(out, 0, h_light_top, left_right, h_light_bottom, 1.0),
            Style::Heavy => rect(out, 0, h_heavy_top, left_right, h_heavy_bottom, 1.0),
            Style::Double => {
                let top_right = if up == Double {
                    v_light_left
                } else {
                    left_right
                };
                let bottom_right = if down == Double {
                    v_light_left
                } else {
                    left_right
                };
                rect(out, 0, h_double_top, top_right, h_light_top, 1.0);
                rect(out, 0, h_light_bottom, bottom_right, h_double_bottom, 1.0);
            }
        }
    }

    /// `count` dashes across the cell, `thick` high, with half a gap at
    /// each end, so that dashes in a row of cells are evenly spaced.
    fn dashes_across(&self, count: i32, thick: i32, gap: i32, out: &mut Vec<Shape>) {
        let (w, h) = (self.width, self.height);
        let y = minus(h, thick) / 2;
        if w < 2 * count {
            rect(out, 0, y, w, y + thick, 1.0);
            return;
        }
        let gap = gap.min(w / (2 * count));
        let dashes = w - count * gap;
        let (dash, mut extra) = (dashes / count, dashes % count);
        let mut x = gap / 2;
        for _ in 0..count {
            let mut x1 = x + dash;
            if extra > 0 {
                extra -= 1;
                x1 += 1;
            }
            rect(out, x, y, x1, y + thick, 1.0);
            x = x1 + gap;
        }
    }

    /// `count` dashes down the cell, `thick` wide, from its top, with a
    /// gap at the bottom, so that dashes in a column of cells are evenly
    /// spaced.
    fn dashes_down(&self, count: i32, thick: i32, gap: i32, out: &mut Vec<Shape>) {
        let (w, h) = (self.width, self.height);
        let x = minus(w, thick) / 2;
        if h < 2 * count {
            rect(out, x, 0, x + thick, h, 1.0);
            return;
        }
        let gap = gap.min(h / (2 * count));
        let dashes = h - count * gap;
        let (dash, mut extra) = (dashes / count, dashes % count);
        let mut y = 0;
        for _ in 0..count {
            let mut y1 = y + dash;
            if extra > 0 {
                extra -= 1;
                y1 += 1;
            }
            rect(out, x, y, x + thick, y1, 1.0);
            y = y1 + gap;
        }
    }

    /// A light rounded corner whose arms reach the edges that meet at
    /// `corner`'s opposite: `BottomRight` is ╭, with arms down and right.
    fn arc(&self, corner: Corner, out: &mut Vec<Shape>) {
        let (w, h) = (self.width as f32, self.height as f32);
        let thick = self.light as f32;
        let center_x = (minus(self.width, self.light) / 2) as f32 + thick / 2.0;
        let center_y = (minus(self.height, self.light) / 2) as f32 + thick / 2.0;
        let r = w.min(h) / 2.0;
        // How far from the center the curve's inner control points are.
        let s = 0.25;
        let (end_y, vertical) = match corner {
            Corner::TopLeft | Corner::TopRight => (0.0, -1.0),
            Corner::BottomLeft | Corner::BottomRight => (h, 1.0),
        };
        let (end_x, horizontal) = match corner {
            Corner::TopLeft | Corner::BottomLeft => (0.0, -1.0),
            Corner::TopRight | Corner::BottomRight => (w, 1.0),
        };
        let path = vec![
            Segment::MoveTo(center_x, end_y),
            Segment::LineTo(center_x, center_y + vertical * r),
            Segment::CubicTo([
                center_x,
                center_y + vertical * s * r,
                center_x + horizontal * s * r,
                center_y,
                center_x + horizontal * r,
                center_y,
            ]),
            Segment::LineTo(end_x, center_y),
        ];
        out.push(Shape::Stroke { path, width: thick });
    }

    /// A light diagonal from corner to corner, a little beyond them so
    /// that diagonals in neighboring cells meet: from the top right to the
    /// bottom left if `rising`, else from the top left to the bottom right.
    fn diagonal(&self, rising: bool, out: &mut Vec<Shape>) {
        let (w, h) = (self.width as f32, self.height as f32);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let slope_x = (w / h).min(1.0);
        let slope_y = (h / w).min(1.0);
        let path = if rising {
            vec![
                Segment::MoveTo(w + 0.5 * slope_x, -0.5 * slope_y),
                Segment::LineTo(-0.5 * slope_x, h + 0.5 * slope_y),
            ]
        } else {
            vec![
                Segment::MoveTo(-0.5 * slope_x, -0.5 * slope_y),
                Segment::LineTo(w + 0.5 * slope_x, h + 0.5 * slope_y),
            ]
        };
        let width = self.light as f32;
        out.push(Shape::Stroke { path, width });
    }

    fn block(&self, code: u32, out: &mut Vec<Shape>) {
        let (w, h) = (self.width, self.height);
        let eighths = |size: i32, n: i32| (size as f32 * n as f32 / 8.0).round() as i32;
        // A block `n` eighths high at the top or the bottom, or wide at
        // the left or the right.
        let upper = |out: &mut Vec<Shape>, n| rect(out, 0, 0, w, eighths(h, n), 1.0);
        let lower = |out: &mut Vec<Shape>, n| rect(out, 0, h - eighths(h, n), w, h, 1.0);
        let left = |out: &mut Vec<Shape>, n| rect(out, 0, 0, eighths(w, n), h, 1.0);
        let right = |out: &mut Vec<Shape>, n| rect(out, w - eighths(w, n), 0, w, h, 1.0);
        match code {
            0x2580 => upper(out, 4),
            0x2581..=0x2587 => lower(out, (code - 0x2580) as i32),
            0x2588 => rect(out, 0, 0, w, h, 1.0),
            0x2589..=0x258F => left(out, (0x2590 - code) as i32),
            0x2590 => right(out, 4),
            0x2591 => rect(out, 0, 0, w, h, 0.25),
            0x2592 => rect(out, 0, 0, w, h, 0.5),
            0x2593 => rect(out, 0, 0, w, h, 0.75),
            0x2594 => upper(out, 1),
            0x2595 => right(out, 1),
            _ => {
                // Quadrants: top left, top right, bottom left, bottom right.
                let quadrants: u8 = match code {
                    0x2596 => 0b0010,
                    0x2597 => 0b0001,
                    0x2598 => 0b1000,
                    0x2599 => 0b1011,
                    0x259A => 0b1001,
                    0x259B => 0b1110,
                    0x259C => 0b1101,
                    0x259D => 0b0100,
                    0x259E => 0b0110,
                    _ => 0b0111,
                };
                // The near edge of a half is rounded from the far side,
                // so that two halves together cover the cell.
                let (x_end, x_start) = (
                    (w as f32 / 2.0).round() as i32,
                    w - (w as f32 / 2.0).round() as i32,
                );
                let (y_end, y_start) = (
                    (h as f32 / 2.0).round() as i32,
                    h - (h as f32 / 2.0).round() as i32,
                );
                if quadrants & 0b1000 != 0 {
                    rect(out, 0, 0, x_end, y_end, 1.0);
                }
                if quadrants & 0b0100 != 0 {
                    rect(out, x_start, 0, w, y_end, 1.0);
                }
                if quadrants & 0b0010 != 0 {
                    rect(out, 0, y_start, x_end, h, 1.0);
                }
                if quadrants & 0b0001 != 0 {
                    rect(out, x_start, y_start, w, h, 1.0);
                }
            }
        }
    }

    /// The dots of a Braille pattern, whose bits are, from the lowest:
    /// the left column's top three dots, the right column's top three,
    /// and the bottom dots of the left and the right column.
    fn braille(&self, pattern: u8, out: &mut Vec<Shape>) {
        let (width, height) = (self.width, self.height);
        let mut w = (width / 4).min(height / 8);
        let mut x_spacing = width / 4;
        let mut y_spacing = height / 8;
        let mut x_margin = x_spacing / 2;
        let mut y_margin = y_spacing / 2;
        let mut x_left = width - 2 * x_margin - x_spacing - 2 * w;
        let mut y_left = height - 2 * y_margin - 3 * y_spacing - 4 * w;
        // Pixels left over go, in order, to a dot of at least one pixel,
        // to margins of at least one, to the spacing, to the margins, and
        // to larger dots.
        if x_left >= 2 && y_left >= 4 && w == 0 {
            w += 1;
            x_left -= 2;
            y_left -= 4;
        }
        if x_left >= 2 && x_margin == 0 {
            x_margin = 1;
            x_left -= 2;
        }
        if y_left >= 2 && y_margin == 0 {
            y_margin = 1;
            y_left -= 2;
        }
        if x_left >= 1 {
            x_spacing += 1;
            x_left -= 1;
        }
        if y_left >= 3 {
            y_spacing += 1;
            y_left -= 3;
        }
        if x_left >= 2 {
            x_margin += 1;
            x_left -= 2;
        }
        if y_left >= 2 {
            y_margin += 1;
            y_left -= 2;
        }
        if x_left >= 2 && y_left >= 4 {
            w += 1;
        }
        let x = [x_margin, x_margin + w + x_spacing];
        let y = [0, 1, 2, 3].map(|row| y_margin + row * (w + y_spacing));
        // (bit, column, row)
        let dots = [
            (0, 0, 0),
            (1, 0, 1),
            (2, 0, 2),
            (3, 1, 0),
            (4, 1, 1),
            (5, 1, 2),
            (6, 0, 3),
            (7, 1, 3),
        ];
        for (bit, column, row) in dots {
            if pattern & (1 << bit) != 0 {
                let (left, top) = (x[column], y[row]);
                rect(out, left, top, left + w, top + w, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shapes of `c`, filled into a grid of coverage: rectangles
    /// exactly, strokes by sampling each pixel's center.
    fn paint(c: char, width: u32, height: u32, light: u32) -> Vec<Vec<f32>> {
        let mut grid = vec![vec![0.0; width as usize]; height as usize];
        for shape in shapes(c, width, height, light).expect("drawn") {
            match shape {
                Shape::Rect {
                    x,
                    y,
                    width: w,
                    height: h,
                    alpha,
                } => {
                    for row in y.max(0)..(y + h).min(height as i32) {
                        for column in x.max(0)..(x + w).min(width as i32) {
                            let pixel = &mut grid[row as usize][column as usize];
                            *pixel = (*pixel + alpha).min(1.0);
                        }
                    }
                }
                Shape::Stroke { .. } => {}
            }
        }
        grid
    }

    fn covered(grid: &[Vec<f32>], row: usize) -> Vec<usize> {
        (0..grid[row].len())
            .filter(|&x| grid[row][x] > 0.0)
            .collect()
    }

    fn covered_column(grid: &[Vec<f32>], column: usize) -> Vec<usize> {
        (0..grid.len()).filter(|&y| grid[y][column] > 0.0).collect()
    }

    #[test]
    fn the_ranges_drawn() {
        for c in [
            '\u{2500}', '\u{257F}', '\u{2580}', '\u{259F}', '\u{2800}', '\u{28FF}',
        ] {
            assert!(is_drawn(c), "{c:?}");
        }
        for c in ['\u{24FF}', '\u{25A0}', '\u{27FF}', '\u{2900}', 'a', '中'] {
            assert!(!is_drawn(c), "{c:?}");
            assert_eq!(shapes(c, 18, 36, 2), None);
        }
        // Every character drawn has shapes, except the blank pattern.
        for code in (0x2500..=0x259F).chain(0x2801..=0x28FF) {
            let c = char::from_u32(code).unwrap();
            assert!(!shapes(c, 18, 36, 2).unwrap().is_empty(), "{c:?}");
        }
        assert_eq!(shapes('\u{2800}', 18, 36, 2), Some(vec![]));
    }

    #[test]
    fn a_light_line_is_a_sixteenth_of_the_em() {
        assert_eq!(light_width(30.0), 2);
        assert_eq!(light_width(40.0), 3);
        assert_eq!(light_width(4.0), 1);
        assert_eq!(light_width(f32::NAN), 1);
    }

    #[test]
    fn vertical_lines_reach_the_top_and_bottom_edges() {
        for c in "│┃║├┤┼╋╬╫╪┆┇┊┋╎╏".chars() {
            let grid = paint(c, 17, 35, 2);
            assert!(!covered(&grid, 0).is_empty(), "{c:?} reaches the top");
            if !"┆┇┊┋╎╏".contains(c) {
                assert_eq!(covered(&grid, 34), covered(&grid, 0), "{c:?} bottom");
            }
        }
        // A light line is centered, at the same columns in every cell.
        let grid = paint('│', 18, 36, 2);
        assert_eq!(covered(&grid, 0), vec![8, 9]);
        assert_eq!(covered(&grid, 35), vec![8, 9]);
        // A heavy one is twice as wide, and a double one two light lines.
        assert_eq!(covered(&paint('┃', 18, 36, 2), 0), vec![7, 8, 9, 10]);
        assert_eq!(covered(&paint('║', 18, 36, 2), 0), vec![6, 7, 10, 11]);
    }

    #[test]
    fn horizontal_lines_reach_the_left_and_right_edges() {
        for c in "─━═┬┴┼╋╪".chars() {
            let grid = paint(c, 17, 35, 2);
            let middle = (0..35)
                .find(|&y| grid[y][0] > 0.0)
                .expect("reaches the left");
            assert!(grid[middle][16] > 0.0, "{c:?} reaches the right");
        }
        assert_eq!(covered_column(&paint('─', 18, 36, 2), 0), vec![17, 18]);
        assert_eq!(
            covered_column(&paint('━', 18, 36, 2), 0),
            vec![16, 17, 18, 19]
        );
        assert_eq!(
            covered_column(&paint('═', 18, 36, 2), 0),
            vec![15, 16, 19, 20]
        );
    }

    #[test]
    fn corners_join_their_arms() {
        // ┌: the arm down starts where the arm right does.
        let grid = paint('┌', 18, 36, 2);
        assert_eq!(covered(&grid, 17), (8..18).collect::<Vec<_>>());
        assert_eq!(covered_column(&grid, 8), (17..36).collect::<Vec<_>>());
        // ╔: two corners, the inner one inside the outer.
        let grid = paint('╔', 18, 36, 2);
        assert_eq!(covered_column(&grid, 6), (15..36).collect::<Vec<_>>());
        let inner: Vec<usize> = [15, 16].into_iter().chain(19..36).collect();
        assert_eq!(covered_column(&grid, 10), inner);
    }

    #[test]
    fn dashes_are_evenly_spaced_with_half_gaps_at_the_ends() {
        let grid = paint('┄', 18, 36, 2);
        let row = covered(&grid, 17);
        // 3 dashes and 3 gaps of 3 pixels: 9 pixels of dashes.
        assert_eq!(row, vec![1, 2, 3, 7, 8, 9, 13, 14, 15]);
        let grid = paint('┆', 18, 36, 2);
        assert_eq!(covered_column(&grid, 8).len(), 36 - 3 * 4);
        assert_eq!(covered_column(&grid, 8).first(), Some(&0));
    }

    #[test]
    fn blocks_fill_their_fractions_of_the_cell() {
        let full = paint('█', 18, 36, 2);
        assert!(full.iter().flatten().all(|&pixel| pixel == 1.0));
        let lower = paint('▄', 18, 36, 2);
        assert_eq!(covered_column(&lower, 0), (18..36).collect::<Vec<_>>());
        let upper = paint('▀', 18, 35, 2);
        let lower = paint('▄', 18, 35, 2);
        // The two halves of an odd cell together cover it.
        let both: Vec<usize> = (0..35)
            .filter(|&y| upper[y][0] > 0.0 || lower[y][0] > 0.0)
            .collect();
        assert_eq!(both, (0..35).collect::<Vec<_>>());
        assert_eq!(covered(&paint('▏', 16, 36, 2), 0), vec![0, 1]);
        assert_eq!(covered(&paint('▕', 16, 36, 2), 0), vec![14, 15]);
        assert_eq!(
            covered_column(&paint('▁', 18, 32, 2), 0),
            vec![28, 29, 30, 31]
        );
        assert_eq!(paint('▒', 4, 4, 1)[0][0], 0.5);
        let quadrants = paint('▚', 18, 36, 2);
        assert_eq!(quadrants[0][0], 1.0);
        assert_eq!(quadrants[0][17], 0.0);
        assert_eq!(quadrants[35][0], 0.0);
        assert_eq!(quadrants[35][17], 1.0);
    }

    #[test]
    fn braille_dots_sit_on_a_grid_of_two_by_four() {
        let all = paint('\u{28FF}', 18, 36, 2);
        let columns: Vec<usize> = covered(&all, (0..36).find(|&y| all[y][4] > 0.0).unwrap());
        let rows: Vec<usize> = covered_column(&all, columns[0]);
        // Two columns of dots, four rows, all the same size.
        assert_eq!(columns.len() % 2, 0);
        assert_eq!(rows.len() % 4, 0);
        assert_eq!(columns.len() / 2, rows.len() / 4);
        // The first dot alone is the top-left one.
        let one = paint('\u{2801}', 18, 36, 2);
        assert_eq!(covered_column(&one, columns[0]), rows[..rows.len() / 4]);
        assert!(covered_column(&one, *columns.last().unwrap()).is_empty());
    }

    #[test]
    fn arcs_and_diagonals_are_strokes_that_reach_the_edges() {
        let arc = shapes('╭', 18, 36, 2).unwrap();
        let [Shape::Stroke { path, width }] = arc.as_slice() else {
            panic!("one stroke");
        };
        assert_eq!(*width, 2.0);
        assert_eq!(path.first(), Some(&Segment::MoveTo(9.0, 36.0)));
        assert_eq!(path.last(), Some(&Segment::LineTo(18.0, 18.0)));
        let cross = shapes('╳', 18, 36, 2).unwrap();
        assert_eq!(cross.len(), 2);
    }

    #[test]
    fn tiny_cells_do_not_break_the_geometry() {
        for code in (0x2500..=0x259F).chain(0x2800..=0x28FF) {
            let c = char::from_u32(code).unwrap();
            for (w, h) in [(0, 0), (1, 1), (2, 3), (1, 40)] {
                for shape in shapes(c, w, h, 3).unwrap() {
                    if let Shape::Rect { width, height, .. } = shape {
                        assert!(width > 0 && height > 0, "{c:?} in {w}x{h}");
                    }
                }
            }
        }
    }
}
