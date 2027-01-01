//! Rust types for the ViewWire protocol, generated from
//! `proto/viewwire/v1/viewwire.proto` at build time, and the limits of
//! what the display sends, which both ends check: a key event, the
//! display's capabilities, a text size, a pointer's button and wheel,
//! and a text field; and of the one string a layer holds that leaves the
//! session, its link.

pub use prost::Message;

pub mod capabilities;
pub mod keys;
pub mod link;
pub mod pointer;
pub mod text_field;
pub mod text_size;

/// Version 1 of the protocol.
// Generated code: the operation oneof holds messages of very different
// sizes, which is how prost represents it.
#[allow(clippy::large_enum_variant)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/viewwire.v1.rs"));
}
