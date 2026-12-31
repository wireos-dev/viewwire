//! Text fields, which the display edits with its platform's controls.

use viewwire_protocol::text_field::{MAX_PADDING, MAX_PLACEHOLDER_BYTES, MAX_VALUE_BYTES};
use viewwire_protocol::v1::text_field::{Kind, Purpose};

use super::*;

/// What a text field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextFieldKind {
    SingleLine,
    MultiLine,
    /// Rich text, whose value is Markdown.
    Rich,
}

/// What the text of a field is, which chooses a soft keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFieldPurpose {
    #[default]
    Text,
    Number,
    Search,
    Email,
    Url,
}

/// A validated `TextField`.
#[derive(Clone, Debug, PartialEq)]
pub struct TextField {
    pub kind: TextFieldKind,
    pub purpose: TextFieldPurpose,
    /// The text the app set, shown only once its revision is newer than
    /// any the display has shown.
    pub value: String,
    pub revision: u64,
    pub placeholder: String,
    pub font: Font,
    pub color: Color,
    pub alignment: HorizontalAlignment,
    pub padding_x: f32,
    pub padding_y: f32,
    /// The color of what the field draws to show a state, such as a
    /// checked checklist item's box.
    pub accent: Color,
}

/// A field's accent where the app sets none: Apple's systemBlue, the
/// accent of iOS and macOS unless the user or the app chooses another,
/// (0, 122, 255) in Apple's Human Interface Guidelines, Color.
pub const SYSTEM_ACCENT: Color = Color {
    red: 0.0,
    green: 122.0 / 255.0,
    blue: 1.0,
    alpha: 1.0,
};

/// The field a message describes, `None` for `KIND_NONE`, or what is
/// wrong with it.
pub(crate) fn text_field_from_message(
    field: &v1::TextField,
) -> Result<Option<Arc<TextField>>, Error> {
    let kind = match Kind::try_from(field.kind) {
        Ok(Kind::SingleLine) => TextFieldKind::SingleLine,
        Ok(Kind::MultiLine) => TextFieldKind::MultiLine,
        Ok(Kind::Rich) => TextFieldKind::Rich,
        // A kind from a newer protocol version is no field this display
        // can show.
        _ => return Ok(None),
    };
    let purpose = match Purpose::try_from(field.purpose) {
        Ok(Purpose::Number) => TextFieldPurpose::Number,
        Ok(Purpose::Search) => TextFieldPurpose::Search,
        Ok(Purpose::Email) => TextFieldPurpose::Email,
        Ok(Purpose::Url) => TextFieldPurpose::Url,
        _ => TextFieldPurpose::Text,
    };
    if field.value.len() > MAX_VALUE_BYTES {
        return Err(Error::OutOfRange("text field value"));
    }
    if field.placeholder.len() > MAX_PLACEHOLDER_BYTES {
        return Err(Error::OutOfRange("text field placeholder"));
    }
    let padding = |value: f32| {
        let value = finite(value, "text field padding")?;
        if (0.0..=MAX_PADDING).contains(&value) {
            Ok(value)
        } else {
            Err(Error::OutOfRange("text field padding"))
        }
    };
    let alignment = match v1::HorizontalAlignment::try_from(field.alignment) {
        Ok(v1::HorizontalAlignment::Center) => HorizontalAlignment::Center,
        Ok(v1::HorizontalAlignment::Right) => HorizontalAlignment::Right,
        _ => HorizontalAlignment::Left,
    };
    Ok(Some(Arc::new(TextField {
        kind,
        purpose,
        value: field.value.clone(),
        revision: field.revision,
        placeholder: field.placeholder.clone(),
        font: field
            .font
            .as_ref()
            .map(Font::try_from)
            .transpose()?
            .unwrap_or_default(),
        color: field
            .color
            .as_ref()
            .map(Color::try_from)
            .transpose()?
            .unwrap_or(Color {
                red: 0.0,
                green: 0.0,
                blue: 0.0,
                alpha: 1.0,
            }),
        alignment,
        padding_x: padding(field.padding_x)?,
        padding_y: padding(field.padding_y)?,
        accent: field
            .accent
            .as_ref()
            .map(Color::try_from)
            .transpose()?
            .unwrap_or(SYSTEM_ACCENT),
    })))
}
