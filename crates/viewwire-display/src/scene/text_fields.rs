//! Text fields: where each is on screen, for the platform's controls
//! that edit them, the commands the app sends them, and their events.

use std::sync::Arc;

use viewwire_protocol::text_field;
use viewwire_protocol::v1::{TextFieldEvent, edit_text_field::Command};

use super::Scene;
use super::draw::Visit;
use crate::{Mat4, TextField};

/// A command of an `EditTextField` operation, which the display applies to
/// a rich text field at its selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditCommand {
    Undo,
    Redo,
    Bold,
    Italic,
    Underline,
    Strikethrough,
    Title,
    Heading,
    Subheading,
    Body,
    Monospaced,
    BulletedList,
    DashedList,
    NumberedList,
    Checklist,
    Indent,
    Outdent,
}

impl EditCommand {
    /// The command a message's value names, if this version knows it.
    pub(super) fn from_value(value: i32) -> Option<EditCommand> {
        Some(match Command::try_from(value).ok()? {
            Command::Unspecified => return None,
            Command::Undo => EditCommand::Undo,
            Command::Redo => EditCommand::Redo,
            Command::Bold => EditCommand::Bold,
            Command::Italic => EditCommand::Italic,
            Command::Underline => EditCommand::Underline,
            Command::Strikethrough => EditCommand::Strikethrough,
            Command::Title => EditCommand::Title,
            Command::Heading => EditCommand::Heading,
            Command::Subheading => EditCommand::Subheading,
            Command::Body => EditCommand::Body,
            Command::Monospaced => EditCommand::Monospaced,
            Command::BulletedList => EditCommand::BulletedList,
            Command::DashedList => EditCommand::DashedList,
            Command::NumberedList => EditCommand::NumberedList,
            Command::Checklist => EditCommand::Checklist,
            Command::Indent => EditCommand::Indent,
            Command::Outdent => EditCommand::Outdent,
        })
    }
}

/// A text field as the screen shows it, for the control that edits it.
#[derive(Clone, Debug)]
pub struct PlacedTextField {
    pub id: u32,
    pub field: Arc<TextField>,
    /// From the layer's coordinates to the scene's, in logical pixels.
    pub transform: Mat4,
    pub width: f32,
    pub height: f32,
    /// The innermost layer that clips the field, if one does. The field
    /// shows only within it.
    pub clip: Option<FieldClip>,
    /// The opacity it is shown with.
    pub opacity: f32,
}

/// A layer that clips a text field.
#[derive(Clone, Copy, Debug)]
pub struct FieldClip {
    /// From the clipping layer's coordinates to the scene's.
    pub transform: Mat4,
    /// From the field's coordinates to the clipping layer's, in its
    /// plane: z is dropped.
    pub field: Mat4,
    pub width: f32,
    pub height: f32,
}

impl Scene {
    /// The text fields that are shown at `now`, in drawing order. A field
    /// that is not, because it, or an ancestor, is transparent, faces
    /// away, or is not in the tree, is not listed.
    pub fn text_fields(&self, now: f64) -> Vec<PlacedTextField> {
        let mut fields = Vec::new();
        self.walk(
            now,
            |_| {},
            |visit| {
                let Visit::Layer(placed) = visit else {
                    return;
                };
                let Some(field) = self
                    .layers
                    .get(&placed.id)
                    .and_then(|l| l.text_field.clone())
                else {
                    return;
                };
                if !placed.shows_content {
                    return;
                }
                let quad = &placed.quad;
                let clip = quad.clips[0].and_then(|clip| {
                    let back = inverse_plane(&clip.transform)?;
                    Some(FieldClip {
                        transform: quad.transform.mul(&back),
                        field: flat(&clip.transform),
                        width: clip.width,
                        height: clip.height,
                    })
                });
                fields.push(PlacedTextField {
                    id: placed.id,
                    field,
                    transform: quad.transform,
                    width: quad.width,
                    height: quad.height,
                    clip,
                    opacity: placed.opacity,
                });
            },
        );
        fields
    }

    /// The text field that layer `id` is, if it is one.
    pub fn text_field(&self, id: u32) -> Option<&Arc<TextField>> {
        self.layers.get(&id)?.text_field.as_ref()
    }

    /// The commands the app sent rich text fields since this was last
    /// called, in order, each with its layer, which still is a rich text
    /// field.
    pub fn take_text_field_commands(&mut self) -> Vec<(u32, EditCommand)> {
        std::mem::take(&mut self.text_field_commands)
    }

    /// Gives layer `id`, a text field, the keyboard focus, as when the
    /// user presses the platform's control: the one move of the focus
    /// that the display makes itself. Returns whether it did.
    pub fn focus_text_field(&mut self, id: u32) -> bool {
        if self.text_field(id).is_none() {
            return false;
        }
        self.keyboard_focus = Some(id);
        true
    }

    /// Takes the keyboard focus from layer `id`, a text field, if it has
    /// it, as when the platform's control loses its own. Returns whether
    /// it did.
    pub fn blur_text_field(&mut self, id: u32) -> bool {
        if self.keyboard_focus != Some(id) || self.text_field(id).is_none() {
            return false;
        }
        self.keyboard_focus = None;
        true
    }

    /// `event`, if its layer is a text field and it keeps to the limits
    /// of the protocol; `None`, so that nothing is sent, otherwise.
    pub fn text_field_event(&self, event: TextFieldEvent) -> Option<TextFieldEvent> {
        self.text_field(event.layer_id)?;
        text_field::invalid(&event).is_none().then_some(event)
    }
}

/// `m` with z dropped from what it gives and ignored in what it takes.
fn flat(m: &Mat4) -> Mat4 {
    let mut out = m.0;
    for column in 0..4 {
        out[column * 4 + 2] = 0.0;
    }
    out[8..12].copy_from_slice(&[0.0, 0.0, 1.0, 0.0]);
    Mat4(out)
}

/// The inverse of a map between two planes: of `m` acting on (x, y, w),
/// its z ignored, as a clip's transform does. `None` if it has none.
fn inverse_plane(m: &Mat4) -> Option<Mat4> {
    // The 3 by 3 matrix of the rows and columns x, y, and w.
    let at = |row: usize, column: usize| m.get([0, 1, 3][row], [0, 1, 3][column]);
    let cofactor = |row: usize, column: usize| {
        let (r0, r1) = match row {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let (c0, c1) = match column {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let minor = at(r0, c0) * at(r1, c1) - at(r0, c1) * at(r1, c0);
        if (row + column).is_multiple_of(2) {
            minor
        } else {
            -minor
        }
    };
    let determinant = (0..3).map(|c| at(0, c) * cofactor(0, c)).sum::<f32>();
    if determinant.abs() < 1e-12 || !determinant.is_finite() {
        return None;
    }
    let mut out = [0.0; 16];
    out[10] = 1.0;
    for (row, &r) in [0, 1, 3].iter().enumerate() {
        for (column, &c) in [0, 1, 3].iter().enumerate() {
            // The inverse is the transposed matrix of cofactors over the
            // determinant.
            out[c * 4 + r] = cofactor(column, row) / determinant;
        }
    }
    Some(Mat4(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plane_map_is_inverted() {
        let m = Mat4::translation(10.0, 20.0, 5.0)
            .mul(&Mat4::scale(2.0, 4.0))
            .mul(&Mat4::rotation_z(30.0));
        let back = inverse_plane(&m).unwrap();
        let [x, y, _, w] = back.mul(&m).project(3.0, 7.0);
        assert!((x / w - 3.0).abs() < 1e-4 && (y / w - 7.0).abs() < 1e-4);
        assert!(inverse_plane(&Mat4::scale(0.0, 1.0)).is_none());
    }
}
