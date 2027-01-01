use std::collections::HashMap;

use viewwire_protocol::v1::{
    self, LayerList, LayerProperties, Operation, RemoveLayer, SetKeyboardFocus, SetLayer, SetRoot,
    operation::Kind,
};

use crate::{
    BlendMode, Capabilities, Color, CubicBezier, Gradient, Light, Rect, Shadow, SubtreeEffect,
    Text, Transform,
};

/// Identifies a layer. Assigned by [`SceneProxy::create_layer`]; never 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(u32);

impl LayerId {
    /// The ID as it appears on the wire.
    pub fn get(self) -> u32 {
        self.0
    }

    /// Converts a wire ID, mapping 0 to `None`.
    pub fn from_wire(id: u32) -> Option<LayerId> {
        (id != 0).then_some(LayerId(id))
    }
}

/// Layer properties to set or animate. Only the fields that are `Some` are
/// sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props {
    pub frame: Option<Rect>,
    pub opacity: Option<f32>,
    pub background_color: Option<Color>,
    /// Text drawn in the frame. Text with empty content removes it. Cannot
    /// be animated.
    pub text: Option<Text>,
    pub text_color: Option<Color>,
    pub transform: Option<Transform>,
    /// Distance of the eye for the children; 0 means no perspective.
    pub child_perspective: Option<f32>,
    /// Whether the layer's own content shows when its back faces the display.
    /// Cannot be animated.
    pub backface_visible: Option<bool>,
    pub shadow: Option<Shadow>,
    /// Light for the descendants; [`Light::NONE`] removes it. Animates only
    /// between two lights.
    pub child_light: Option<Light>,
    /// Radius of the corners; the background, text, shadow, and hit testing
    /// follow it, children do not.
    pub corner_radius: Option<f32>,
    /// Drawn over the background color; [`Gradient::none`] removes it.
    /// Animates only between gradients of the same shape and number of
    /// stops.
    pub background_gradient: Option<Gradient>,
    /// How the layer's own content combines with what is beneath it.
    /// Cannot be animated.
    pub blend_mode: Option<BlendMode>,
    /// Draws the layer and its descendants as one image through an effect;
    /// [`SubtreeEffect::None`] removes it. Animates only between effects of
    /// the same kind.
    pub subtree_effect: Option<SubtreeEffect>,
    /// The path, on the server the session came from, of an image that the
    /// display downloads and draws over the background color, covering the
    /// frame; an empty path removes it. Cannot be animated.
    pub background_image: Option<String>,
    /// Whether presses pass through the layer itself to the layers beneath
    /// it; its children are still hit. Cannot be animated.
    pub pointer_transparent: Option<bool>,
    /// Whether the layer clips its descendants to its frame, following its
    /// rounded corners, which flattens them into its plane. Cannot be
    /// animated.
    pub clips_children: Option<bool>,
    /// Whether the secondary button is the app's over the layer and its
    /// descendants, so that the display shows no context menu of its own
    /// there. Cannot be animated.
    pub suppress_context_menu: Option<bool>,
    /// Whether the display reports a wheel over the layer and its
    /// descendants to the app, to [`SceneGraphApp::wheel`], instead of
    /// moving gesture values with it. Cannot be animated.
    ///
    /// [`SceneGraphApp::wheel`]: crate::SceneGraphApp::wheel
    pub wheel_events: Option<bool>,
    /// Makes the layer a text field, which the display edits with its
    /// platform's own control placed over the layer; see
    /// [`SceneGraphApp::text_field`]. Cannot be animated.
    ///
    /// [`SceneGraphApp::text_field`]: crate::SceneGraphApp::text_field
    pub text_field: Option<v1::TextField>,
    /// Blurs what is drawn beneath the layer, inside its frame, for
    /// frosted glass: the radius in logical pixels, from 0 to 100; 0
    /// removes the blur.
    pub backdrop_blur: Option<f32>,
    /// Fills the text's glyphs instead of the text color, laid out across
    /// the frame; [`Gradient::none`] removes it. Animates as the
    /// background gradient does. A display without the feature
    /// `text-gradients` draws the text in its color.
    pub text_gradient: Option<Gradient>,
    /// An https: address that a tap on the layer or its descendants opens
    /// in a new window of the display's browser; the empty string
    /// removes it. Cannot be animated. A display without the feature
    /// `links` ignores it.
    pub link: Option<String>,
}

impl Props {
    pub fn new() -> Self {
        Props::default()
    }

    /// Whether these set only what a look or a gesture binding may set:
    /// opacity, background color, text color, transform, and shadow.
    fn is_look(&self) -> bool {
        let rest = Props {
            opacity: None,
            background_color: None,
            text_color: None,
            transform: None,
            shadow: None,
            ..self.clone()
        };
        rest == Props::new()
    }

    pub fn frame(mut self, frame: Rect) -> Self {
        self.frame = Some(frame);
        self
    }

    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = Some(opacity);
        self
    }

    pub fn background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    pub fn text(mut self, text: Text) -> Self {
        self.text = Some(text);
        self
    }

    pub fn text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    pub fn transform(mut self, transform: Transform) -> Self {
        self.transform = Some(transform);
        self
    }

    pub fn child_perspective(mut self, distance: f32) -> Self {
        self.child_perspective = Some(distance);
        self
    }

    pub fn backface_visible(mut self, visible: bool) -> Self {
        self.backface_visible = Some(visible);
        self
    }

    pub fn shadow(mut self, shadow: Shadow) -> Self {
        self.shadow = Some(shadow);
        self
    }

    pub fn child_light(mut self, light: Light) -> Self {
        self.child_light = Some(light);
        self
    }

    pub fn corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = Some(radius);
        self
    }

    pub fn background_gradient(mut self, gradient: Gradient) -> Self {
        self.background_gradient = Some(gradient);
        self
    }

    pub fn blend_mode(mut self, mode: BlendMode) -> Self {
        self.blend_mode = Some(mode);
        self
    }

    /// Sets the background image to the one at `path`, such as
    /// `/images/background.jpg`, on the server the session came from. The
    /// server must serve it over HTTP; an empty path removes it.
    pub fn background_image(mut self, path: impl Into<String>) -> Self {
        self.background_image = Some(path.into());
        self
    }

    pub fn subtree_effect(mut self, effect: SubtreeEffect) -> Self {
        self.subtree_effect = Some(effect);
        self
    }

    pub fn pointer_transparent(mut self, transparent: bool) -> Self {
        self.pointer_transparent = Some(transparent);
        self
    }

    pub fn clips_children(mut self, clips: bool) -> Self {
        self.clips_children = Some(clips);
        self
    }

    pub fn suppress_context_menu(mut self, suppress: bool) -> Self {
        self.suppress_context_menu = Some(suppress);
        self
    }

    pub fn wheel_events(mut self, wheel_events: bool) -> Self {
        self.wheel_events = Some(wheel_events);
        self
    }

    pub fn text_field(mut self, field: v1::TextField) -> Self {
        self.text_field = Some(field);
        self
    }

    pub fn backdrop_blur(mut self, radius: f32) -> Self {
        self.backdrop_blur = Some(radius);
        self
    }

    pub fn text_gradient(mut self, gradient: Gradient) -> Self {
        self.text_gradient = Some(gradient);
        self
    }

    pub fn link(mut self, link: impl Into<String>) -> Self {
        self.link = Some(link.into());
        self
    }

    fn into_message(self) -> LayerProperties {
        let message = LayerProperties {
            frame: self.frame,
            opacity: self.opacity,
            background_color: self.background_color,
            text: self.text.map(Text::into_message),
            text_color: self.text_color,
            transform: self.transform.map(Transform::to_message),
            child_perspective: self.child_perspective,
            backface_visible: self.backface_visible,
            shadow: self.shadow.map(Shadow::to_message),
            child_light: self.child_light.map(Light::to_message),
            corner_radius: self.corner_radius,
            background_gradient: self.background_gradient.as_ref().map(Gradient::to_message),
            blend_mode: self.blend_mode.map(|mode| mode as i32),
            subtree_effect: self.subtree_effect.map(SubtreeEffect::to_message),
            background_image: self.background_image.map(|url| v1::Image { url }),
            pointer_transparent: self.pointer_transparent,
            clips_children: self.clips_children,
            suppress_context_menu: self.suppress_context_menu,
            wheel_events: self.wheel_events,
            text_field: self.text_field,
            backdrop_blur: self.backdrop_blur,
            text_gradient: self.text_gradient.as_ref().map(Gradient::to_message),
            link: self.link,
        };
        crate::checks::props(&message);
        message
    }
}

/// Timing of an animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub duration_ms: u32,
    pub delay_ms: u32,
    /// Linear if `None`.
    pub easing: Option<CubicBezier>,
    /// How many times it plays, at least 1; `None` is forever.
    pub plays: Option<u32>,
    /// Whether each play goes to the target and back, ending where it
    /// started.
    pub autoreverse: bool,
    /// Whether an animation that plays forever plays in step with the
    /// display's clock; see [`Transition::in_step`].
    pub in_step: bool,
}

impl Transition {
    pub const fn new(duration_ms: u32, easing: CubicBezier) -> Self {
        Transition {
            duration_ms,
            delay_ms: 0,
            easing: Some(easing),
            plays: Some(1),
            autoreverse: false,
            in_step: false,
        }
    }

    /// Waits before the first play.
    pub const fn delay(mut self, delay_ms: u32) -> Self {
        self.delay_ms = delay_ms;
        self
    }

    /// Plays `plays` times in all.
    ///
    /// # Panics
    ///
    /// If `plays` is 0.
    pub const fn plays(mut self, plays: u32) -> Self {
        assert!(plays > 0, "an animation plays at least once");
        self.plays = Some(plays);
        self
    }

    /// Plays until it is replaced, or the property is set.
    pub const fn forever(mut self) -> Self {
        self.plays = None;
        self
    }

    /// Goes to the target and back on each play, taking twice the duration;
    /// the layer is left at the start value.
    pub const fn autoreverse(mut self) -> Self {
        self.autoreverse = true;
        self
    }

    /// Plays forever in step with the display's clock: as though it had
    /// started at the delay past the last time the clock read a whole
    /// multiple of the period, the duration, or twice that with
    /// autoreverse. Animations with the same period and delay then play
    /// together, whenever and by whichever app they were sent.
    pub const fn in_step(mut self) -> Self {
        self.plays = None;
        self.in_step = true;
        self
    }
}

/// What the display shows a layer as, by itself, while a pointer hovers over
/// it or presses it: values shown on top of the layer's own, and the
/// transitions to and from them. See [`SceneProxy::set_looks`].
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    props: Props,
    enter: Transition,
    exit: Transition,
}

impl Look {
    /// Shows `props`, fading to them with `enter` when the state begins and
    /// back with `exit` when it ends.
    ///
    /// # Panics
    ///
    /// If `props` sets anything other than opacity, background color, text
    /// color, transform, and shadow, or a transition has a delay, repeats,
    /// or reverses.
    pub fn new(props: Props, enter: Transition, exit: Transition) -> Look {
        assert!(
            props.is_look(),
            "a look sets only opacity, background color, text color, transform, and shadow"
        );
        for transition in [enter, exit] {
            assert!(
                transition.delay_ms == 0 && transition.plays == Some(1) && !transition.autoreverse,
                "a look's transitions play once, without a delay"
            );
        }
        Look { props, enter, exit }
    }

    fn into_message(self) -> v1::Look {
        v1::Look {
            properties: Some(self.props.into_message()),
            enter_ms: self.enter.duration_ms,
            enter_easing: self.enter.easing,
            exit_ms: self.exit.duration_ms,
            exit_easing: self.exit.easing,
        }
    }
}

/// The most layers one gesture value binds, as the display allows.
const MAX_BINDINGS: usize = 16;
/// The most snap points one gesture value has, as the display allows.
const MAX_SNAP_POINTS: usize = 16;

/// A number from 0 to 1 that the display changes by itself while a pointer
/// drags on a layer, its handle, and that bound layers follow. See
/// [`SceneProxy::set_gesture_value`].
#[derive(Clone, Debug, PartialEq)]
pub struct GestureValue {
    vertical: bool,
    start: f32,
    end: f32,
    value: f32,
    bindings: Vec<(LayerId, Props, Props)>,
    relative: bool,
    snap_points: Vec<f32>,
    tap_to_next: bool,
    transition: Option<Transition>,
    deceleration_rate: f32,
    wheel: bool,
    rubber_band: f32,
    paired: bool,
}

/// How fast a released gesture value slows down: the fraction of its speed
/// it keeps each millisecond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deceleration(f32);

impl Deceleration {
    /// Ordinary scrolling.
    pub const NORMAL: Deceleration = Deceleration(0.998);
    /// Stops sooner, as for a picker.
    pub const FAST: Deceleration = Deceleration(0.99);

    /// Keeps `rate` of the speed each millisecond.
    ///
    /// # Panics
    ///
    /// If `rate` is not from 0.9 to below 1.
    pub fn new(rate: f32) -> Deceleration {
        assert!(
            (0.9..1.0).contains(&rate),
            "a deceleration rate is from 0.9 to below 1"
        );
        Deceleration(rate)
    }
}

impl GestureValue {
    /// A value that follows the pointer's x in the handle's coordinates: 0
    /// at `start`, 1 at `end`, clamped beyond them.
    ///
    /// # Panics
    ///
    /// If `start` and `end` are equal or not finite.
    pub fn horizontal(start: f32, end: f32, value: f32) -> GestureValue {
        GestureValue::new(false, start, end, value)
    }

    /// A value that follows the pointer's y, as [`GestureValue::horizontal`]
    /// follows its x.
    pub fn vertical(start: f32, end: f32, value: f32) -> GestureValue {
        GestureValue::new(true, start, end, value)
    }

    fn new(vertical: bool, start: f32, end: f32, value: f32) -> GestureValue {
        assert!(
            start.is_finite() && end.is_finite() && start != end,
            "a gesture value needs two different finite ends"
        );
        GestureValue {
            vertical,
            start,
            end,
            value: if value.is_nan() {
                0.0
            } else {
                value.clamp(0.0, 1.0)
            },
            bindings: Vec::new(),
            relative: false,
            snap_points: Vec::new(),
            tap_to_next: false,
            transition: None,
            deceleration_rate: 0.0,
            wheel: false,
            rubber_band: 0.0,
            paired: false,
        }
    }

    /// Makes the value move on when released while moving, slowing down
    /// as `deceleration` says, as scrolling does. With snap points, it
    /// settles on the one nearest where it would stop.
    pub fn momentum(mut self, deceleration: Deceleration) -> GestureValue {
        self.deceleration_rate = deceleration.0;
        self
    }

    /// Makes a wheel, or a trackpad's scrolling, over the handle move the
    /// value, as dragging the pointer the other way would.
    pub fn wheel(mut self) -> GestureValue {
        self.wheel = true;
        self
    }

    /// Lets a pointer pull the value beyond its ends, by `length` logical
    /// pixels at most, ever less the further it goes; released there, the
    /// value springs back, and a fling that reaches an end bounces. The
    /// bound layers move beyond what they show at the ends. The app still
    /// hears only values from 0 to 1. For a scroll view, the length is the
    /// view's along its axis.
    ///
    /// # Panics
    ///
    /// If `length` is negative or not finite.
    pub fn rubber_band(mut self, length: f32) -> GestureValue {
        assert!(
            length.is_finite() && length >= 0.0,
            "a rubber band's length is not negative"
        );
        self.rubber_band = length;
        self
    }

    /// Makes the value move with the pointer from where it is, as far as
    /// the pointer moves, instead of jumping to the pointer.
    pub fn relative(mut self) -> GestureValue {
        self.relative = true;
        self
    }

    /// Pairs the value with one along the other axis: a pointer that takes
    /// this handle also drags the nearest paired value above it along the
    /// other axis, so that two values move a layer in two dimensions.
    pub fn paired(mut self) -> GestureValue {
        self.paired = true;
        self
    }

    /// Makes the value settle on the nearest of `points`, from 0 to 1,
    /// when its pointer is released.
    ///
    /// # Panics
    ///
    /// If a point is outside 0 to 1, or there are more than 16.
    pub fn snap_points(mut self, points: &[f32]) -> GestureValue {
        assert!(
            points.iter().all(|point| (0.0..=1.0).contains(point)),
            "snap points are from 0 to 1"
        );
        assert!(
            points.len() <= MAX_SNAP_POINTS,
            "a gesture value has at most {MAX_SNAP_POINTS} snap points"
        );
        self.snap_points = points.to_vec();
        self
    }

    /// Makes a tap move the value to the next snap point, wrapping from the
    /// highest to the lowest, as a toggle flips, instead of settling on the
    /// nearest.
    pub fn tap_to_next_snap_point(mut self) -> GestureValue {
        self.tap_to_next = true;
        self
    }

    /// How the value moves when no pointer drags it: settling on a snap
    /// point, and to a value set later. Without one, it moves at once.
    ///
    /// # Panics
    ///
    /// If the transition has a delay, repeats, or reverses.
    pub fn transition(mut self, transition: Transition) -> GestureValue {
        assert!(
            transition.delay_ms == 0 && transition.plays == Some(1) && !transition.autoreverse,
            "a gesture value's transition plays once, without a delay"
        );
        self.transition = Some(transition);
        self
    }

    /// Makes `layer` show `at_start` when the value is 0 and `at_end` when
    /// it is 1, interpolated in between, instead of its own values for
    /// those properties.
    ///
    /// # Panics
    ///
    /// If the two set different properties, or anything a look may not set
    /// (see [`Look::new`]), or if this is the 17th binding.
    pub fn bind(mut self, layer: LayerId, at_start: Props, at_end: Props) -> GestureValue {
        assert!(
            at_start.is_look() && at_end.is_look(),
            "a binding sets only opacity, background color, text color, transform, and shadow"
        );
        let present = |props: &Props| {
            [
                props.opacity.is_some(),
                props.background_color.is_some(),
                props.text_color.is_some(),
                props.transform.is_some(),
                props.shadow.is_some(),
            ]
        };
        assert!(
            present(&at_start) == present(&at_end),
            "a binding sets the same properties at both ends"
        );
        assert!(
            self.bindings.len() < MAX_BINDINGS,
            "a gesture value binds at most {MAX_BINDINGS} layers"
        );
        self.bindings.push((layer, at_start, at_end));
        self
    }
}

/// Values an animation passes through on its way to its target, making it
/// a timeline, as for a bounce that overshoots and settles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keyframes {
    keyframes: Vec<(f32, Props)>,
    easing: Option<CubicBezier>,
}

impl Keyframes {
    pub fn new() -> Self {
        Keyframes::default()
    }

    /// Adds the values at `offset` along the timeline, from 0 at the start
    /// value to 1 at the target. Each keyframe must set exactly the
    /// properties that the target sets.
    ///
    /// # Panics
    ///
    /// If `offset` is not greater than the last keyframe's, or is not
    /// between 0 and 1, exclusive.
    pub fn at(mut self, offset: f32, props: Props) -> Self {
        let last = self.keyframes.last().map_or(0.0, |(last, _)| *last);
        assert!(
            offset > last && offset < 1.0,
            "keyframe offsets increase strictly between 0 and 1"
        );
        self.keyframes.push((offset, props));
        self
    }

    /// Eases every segment between neighboring keyframes with `easing`;
    /// segments are linear otherwise. The transition's easing still maps
    /// time to progress through the whole timeline.
    pub fn ease_each(mut self, easing: CubicBezier) -> Self {
        self.easing = Some(easing);
        self
    }
}

/// Panics if `props` sets a property that cannot be animated.
fn assert_animatable(props: &Props) {
    assert!(props.text.is_none(), "text cannot be animated");
    assert!(
        props.backface_visible.is_none(),
        "backface visibility cannot be animated"
    );
    assert!(props.blend_mode.is_none(), "blend mode cannot be animated");
    assert!(
        props.background_image.is_none(),
        "background image cannot be animated"
    );
    assert!(
        props.pointer_transparent.is_none(),
        "pointer transparency cannot be animated"
    );
    assert!(
        props.clips_children.is_none(),
        "clipping cannot be animated"
    );
    assert!(
        props.suppress_context_menu.is_none(),
        "suppressing the context menu cannot be animated"
    );
    assert!(
        props.wheel_events.is_none(),
        "wheel events cannot be animated"
    );
    assert!(
        props.text_field.is_none(),
        "a text field cannot be animated"
    );
    assert!(props.link.is_none(), "a link cannot be animated");
}

/// Which properties a message sets.
fn present(props: &LayerProperties) -> [bool; 23] {
    [
        props.frame.is_some(),
        props.opacity.is_some(),
        props.background_color.is_some(),
        props.text.is_some(),
        props.text_color.is_some(),
        props.transform.is_some(),
        props.child_perspective.is_some(),
        props.backface_visible.is_some(),
        props.shadow.is_some(),
        props.child_light.is_some(),
        props.corner_radius.is_some(),
        props.background_gradient.is_some(),
        props.blend_mode.is_some(),
        props.subtree_effect.is_some(),
        props.background_image.is_some(),
        props.pointer_transparent.is_some(),
        props.clips_children.is_some(),
        props.suppress_context_menu.is_some(),
        props.wheel_events.is_some(),
        props.text_field.is_some(),
        props.backdrop_blur.is_some(),
        props.text_gradient.is_some(),
        props.link.is_some(),
    ]
}

#[derive(Debug, Default)]
struct Node {
    parent: Option<LayerId>,
    children: Vec<LayerId>,
}

/// The app's stand-in for the display's scene graph.
///
/// Every change is recorded as an operation and sent to the display as part of
/// the next transaction. `SceneProxy` also records the structure of the tree,
/// its parents and children but not property values, so that the app can
/// tell which widget a hit layer belongs to.
///
/// Referring to a layer that does not exist is a bug in the app and panics,
/// because the display would reject the whole transaction anyway.
#[derive(Debug)]
pub struct SceneProxy {
    next_id: u32,
    nodes: HashMap<LayerId, Node>,
    operations: Vec<Operation>,
    viewport: (f32, f32),
    /// The height of the soft keyboard up below the display's drawing
    /// area, if one is up.
    soft_keyboard: Option<f32>,
    /// Set while an embedded app is running in a layer of its host.
    embedding: Option<Embedding>,
    /// The layer the display was last told has the keyboard focus.
    keyboard_focus: Option<LayerId>,
    /// What the display said it is and has, if it said.
    capabilities: Option<Capabilities>,
}

/// What an embedded app sees in place of the whole display.
#[derive(Debug)]
pub(crate) struct Embedding {
    /// The host's layer that the app's root goes into.
    pub(crate) slot: LayerId,
    /// The size of the slot, which the app sees as its viewport.
    pub(crate) viewport: (f32, f32),
    /// Every layer the app created while embedded.
    pub(crate) created: Vec<LayerId>,
    /// What the app last asked the keyboard focus for while embedded, if
    /// it asked: a layer, or none.
    pub(crate) keyboard_focus: Option<Option<LayerId>>,
}

impl Default for SceneProxy {
    fn default() -> Self {
        SceneProxy::new()
    }
}

impl SceneProxy {
    /// The viewport assumed until the display reports its own.
    pub const DEFAULT_VIEWPORT: (f32, f32) = (800.0, 600.0);

    pub fn new() -> Self {
        SceneProxy {
            next_id: 1,
            nodes: HashMap::new(),
            operations: Vec::new(),
            viewport: Self::DEFAULT_VIEWPORT,
            soft_keyboard: None,
            embedding: None,
            keyboard_focus: None,
            capabilities: None,
        }
    }

    /// What the display is and has: its features, its density, and the
    /// metrics of its fonts. `None` until it says, and from a display
    /// older than the message. An embedded app sees its host's display.
    pub fn capabilities(&self) -> Option<&Capabilities> {
        self.capabilities.as_ref()
    }

    /// Sets what the display is and has. A [`Session`](crate::Session)
    /// sets it from what the display reports; a test sets it to try a
    /// display, and then tells the app with its `capabilities_changed`.
    pub fn set_capabilities(&mut self, capabilities: Capabilities) {
        self.capabilities = Some(capabilities);
    }

    /// Size of the display's drawing area in logical pixels; for an embedded
    /// app, the size of the layer it runs in.
    pub fn viewport(&self) -> (f32, f32) {
        match &self.embedding {
            Some(embedding) => embedding.viewport,
            None => self.viewport,
        }
    }

    /// Runs `f` as an embedded app would see the UI, then restores the
    /// previous view. Returns what `f` returned, and the embedding, with
    /// the layers it created and the keyboard focus it asked for.
    pub(crate) fn embedded<R>(
        &mut self,
        slot: LayerId,
        viewport: (f32, f32),
        f: impl FnOnce(&mut SceneProxy) -> R,
    ) -> (R, Embedding) {
        self.node(slot);
        let outer = self.embedding.replace(Embedding {
            slot,
            viewport,
            created: Vec::new(),
            keyboard_focus: None,
        });
        let result = f(self);
        let inner = std::mem::replace(&mut self.embedding, outer).expect("set above");
        if let Some(outer) = &mut self.embedding {
            // Layers of a nested app belong to the app around it too.
            outer.created.extend(&inner.created);
        }
        (result, inner)
    }

    /// Sets the size of the viewport. A [`Session`](crate::Session) sets it
    /// from what the display reports; a test sets it to try another size,
    /// and then tells the app with its `viewport_changed`.
    pub fn set_viewport(&mut self, width: f32, height: f32) {
        self.viewport = (width, height);
    }

    /// Whether a soft keyboard, an on-screen keyboard that the display
    /// shows for keys, is up just below the display's drawing area, as
    /// the display last said with the viewport: the height in logical
    /// pixels that it covers, 0 if the display does not know it, or
    /// `None` while none is up. An app may then show the keys that a
    /// soft keyboard lacks above it. An embedded app sees the display's,
    /// which is right for one whose slot ends where the drawing area
    /// does.
    pub fn soft_keyboard(&self) -> Option<f32> {
        self.soft_keyboard
    }

    /// Sets whether a soft keyboard is up, and its height. A
    /// [`Session`](crate::Session) sets it from what the display reports;
    /// a test sets it to try one, and then tells the app with its
    /// `viewport_changed`.
    pub fn set_soft_keyboard(&mut self, keyboard: Option<f32>) {
        self.soft_keyboard = keyboard;
    }

    /// Creates a layer with the given properties and no parent.
    pub fn create_layer(&mut self, props: Props) -> LayerId {
        self.create_layer_from(props.into_message())
    }

    /// Creates a layer from properties as the protocol carries them.
    pub(crate) fn create_layer_from(&mut self, properties: LayerProperties) -> LayerId {
        let id = LayerId(self.next_id);
        self.next_id = self.next_id.checked_add(1).expect("layer IDs exhausted");
        self.nodes.insert(id, Node::default());
        if let Some(embedding) = &mut self.embedding {
            embedding.created.push(id);
        }
        self.push(Kind::SetLayer(SetLayer {
            id: id.0,
            properties: Some(properties),
            children: None,
        }));
        id
    }

    /// Sets properties as the protocol carries them.
    pub(crate) fn set_from(&mut self, id: LayerId, properties: LayerProperties) {
        self.node(id);
        self.push(Kind::SetLayer(SetLayer {
            id: id.0,
            properties: Some(properties),
            children: None,
        }));
    }

    /// Why [`SceneProxy::set_children`] would panic, if it would, given
    /// layers that exist.
    pub(crate) fn children_error(
        &self,
        parent: LayerId,
        children: &[LayerId],
    ) -> Option<&'static str> {
        let twice = |(index, child)| children[..index].contains(child);
        if children.iter().enumerate().any(twice) {
            Some("a layer is listed twice")
        } else if children.iter().any(|&child| self.is_within(parent, child)) {
            Some("a layer would be its own ancestor")
        } else {
            None
        }
    }

    /// Records an operation whose layers the caller has checked.
    pub(crate) fn push_operation(&mut self, kind: Kind) {
        self.push(kind);
    }

    /// Shows nothing: no layer is the root. For an embedded app, the layer
    /// it runs in is left without children.
    pub(crate) fn clear_root(&mut self) {
        match &self.embedding {
            Some(embedding) => {
                let slot = embedding.slot;
                self.set_children(slot, &[]);
            }
            None => self.push(Kind::SetRoot(SetRoot { id: 0 })),
        }
    }

    /// Sets properties immediately, cancelling their animations.
    pub fn set(&mut self, id: LayerId, props: Props) {
        self.node(id);
        self.push(Kind::SetLayer(SetLayer {
            id: id.0,
            properties: Some(props.into_message()),
            children: None,
        }));
    }

    /// Animates properties to the values in `to`.
    ///
    /// # Panics
    ///
    /// If `to` sets no properties, or sets text, backface visibility, blend
    /// mode, a background image, or pointer transparency, which cannot be
    /// animated.
    pub fn animate(&mut self, id: LayerId, to: Props, transition: Transition) {
        self.animate_from(id, Props::new(), to, transition);
    }

    /// Animates properties from the values in `from` to those in `to`. A
    /// property animated without a value in `from` starts from what the
    /// display is showing.
    ///
    /// # Panics
    ///
    /// If `to` sets no properties, or `from` or `to` sets text, backface
    /// visibility, blend mode, a background image, or pointer transparency,
    /// which cannot be animated.
    pub fn animate_from(&mut self, id: LayerId, from: Props, to: Props, transition: Transition) {
        self.animate_through(id, from, Keyframes::new(), to, transition);
    }

    /// Animates properties from the values in `from`, through `keyframes`,
    /// to those in `to`. A property animated without a value in `from`
    /// starts from what the display is showing.
    ///
    /// # Panics
    ///
    /// If `to` sets no properties, `from`, `to`, or a keyframe sets text,
    /// backface visibility, blend mode, a background image, or pointer
    /// transparency, which cannot be animated, or a keyframe does not set exactly the properties that
    /// `to` sets.
    pub fn animate_through(
        &mut self,
        id: LayerId,
        from: Props,
        keyframes: Keyframes,
        to: Props,
        transition: Transition,
    ) {
        self.node(id);
        assert_animatable(&from);
        assert_animatable(&to);
        for (_, props) in &keyframes.keyframes {
            assert_animatable(props);
        }
        let from = from.into_message();
        let from = (from != v1::LayerProperties::default()).then_some(from);
        let to = to.into_message();
        assert!(
            to != v1::LayerProperties::default(),
            "an animation needs a target"
        );
        let keyframe_easings = match keyframes.easing {
            Some(easing) if !keyframes.keyframes.is_empty() => {
                vec![easing; keyframes.keyframes.len() + 1]
            }
            _ => Vec::new(),
        };
        let keyframes: Vec<v1::Keyframe> = keyframes
            .keyframes
            .into_iter()
            .map(|(offset, props)| {
                let values = props.into_message();
                assert!(
                    present(&values) == present(&to),
                    "a keyframe sets exactly the properties of the target"
                );
                v1::Keyframe {
                    offset,
                    values: Some(values),
                }
            })
            .collect();
        self.push(Kind::Animate(v1::Animate {
            layer_id: id.0,
            to: Some(to),
            from,
            duration_ms: transition.duration_ms,
            delay_ms: transition.delay_ms,
            easing: transition.easing,
            repeat_count: transition.plays.map_or(0, |plays| plays - 1),
            repeat_forever: transition.plays.is_none(),
            autoreverse: transition.autoreverse,
            keyframes,
            keyframe_easings,
            in_step: transition.in_step,
        }));
    }

    /// Gives a layer the looks the display shows by itself, without a round
    /// trip: `hover` while a pointer that is not down is over the layer or
    /// one of its descendants, and `pressed` while a pointer that went down
    /// on them is down and still over them. `None` removes a look. The app
    /// still hears every pointer event, and the layer's own values do not
    /// change.
    pub fn set_looks(&mut self, id: LayerId, hover: Option<Look>, pressed: Option<Look>) {
        self.node(id);
        self.push(Kind::SetLooks(v1::SetLooks {
            layer_id: id.0,
            hover: hover.map(Look::into_message),
            pressed: pressed.map(Look::into_message),
        }));
    }

    /// Puts a gesture value on layer `handle`: a pointer that goes down on
    /// it or a descendant drags the value along an axis, on the display and
    /// without a round trip, and the bound layers follow. The app hears it
    /// through [`SceneGraphApp::gesture`](crate::SceneGraphApp::gesture).
    /// Replaces the handle's earlier gesture value; the value given is shown
    /// unless a pointer is dragging it.
    pub fn set_gesture_value(&mut self, handle: LayerId, gesture: GestureValue) {
        self.node(handle);
        for (layer, _, _) in &gesture.bindings {
            self.node(*layer);
        }
        let axis = if gesture.vertical {
            v1::set_gesture_value::Axis::Y
        } else {
            v1::set_gesture_value::Axis::X
        };
        self.push(Kind::SetGestureValue(v1::SetGestureValue {
            layer_id: handle.0,
            axis: axis.into(),
            start: gesture.start,
            end: gesture.end,
            value: gesture.value,
            bindings: gesture
                .bindings
                .into_iter()
                .map(|(layer, at_start, at_end)| v1::GestureBinding {
                    layer_id: layer.0,
                    at_start: Some(at_start.into_message()),
                    at_end: Some(at_end.into_message()),
                })
                .collect(),
            relative: gesture.relative,
            snap_points: gesture.snap_points,
            tap: if gesture.tap_to_next {
                v1::set_gesture_value::Tap::NextSnapPoint
            } else {
                v1::set_gesture_value::Tap::Nearest
            }
            .into(),
            transition_ms: gesture.transition.map_or(0, |t| t.duration_ms),
            transition_easing: gesture.transition.and_then(|t| t.easing),
            deceleration_rate: gesture.deceleration_rate,
            wheel: gesture.wheel,
            rubber_band: gesture.rubber_band,
            paired: gesture.paired,
        }));
    }

    /// Replaces the children of `parent`, back to front. A child that has
    /// another parent moves here.
    ///
    /// # Panics
    ///
    /// If a child is listed twice or is `parent` or one of its ancestors.
    pub fn set_children(&mut self, parent: LayerId, children: &[LayerId]) {
        self.node(parent);
        for (index, child) in children.iter().enumerate() {
            self.node(*child);
            assert!(
                !children[..index].contains(child),
                "set_children lists layer {} twice",
                child.0
            );
        }
        assert!(
            !children.iter().any(|&child| self.is_within(parent, child)),
            "set_children would create a cycle"
        );

        let previous = std::mem::replace(&mut self.node_mut(parent).children, children.to_vec());
        for id in previous {
            if !children.contains(&id) {
                self.node_mut(id).parent = None;
            }
        }
        for &child in children {
            let old_parent = self.node(child).parent;
            if old_parent == Some(parent) {
                continue;
            }
            if let Some(old_parent) = old_parent {
                self.node_mut(old_parent).children.retain(|&id| id != child);
            }
            self.node_mut(child).parent = Some(parent);
        }
        self.push(Kind::SetLayer(SetLayer {
            id: parent.0,
            properties: None,
            children: Some(LayerList {
                ids: children.iter().map(|id| id.0).collect(),
            }),
        }));
    }

    /// Removes a layer and all of its descendants.
    pub fn remove(&mut self, id: LayerId) {
        if let Some(parent) = self.node(id).parent {
            self.node_mut(parent).children.retain(|&child| child != id);
        }
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            if let Some(node) = self.nodes.remove(&id) {
                pending.extend(node.children);
            }
        }
        // The display takes the focus from a layer that is removed.
        self.keyboard_focus = self.keyboard_focus.filter(|&layer| self.exists(layer));
        self.push(Kind::RemoveLayer(RemoveLayer { id: id.0 }));
    }

    /// Gives `layer` the keyboard focus, or takes it from every layer with
    /// `None`. While a layer has it, the display reports keys, to
    /// [`SceneGraphApp::key`](crate::SceneGraphApp::key), naming the
    /// layer; while none has it, the display sends no key and leaves
    /// them all to its platform. Removing the layer removes the focus.
    ///
    /// An embedded app only asks: its host hears what it asked for, from
    /// [`Embedded::keyboard_focus`](crate::Embedded::keyboard_focus), and
    /// decides whether the display is told.
    /// Changes a rich text field at its selection, as the platform's own
    /// command would, in its undo history: an `EditTextField`.
    pub fn edit_text_field(&mut self, layer: LayerId, command: crate::EditCommand) {
        self.node(layer);
        self.push(Kind::EditTextField(v1::EditTextField {
            layer_id: layer.get(),
            command: command.into(),
        }));
    }

    /// Notes that the display moved the keyboard focus to a text field,
    /// or from it, which is the one move it makes itself, so that the
    /// next [`SceneProxy::set_keyboard_focus`] is not taken for no
    /// change.
    pub(crate) fn text_field_focused(&mut self, layer: LayerId, focused: bool) {
        if focused {
            self.keyboard_focus = Some(layer);
        } else if self.keyboard_focus == Some(layer) {
            self.keyboard_focus = None;
        }
    }

    pub fn set_keyboard_focus(&mut self, layer: Option<LayerId>) {
        self.focus(layer, false);
    }

    /// Like [`SceneProxy::set_keyboard_focus`], but tells the display even
    /// if it was told already: a text field may have lost the focus on the
    /// display, to a press elsewhere, before the app heard of it, and an
    /// app's own request for the focus must reach the display all the
    /// same. A host passes on so an embedded app's request, which
    /// [`Embedded::take_focus_request`](crate::Embedded::take_focus_request)
    /// tells of.
    pub fn set_keyboard_focus_again(&mut self, layer: Option<LayerId>) {
        self.focus(layer, true);
    }

    fn focus(&mut self, layer: Option<LayerId>, again: bool) {
        if let Some(layer) = layer {
            self.node(layer);
        }
        if let Some(embedding) = &mut self.embedding {
            embedding.keyboard_focus = Some(layer);
        } else if again || self.keyboard_focus != layer {
            self.keyboard_focus = layer;
            let layer_id = layer.map_or(0, LayerId::get);
            self.push(Kind::SetKeyboardFocus(SetKeyboardFocus { layer_id }));
        }
    }

    /// The layer the display was last told has the keyboard focus, by
    /// the app that is not embedded in another.
    pub fn keyboard_focus(&self) -> Option<LayerId> {
        self.keyboard_focus
    }

    /// Makes `id` the root of the displayed tree. For an embedded app, it
    /// becomes the only child of the layer the app runs in.
    pub fn set_root(&mut self, id: LayerId) {
        self.node(id);
        match &self.embedding {
            Some(embedding) => {
                let slot = embedding.slot;
                self.set_children(slot, &[id]);
            }
            None => self.push(Kind::SetRoot(SetRoot { id: id.0 })),
        }
    }

    /// Whether `layer` is `ancestor` or one of its descendants. Returns false
    /// for a layer that does not exist, so it is safe to call with IDs the
    /// display reported.
    pub fn is_within(&self, layer: LayerId, ancestor: LayerId) -> bool {
        let mut current = Some(layer);
        while let Some(id) = current {
            if id == ancestor {
                return true;
            }
            current = self.nodes.get(&id).and_then(|node| node.parent);
        }
        false
    }

    pub fn exists(&self, id: LayerId) -> bool {
        self.nodes.contains_key(&id)
    }

    pub fn layer_count(&self) -> usize {
        self.nodes.len()
    }

    /// Takes the changes made since the last call as one transaction, or
    /// `None` if there are none.
    pub fn take_transaction(&mut self) -> Option<v1::Transaction> {
        if self.operations.is_empty() {
            return None;
        }
        Some(v1::Transaction {
            operations: std::mem::take(&mut self.operations),
        })
    }

    fn push(&mut self, kind: Kind) {
        self.operations.push(Operation { kind: Some(kind) });
    }

    fn node(&self, id: LayerId) -> &Node {
        self.nodes
            .get(&id)
            .unwrap_or_else(|| panic!("layer {} does not exist", id.0))
    }

    fn node_mut(&mut self, id: LayerId) -> &mut Node {
        self.nodes
            .get_mut(&id)
            .unwrap_or_else(|| panic!("layer {} does not exist", id.0))
    }
}

#[cfg(test)]
mod tests;
