//! Text whose size the app asked for, and the reports of it.
//!
//! The scene does not lay text out: the display does, with its fonts. The
//! scene says which text to measure, and turns what the display measured
//! into the events to send, at most one for each change of size.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use viewwire_protocol::text_size;
use viewwire_protocol::v1::TextSizeEvent;

use super::Scene;
use crate::Text;

/// The size of a line of text, as the display laid it out, in logical
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextExtent {
    /// Its advance, which the horizontal alignment places.
    pub width: f32,
    /// Its line box, which the vertical alignment places.
    pub height: f32,
    /// From the top of the line box down to the baseline.
    pub baseline: f32,
}

/// The text of each layer that asks for its size, and what was reported.
#[derive(Debug, Default)]
pub(super) struct TextSizes {
    asked: HashMap<u32, Asked>,
    /// The layers whose text has not been measured since it changed.
    to_measure: BTreeSet<u32>,
}

#[derive(Debug)]
struct Asked {
    text: Arc<Text>,
    /// The last size reported, if any was.
    reported: Option<TextExtent>,
}

impl Scene {
    /// Notes what a transaction did to the text of the layers it
    /// `touched`: text that asks for its size and changed is to be
    /// measured, and text that stopped asking is forgotten.
    pub(super) fn note_text_changes(&mut self, touched: Vec<u32>) {
        let sizes = &mut self.text_sizes;
        for id in touched {
            let text = self
                .layers
                .get(&id)
                .and_then(|layer| layer.text.clone())
                .filter(|text| text.report_size);
            match (text, sizes.asked.get_mut(&id)) {
                (Some(text), Some(asked)) => {
                    if asked.text != text {
                        asked.text = text;
                        sizes.to_measure.insert(id);
                    }
                }
                (Some(text), None) => {
                    let reported = None;
                    sizes.asked.insert(id, Asked { text, reported });
                    sizes.to_measure.insert(id);
                }
                (None, _) => {
                    sizes.asked.remove(&id);
                    sizes.to_measure.remove(&id);
                }
            }
        }
    }

    /// Takes the text to measure, with its layer: text that asks for its
    /// size and has not been measured since it changed. The display lays
    /// each out, whether or not its layer is displayed, and passes the
    /// size to [`Scene::text_measured`].
    pub fn texts_to_measure(&mut self) -> Vec<(u32, Arc<Text>)> {
        let sizes = &mut self.text_sizes;
        std::mem::take(&mut sizes.to_measure)
            .into_iter()
            .filter_map(|id| Some((id, sizes.asked.get(&id)?.text.clone())))
            .collect()
    }

    /// The event to send the app for the size the display measured of the
    /// text of `layer`: `None` if the text no longer asks, if the size is
    /// the one reported last, or if it breaks a limit of the protocol.
    /// Fixed-pitch text is as wide as its cells, whatever was measured,
    /// and as high as a cell if it gives a cell height.
    pub fn text_measured(&mut self, layer: u32, size: TextExtent) -> Option<TextSizeEvent> {
        let asked = self.text_sizes.asked.get_mut(&layer)?;
        let size = TextExtent {
            width: asked.text.fixed_pitch_width().unwrap_or(size.width),
            height: asked.text.cell_height.unwrap_or(size.height),
            ..size
        };
        let event = TextSizeEvent {
            layer_id: layer,
            width: size.width,
            height: size.height,
            baseline: size.baseline,
        };
        if asked.reported == Some(size) || text_size::invalid(&event).is_some() {
            return None;
        }
        asked.reported = Some(size);
        Some(event)
    }

    /// Has every text that asks for its size measured again, as after the
    /// display's fonts changed. Only sizes that differ are reported.
    pub fn measure_texts_again(&mut self) {
        let sizes = &mut self.text_sizes;
        sizes.to_measure.extend(sizes.asked.keys());
    }
}
