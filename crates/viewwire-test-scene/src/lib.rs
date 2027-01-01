//! The display's scene for tests written in TypeScript.
//!
//! What an app sends is applied to a [`Scene`] with the code the display
//! runs, so a test fails if the display would reject it, and the tests
//! ask what the display would draw and which layer is under a point.
//! `scripts/build-test-scene.sh` compiles this to WebAssembly.

use std::collections::HashMap;

use prost::Message;
use viewwire_display::{
    BlendMode, Color, DrawCommand, GesturePhase, Gradient, GradientShape, PointerPhase, Quad,
    Scene, SubtreeEffect, Text, TextExtent, cells,
};
use viewwire_protocol::v1::{AppToDisplay, app_to_display};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
#[derive(Default)]
pub struct TestScene {
    scene: Scene,
    /// Advances, in ems, of grapheme clusters that the test gave one of
    /// their own; see [`TestScene::set_advance`].
    advances: HashMap<String, f32>,
}

#[wasm_bindgen]
impl TestScene {
    #[wasm_bindgen(constructor)]
    pub fn new() -> TestScene {
        TestScene::default()
    }

    /// Applies one `AppToDisplay` message at time `now`, in milliseconds.
    /// Fails, leaving the scene as it was, if the display would reject it.
    pub fn apply(&mut self, message: &[u8], now: f64) -> Result<(), JsError> {
        apply(&mut self.scene, message, now).map_err(|error| JsError::new(&error))
    }

    /// The ID of the topmost layer at a point, or 0 if there is none.
    #[wasm_bindgen(js_name = hitTest)]
    pub fn hit_test(&self, x: f32, y: f32, now: f64) -> u32 {
        self.scene.hit_test(x, y, now).unwrap_or(0)
    }

    #[wasm_bindgen(js_name = layerCount)]
    pub fn layer_count(&self) -> usize {
        self.scene.layer_count()
    }

    /// What the scene draws at `now`, in drawing order, as JSON: an array
    /// of objects, each with a `kind` and what [`describe`] gives it.
    /// Layers drawn offscreen are given where they end up on screen.
    pub fn draw(&self, now: f64) -> String {
        let mut commands = Vec::new();
        self.scene.draw(now, &mut commands);
        let drawn: Vec<String> = DrawCommand::flatten_offscreen(&commands)
            .iter()
            .map(describe)
            .collect();
        format!("[{}]", drawn.join(","))
    }

    /// How many images the scene draws offscreen at `now`, one for each
    /// layer with a subtree effect or the like. `draw` does not show them.
    #[wasm_bindgen(js_name = offscreenCount)]
    pub fn offscreen_count(&self, now: f64) -> usize {
        let mut commands = Vec::new();
        self.scene.draw(now, &mut commands);
        let begins = |command: &&DrawCommand| matches!(command, DrawCommand::BeginOffscreen { .. });
        commands.iter().filter(begins).count()
    }

    /// The images the scene draws offscreen at `now`, in drawing order,
    /// as JSON: for each, where it is drawn, its `opacity`, and the
    /// strength of its `lens` if it is drawn through one.
    pub fn offscreens(&self, now: f64) -> String {
        let mut commands = Vec::new();
        self.scene.draw(now, &mut commands);
        let ends = |command: &&DrawCommand| matches!(command, DrawCommand::EndOffscreen { .. });
        let drawn: Vec<String> = commands.iter().filter(ends).map(describe).collect();
        format!("[{}]", drawn.join(","))
    }

    /// Whether what the scene draws at `now` is still changing by itself,
    /// so that the display would draw another frame.
    #[wasm_bindgen(js_name = isAnimating)]
    pub fn is_animating(&self, now: f64) -> bool {
        self.scene.draw(now, &mut Vec::new())
    }

    /// Turns a wheel over `layer`, or over no layer if it is 0, by `x` and
    /// `y` logical pixels. Returns whether a gesture value moved.
    pub fn wheel(&mut self, layer: u32, x: f32, y: f32, now: f64) -> bool {
        self.scene.wheel((layer != 0).then_some(layer), (x, y), now)
    }

    /// Settles on a snap point each gesture value that a wheel turned and
    /// has not turned for a while at `now`, as the display does every
    /// frame. Returns whether one began to settle.
    #[wasm_bindgen(js_name = settleWheels)]
    pub fn settle_wheels(&mut self, now: f64) -> bool {
        self.scene.settle_wheels(now)
    }

    /// The layer a wheel over `layer`, or over no layer if it is 0, is
    /// sent to as wheel events, or 0 if the display moves gesture values
    /// with it instead; `control` is whether Control is held.
    #[wasm_bindgen(js_name = wheelEventsLayer)]
    pub fn wheel_events_layer(&self, layer: u32, control: bool) -> u32 {
        self.scene
            .wheel_events_layer((layer != 0).then_some(layer), control)
            .unwrap_or(0)
    }

    /// Whether the display keeps the platform's context menu away over
    /// `layer`, or over no layer if it is 0.
    #[wasm_bindgen(js_name = contextMenuSuppressed)]
    pub fn context_menu_suppressed(&self, layer: u32) -> bool {
        self.scene
            .context_menu_suppressed((layer != 0).then_some(layer))
    }

    /// The link that a tap on `layer`, or on no layer if it is 0, opens,
    /// or the empty string for none.
    #[wasm_bindgen(js_name = linkAt)]
    pub fn link_at(&self, layer: u32) -> String {
        self.scene
            .link_at((layer != 0).then_some(layer))
            .map_or_else(String::new, |(_, link)| link.to_string())
    }

    /// Follows a pointer event at `now`, as the display does before it
    /// reports the event to the app: looks begin and end, and gesture
    /// values are dragged. `phase` is `down`, `move`, `up`, `cancel`, or
    /// `leave`, and `layer` the layer under the pointer, or 0 for none.
    /// Returns whether anything displayed changed.
    pub fn pointer(
        &mut self,
        phase: &str,
        pointer_id: u32,
        layer: u32,
        x: f32,
        y: f32,
        now: f64,
    ) -> Result<bool, JsError> {
        let phase = pointer_phase(phase).map_err(|error| JsError::new(&error))?;
        let layer = (layer != 0).then_some(layer);
        Ok(self.scene.pointer(phase, pointer_id, layer, (x, y), now))
    }

    /// The layer that has the keyboard focus, or 0 if none has: the
    /// display sends the app keys only while one has it, naming it.
    #[wasm_bindgen(js_name = keyboardFocus)]
    pub fn keyboard_focus(&self) -> u32 {
        self.scene.keyboard_focus().unwrap_or(0)
    }

    /// The text fields the scene shows at `now`, in drawing order, as
    /// JSON: an array of objects with `layer`, `kind`, `value`,
    /// `revision`, `placeholder`, `accent`, its red, green, blue, and
    /// alpha, and `rect`, the smallest rectangle on screen that holds the
    /// field.
    #[wasm_bindgen(js_name = textFields)]
    pub fn text_fields(&self, now: f64) -> String {
        let fields: Vec<String> = self
            .scene
            .text_fields(now)
            .iter()
            .map(|placed| {
                let quad = Quad {
                    transform: placed.transform,
                    width: placed.width,
                    height: placed.height,
                    corner_radius: 0.0,
                    clips: Default::default(),
                };
                let field = &placed.field;
                format!(
                    r#"{{"layer":{},"kind":"{:?}","value":{},"revision":{},"placeholder":{},"accent":[{},{},{},{}],{}}}"#,
                    placed.id,
                    field.kind,
                    string(&field.value),
                    field.revision,
                    string(&field.placeholder),
                    field.accent.red,
                    field.accent.green,
                    field.accent.blue,
                    field.accent.alpha,
                    rect(&quad)
                )
            })
            .collect();
        format!("[{}]", fields.join(","))
    }

    /// Gives text field `layer` the keyboard focus, as a press on its
    /// control does. Returns whether it is a text field.
    #[wasm_bindgen(js_name = focusTextField)]
    pub fn focus_text_field(&mut self, layer: u32) -> bool {
        self.scene.focus_text_field(layer)
    }

    /// Takes the focus from text field `layer`, as its control does when
    /// it loses the platform's. Returns whether it had it.
    #[wasm_bindgen(js_name = blurTextField)]
    pub fn blur_text_field(&mut self, layer: u32) -> bool {
        self.scene.blur_text_field(layer)
    }

    /// Takes the commands the app sent rich text fields, as JSON: an
    /// array of `[layer, command]`, the command as the display names it,
    /// such as `"Bold"`.
    #[wasm_bindgen(js_name = takeTextFieldCommands)]
    pub fn take_text_field_commands(&mut self) -> String {
        let commands: Vec<String> = self
            .scene
            .take_text_field_commands()
            .iter()
            .map(|(layer, command)| format!(r#"[{layer},"{command:?}"]"#))
            .collect();
        format!("[{}]", commands.join(","))
    }

    /// Takes the gesture events the display would send to the app, as
    /// JSON: an array of objects with `phase`, `layer`, `value`, and
    /// `span`.
    #[wasm_bindgen(js_name = takeGestureEvents)]
    pub fn take_gesture_events(&mut self) -> String {
        let events: Vec<String> = self
            .scene
            .take_gesture_events()
            .iter()
            .map(|event| {
                let phase = match event.phase {
                    GesturePhase::Began => "began",
                    GesturePhase::Changed => "changed",
                    GesturePhase::Ended => "ended",
                };
                format!(
                    r#"{{"phase":"{phase}","layer":{},"value":{},"span":{}}}"#,
                    event.layer,
                    number(event.value),
                    number(event.span)
                )
            })
            .collect();
        format!("[{}]", events.join(","))
    }

    /// Measures the text that asks for its size and changed, as the
    /// display does in a frame, and takes the sizes it would report, as
    /// JSON: an array of objects with `layer`, `width`, `height`, and
    /// `baseline`. Its fonts are those of [`measure`].
    #[wasm_bindgen(js_name = measureTexts)]
    pub fn measure_texts(&mut self) -> String {
        let mut reports = Vec::new();
        for (layer, text) in self.scene.texts_to_measure() {
            let size = measure(&text, &self.advances);
            if let Some(event) = self.scene.text_measured(layer, size) {
                reports.push(format!(
                    r#"{{"layer":{},"width":{},"height":{},"baseline":{}}}"#,
                    event.layer_id,
                    number(event.width),
                    number(event.height),
                    number(event.baseline)
                ));
            }
        }
        format!("[{}]", reports.join(","))
    }

    /// Gives a grapheme cluster an advance of `ems` in the test's fonts,
    /// as another display's fonts may, such as a Mac's, whose `⌘` is
    /// nearly an em wide, and has all text measured again, as when the
    /// display's fonts change.
    #[wasm_bindgen(js_name = setAdvance)]
    pub fn set_advance(&mut self, cluster: String, ems: f32) {
        self.advances.insert(cluster, ems);
        self.scene.measure_texts_again();
    }
}

/// The size of `text` in the test's fonts, whatever the family: every
/// grapheme cluster advances half an em, or a whole one if it is wide,
/// and a line is 1.25 ems high, with the baseline 1 em down, but for the
/// clusters given an advance of their own in `advances`. Fixed-pitch text
/// is as wide as its cells, which the scene sees to.
fn measure(text: &Text, advances: &HashMap<String, f32>) -> TextExtent {
    let size = text.font.size;
    let ems: f32 = cells(&text.content)
        .map(|cell| {
            let own = advances.get(cell.cluster).copied();
            own.unwrap_or(cell.cells as f32 / 2.0)
        })
        .sum();
    TextExtent {
        width: ems * size,
        height: size * 1.25,
        baseline: size,
    }
}

fn apply(scene: &mut Scene, message: &[u8], now: f64) -> Result<(), String> {
    let message = AppToDisplay::decode(message).map_err(|error| error.to_string())?;
    let Some(app_to_display::Body::Transaction(transaction)) = message.body else {
        return Ok(());
    };
    scene
        .apply(&transaction, now)
        .map_err(|error| format!("invalid transaction: {error}"))
}

/// The phase of a pointer event that a test names.
fn pointer_phase(name: &str) -> Result<PointerPhase, String> {
    match name {
        "down" => Ok(PointerPhase::Down),
        "move" => Ok(PointerPhase::Move),
        "up" => Ok(PointerPhase::Up),
        "cancel" => Ok(PointerPhase::Cancel),
        "leave" => Ok(PointerPhase::Leave),
        other => Err(format!("unknown pointer phase: {other}")),
    }
}

/// One draw command as a JSON object: its `kind`, the `rect` its quad
/// covers on screen as `[x, y, width, height]`, and its color, text, or
/// URL, where it has one. A gradient has the color of its first stop, how
/// it is blended, `normal` or `add`, its `shape`, and how many `stops` it
/// has. A fill that a light gives a highlight has the highlight at its
/// `center`, and its `brightness`. An image drawn offscreen has its
/// `opacity`, and the strength of its `lens` if it has one. A blurred
/// backdrop has its standard deviation, `sigma`, and its `opacity`.
fn describe(command: &DrawCommand) -> String {
    match command {
        DrawCommand::Shadow { quad, color, .. } => {
            format!(r#"{{"kind":"shadow",{},{}}}"#, rect(quad), rgba(color))
        }
        DrawCommand::Backdrop {
            quad,
            sigma,
            opacity,
        } => format!(
            r#"{{"kind":"backdrop",{},"sigma":{},"opacity":{}}}"#,
            rect(quad),
            number(*sigma),
            number(*opacity)
        ),
        DrawCommand::Fill {
            quad,
            color,
            highlight,
            ..
        } => {
            // What a light adds where the layer reflects it toward the eye.
            let highlight = highlight.map_or_else(String::new, |highlight| {
                format!(
                    r#","highlight":{{"center":{},"brightness":{}}}"#,
                    number(highlight.at(quad.width / 2.0, quad.height / 2.0)),
                    number(highlight.brightness)
                )
            });
            format!(
                r#"{{"kind":"fill",{},{}{highlight}}}"#,
                rect(quad),
                rgba(color)
            )
        }
        DrawCommand::Gradient {
            quad,
            gradient,
            blend,
            ..
        } => {
            // The color of the first stop tells how opaque the layer is.
            let first = gradient.stops().first();
            let color = first.map_or_else(String::new, |stop| format!(",{}", rgba(&stop.color)));
            let blend = match blend {
                BlendMode::Normal => "normal",
                BlendMode::Add => "add",
            };
            let shape = shape(gradient);
            format!(
                r#"{{"kind":"gradient",{}{color},"blend":"{blend}","shape":{shape},"stops":{}}}"#,
                rect(quad),
                gradient.stops().len()
            )
        }
        DrawCommand::Image {
            quad, url, tint, ..
        } => format!(
            r#"{{"kind":"image",{},{},"url":{}}}"#,
            rect(quad),
            rgba(tint),
            string(url)
        ),
        DrawCommand::Text {
            quad,
            text,
            color,
            gradient,
            ..
        } => {
            // A gradient that fills the text, by its shape and its stops.
            let gradient = gradient.as_ref().map_or_else(String::new, |gradient| {
                let stops: Vec<String> = gradient
                    .stops()
                    .iter()
                    .map(|stop| format!("[{},{}]", number(stop.position), components(&stop.color)))
                    .collect();
                format!(
                    r#","gradient":{{"shape":{},"stops":[{}]}}"#,
                    shape(gradient),
                    stops.join(",")
                )
            });
            format!(
                r#"{{"kind":"text",{},{},"text":{},"fontSize":{}{gradient}}}"#,
                rect(quad),
                rgba(color),
                string(&text.content),
                number(text.font.size)
            )
        }
        DrawCommand::BeginOffscreen { .. } => r#"{"kind":"beginOffscreen"}"#.to_owned(),
        DrawCommand::EndOffscreen {
            quad,
            opacity,
            effect,
            ..
        } => {
            let SubtreeEffect::Lens(lens) = effect;
            format!(
                r#"{{"kind":"endOffscreen",{},"opacity":{},"lens":{}}}"#,
                rect(quad),
                number(*opacity),
                number(lens.strength)
            )
        }
    }
}

/// A gradient's shape, as JSON.
fn shape(gradient: &Gradient) -> String {
    let pair = |[x, y]: [f32; 2]| format!("[{},{}]", number(x), number(y));
    match gradient.shape {
        GradientShape::Linear { start, end } => {
            format!(r#"{{"start":{},"end":{}}}"#, pair(start), pair(end))
        }
        GradientShape::Radial { center, radius } => {
            format!(r#"{{"center":{},"radius":{}}}"#, pair(center), pair(radius))
        }
    }
}

fn rect(quad: &Quad) -> String {
    let corner = |x, y| {
        let [x, y, _, w] = quad.transform.project(x, y);
        (x / w, y / w)
    };
    let (x0, y0) = corner(0.0, 0.0);
    let (x1, y1) = corner(quad.width, quad.height);
    format!(
        r#""rect":[{},{},{},{}],"cornerRadius":{}"#,
        number(x0),
        number(y0),
        number(x1 - x0),
        number(y1 - y0),
        number(quad.corner_radius)
    )
}

fn rgba(color: &Color) -> String {
    format!(r#""color":{}"#, components(color))
}

/// A color's red, green, blue, and alpha, as a JSON array.
fn components(color: &Color) -> String {
    format!(
        "[{},{},{},{}]",
        number(color.red),
        number(color.green),
        number(color.blue),
        number(color.alpha)
    )
}

/// A number as JSON, which has no infinity and no NaN.
fn number(value: f32) -> String {
    if value.is_finite() {
        value.to_string()
    } else {
        "null".to_owned()
    }
}

/// A string as JSON.
fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use viewwire_protocol::v1::{
        Color as WireColor, LayerProperties, Operation, Rect, SetLayer, SetRoot, Text, Transaction,
        operation::Kind,
    };

    /// A transaction that makes one layer, at (10, 20) and 30 by 40, with
    /// `properties` besides.
    fn layer(properties: LayerProperties) -> Vec<u8> {
        let frame = Rect {
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 40.0,
        };
        let set = Kind::SetLayer(SetLayer {
            id: 1,
            properties: Some(LayerProperties {
                frame: Some(frame),
                ..properties
            }),
            children: None,
        });
        let root = Kind::SetRoot(SetRoot { id: 1 });
        let operations = [set, root]
            .map(|kind| Operation { kind: Some(kind) })
            .to_vec();
        let body = app_to_display::Body::Transaction(Transaction { operations });
        AppToDisplay { body: Some(body) }.encode_to_vec()
    }

    fn message(text: &str) -> Vec<u8> {
        layer(LayerProperties {
            background_color: Some(WireColor {
                red: 1.0,
                green: 0.5,
                blue: 0.0,
                alpha: 1.0,
            }),
            text: Some(Text {
                content: text.to_owned(),
                ..Text::default()
            }),
            ..LayerProperties::default()
        })
    }

    #[test]
    fn a_gradient_is_described_by_its_first_color_its_blending_and_its_shape() {
        use viewwire_protocol::v1::{Gradient, GradientStop, RadialGradient, gradient::Shape};
        let stop = |position, alpha| GradientStop {
            position,
            color: Some(WireColor {
                red: 1.0,
                green: 0.0,
                blue: 0.0,
                alpha,
            }),
        };
        let gradient = Gradient {
            shape: Some(Shape::Radial(RadialGradient {
                center_x: 0.5,
                center_y: 0.5,
                radius_x: 0.5,
                radius_y: 0.5,
            })),
            stops: vec![stop(0.0, 1.0), stop(1.0, 0.0)],
        };
        let mut scene = Scene::new();
        let glow = LayerProperties {
            background_gradient: Some(gradient),
            blend_mode: Some(1),
            opacity: Some(0.5),
            ..LayerProperties::default()
        };
        apply(&mut scene, &layer(glow), 0.0).unwrap();
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        let drawn: Vec<String> = commands.iter().map(describe).collect();
        assert_eq!(
            drawn,
            [concat!(
                r#"{"kind":"gradient","rect":[10,20,30,40],"cornerRadius":0,"#,
                r#""color":[1,0,0,0.5],"blend":"add","#,
                r#""shape":{"center":[0.5,0.5],"radius":[0.5,0.5]},"stops":2}"#
            )]
        );
    }

    #[test]
    fn a_text_gradient_is_described_by_its_shape_and_stops() {
        use viewwire_protocol::v1::{Gradient, GradientStop, LinearGradient, gradient::Shape};
        let stop = |position, red| GradientStop {
            position,
            color: Some(WireColor {
                red,
                green: 0.0,
                blue: 0.0,
                alpha: 1.0,
            }),
        };
        let gradient = Gradient {
            shape: Some(Shape::Linear(LinearGradient {
                start_x: 0.0,
                start_y: 0.5,
                end_x: 1.0,
                end_y: 0.5,
            })),
            stops: vec![stop(0.0, 1.0), stop(1.0, 0.5)],
        };
        let mut scene = Scene::new();
        let text = LayerProperties {
            text: Some(Text {
                content: "Hi".to_owned(),
                ..Text::default()
            }),
            text_gradient: Some(gradient),
            ..LayerProperties::default()
        };
        apply(&mut scene, &layer(text), 0.0).unwrap();
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        let drawn: Vec<String> = commands.iter().map(describe).collect();
        assert_eq!(
            drawn,
            [concat!(
                r#"{"kind":"text","rect":[10,20,30,40],"cornerRadius":0,"#,
                r#""color":[0,0,0,1],"text":"Hi","fontSize":16,"#,
                r#""gradient":{"shape":{"start":[0,0.5],"end":[1,0.5]},"#,
                r#""stops":[[0,[1,0,0,1]],[1,[0.5,0,0,1]]]}}"#
            )]
        );
    }

    #[test]
    fn what_is_drawn_is_described_as_json() {
        let mut scene = Scene::new();
        apply(&mut scene, &message("a \"b\"\n"), 0.0).unwrap();
        let mut commands = Vec::new();
        scene.draw(0.0, &mut commands);
        let drawn: Vec<String> = commands.iter().map(describe).collect();
        assert_eq!(
            drawn[0],
            r#"{"kind":"fill","rect":[10,20,30,40],"cornerRadius":0,"color":[1,0.5,0,1]}"#
        );
        assert!(drawn[1].starts_with(r#"{"kind":"text","rect":[10,20,30,40]"#));
        assert!(
            drawn[1].contains(r#""text":"a \"b\"\u000a""#),
            "{}",
            drawn[1]
        );
    }

    #[test]
    fn a_lit_fill_is_described_with_its_highlight() {
        use viewwire_protocol::v1::{LayerList, Light};
        // A red layer under a light that shines from the eye, straight at
        // it: the highlight is full at its center.
        let lit = |specular: f32| {
            let light = Light {
                direction_z: 1.0,
                specular: Some(specular),
                highlight_brightness: Some(4.0),
                ..Light::default()
            };
            let layer = |id, properties, children| {
                let kind = Kind::SetLayer(SetLayer {
                    id,
                    properties: Some(properties),
                    children,
                });
                Operation { kind: Some(kind) }
            };
            let frame = Some(Rect {
                x: 0.0,
                y: 0.0,
                width: 30.0,
                height: 40.0,
            });
            let red = LayerProperties {
                frame,
                background_color: Some(WireColor {
                    red: 1.0,
                    green: 0.0,
                    blue: 0.0,
                    alpha: 1.0,
                }),
                ..LayerProperties::default()
            };
            let stage = LayerProperties {
                frame,
                child_light: Some(light),
                ..LayerProperties::default()
            };
            let root = Kind::SetRoot(SetRoot { id: 1 });
            let operations = vec![
                layer(2, red, None),
                layer(1, stage, Some(LayerList { ids: vec![2] })),
                Operation { kind: Some(root) },
            ];
            let body = app_to_display::Body::Transaction(Transaction { operations });
            let message = AppToDisplay { body: Some(body) }.encode_to_vec();
            let mut scene = Scene::new();
            apply(&mut scene, &message, 0.0).unwrap();
            let mut commands = Vec::new();
            scene.draw(0.0, &mut commands);
            describe(&commands[0])
        };
        assert!(
            lit(0.5).ends_with(r#","highlight":{"center":0.5,"brightness":4}}"#),
            "{}",
            lit(0.5)
        );
        assert!(!lit(0.0).contains("highlight"), "{}", lit(0.0));
    }

    #[test]
    fn a_pointer_phase_is_named_as_the_app_side_names_it() {
        assert_eq!(pointer_phase("down"), Ok(PointerPhase::Down));
        assert_eq!(pointer_phase("leave"), Ok(PointerPhase::Leave));
        assert!(pointer_phase("Down").is_err());
    }

    #[test]
    fn what_the_display_would_reject_is_an_error() {
        let mut scene = Scene::new();
        assert!(apply(&mut scene, b"not a message", 0.0).is_err());
        assert_eq!(number(f32::NAN), "null");
    }
}
