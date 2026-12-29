//! Open retained `Widget` protocol and layout/paint/event contexts.
//!
//! Unlike Plico v1's closed `enum Kind`, every built-in and custom widget
//! implements [`Widget`] directly and participates in the same layout,
//! painting, hit-testing, focus, and accessibility pipeline.

/// Imports for implementing a native widget. For composing views, use [`crate::prelude`].
pub mod prelude {
    pub use crate::{
        AccessCx, Align, BoxConstraints, BoxStyle, BuilderExt, Color, Component, CursorStyle,
        DirtyFlags, Edges, EventCx, EventResult, FULL, InnerResponse, Justify, Key, LayoutCx,
        Length, NodeId, PaintCx, Position, Response, Size, Theme, Ui, Widget, WidgetSpec,
        impl_box_style_methods, percent, style::resolve_color,
    };
    pub use kurbo::{Affine, Rect};
    pub use plico_renderer::style::CornerRadii;
    pub use plico_renderer::{
        KeyPhase, Modifiers, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole,
        SemanticToggleState, UiEvent,
    };
    pub use std::{borrow::Cow, hash::Hash, time::Duration};
}

use std::{any::Any, ops::Range};

use bitflags::bitflags;
use kurbo::{Affine, Rect, Stroke};
use plico_renderer::{
    ClipboardRequest, Scene, SemanticNode, TextContext, UiEvent, WidgetImeState,
    corner_shape::corner_shape, style::CornerRadii,
};

use crate::{
    key::NodeId,
    style::{BoxStyle, FrameTime, Theme, resolve_color},
};

bitflags! {
    /// Per-node dirty bits propagated up the retained tree.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct DirtyFlags: u8 {
        const LAYOUT = 1 << 0;
        const PAINT  = 1 << 1;
        const ACCESS = 1 << 2;
        /// Placement changed independently of layout and local paint.
        const PLACEMENT = 1 << 3;
        const ALL    = Self::LAYOUT.bits() | Self::PAINT.bits() | Self::ACCESS.bits();
    }
}

impl DirtyFlags {
    pub(crate) const LAYOUT_PAINT: Self = Self::LAYOUT.union(Self::PAINT);
    pub(crate) const PAINT_ACCESS: Self = Self::PAINT.union(Self::ACCESS);

    /// Invalidate dependent caches only when the actual text changes. Reuse
    /// retained capacity for borrowed strings and move owned strings as-is.
    pub(crate) fn update_text(
        &mut self,
        current: &mut String,
        next: std::borrow::Cow<'_, str>,
        flags: Self,
    ) -> bool {
        use std::borrow::Cow;
        if current.as_str() == next.as_ref() {
            return false;
        }
        match next {
            Cow::Borrowed(text) => text.clone_into(current),
            Cow::Owned(text) => *current = text,
        }
        *self |= flags;
        true
    }

    pub(crate) fn only_if(self, changed: bool) -> Self {
        if changed { self } else { Self::empty() }
    }

    /// Retain the old value on equality, including any allocation it owns.
    #[inline]
    pub(crate) fn update<T: PartialEq>(&mut self, current: &mut T, next: T, flags: Self) -> bool {
        let changed = replace_if_changed(current, next);
        *self |= flags.only_if(changed);
        changed
    }
}

#[inline]
pub(crate) fn replace_if_changed<T: PartialEq>(current: &mut T, next: T) -> bool {
    if *current == next {
        return false;
    }
    *current = next;
    true
}

/// Logical 2D size in DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl From<(f32, f32)> for Size {
    fn from((width, height): (f32, f32)) -> Self {
        Self::new(width, height)
    }
}

impl Size {
    /// Local bounds at the origin, ready for painting or hit testing.
    #[inline]
    pub fn to_rect(self) -> Rect {
        Rect::new(0., 0., f64::from(self.width), f64::from(self.height))
    }

    pub const ZERO: Self = Self {
        width: 0.,
        height: 0.,
    };

    #[inline]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// Logical 2D point in DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const ZERO: Self = Self { x: 0., y: 0. };

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Min/max logical box constraints passed to [`Widget::layout`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxConstraints {
    pub min: Size,
    pub max: Size,
}

impl BoxConstraints {
    pub fn tight(size: Size) -> Self {
        Self {
            min: size,
            max: size,
        }
    }

    pub fn loose(max: Size) -> Self {
        Self {
            min: Size::ZERO,
            max,
        }
    }

    #[inline]
    pub fn constrain(&self, size: Size) -> Size {
        Size::new(
            size.width.clamp(self.min.width, self.max.width),
            size.height.clamp(self.min.height, self.max.height),
        )
    }
}

/// Outcome of handling an input event in [`Widget::on_event`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EventResult {
    /// Whether the event was consumed (stops bubbling).
    pub handled: bool,
    /// Whether the application view should re-run to consume queued widget actions.
    pub request_rebuild: bool,
    /// Whether this widget's visual appearance changed (paint-only dirty).
    pub request_paint: bool,
    /// Whether this widget's geometry changed.
    pub request_layout: bool,
    /// Whether a handled key event should suppress any associated text input.
    pub consume_key_text: bool,
    /// Clipboard operation to perform after dispatching the event.
    pub clipboard: Option<ClipboardRequest>,
}

impl EventResult {
    pub const IGNORED: Self = Self {
        handled: false,
        request_rebuild: false,
        request_paint: false,
        request_layout: false,
        consume_key_text: false,
        clipboard: None,
    };

    pub const HANDLED: Self = Self {
        handled: true,
        ..Self::IGNORED
    };

    /// Repaint while allowing ancestors to handle the same event.
    pub(crate) const BUBBLE_PAINT: Self = Self {
        request_paint: true,
        ..Self::IGNORED
    };

    pub(crate) const REPAINT: Self = Self {
        handled: true,
        ..Self::BUBBLE_PAINT
    };

    pub const REBUILD: Self = Self {
        request_rebuild: true,
        ..Self::REPAINT
    };

    pub(crate) fn handled(rebuild: bool) -> Self {
        if rebuild {
            Self::REBUILD
        } else {
            Self::HANDLED
        }
    }

    pub(crate) fn only_if(self, handled: bool) -> Self {
        if handled { self } else { Self::IGNORED }
    }

    pub(crate) fn with_rebuild(mut self, rebuild: bool) -> Self {
        self.request_rebuild |= rebuild;
        self
    }

    pub(crate) fn consumed(mut self) -> Self {
        self.handled = true;
        self
    }

    pub(crate) fn consuming_key_text(mut self) -> Self {
        self.consume_key_text = true;
        self
    }

    pub(crate) fn dirty_flags(&self) -> DirtyFlags {
        DirtyFlags::PAINT.only_if(self.request_paint)
            | DirtyFlags::LAYOUT.only_if(self.request_layout)
    }

    pub(crate) fn merge(&mut self, next: Self) {
        self.handled |= next.handled;
        self.request_rebuild |= next.request_rebuild;
        self.request_paint |= next.request_paint;
        self.request_layout |= next.request_layout;
        self.consume_key_text |= next.consume_key_text;
        if next.clipboard.is_some() {
            self.clipboard = next.clipboard;
        }
    }
}

/// Immutable interaction snapshot returned by interactive widgets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub(crate) clicked: bool,
    pub(crate) secondary_clicked: bool,
    pub(crate) keyboard_activation: Option<plico::MenuKeyboardFocus>,
    pub(crate) choice_navigation: Option<crate::widgets::button::ChoiceNavigation>,
    pub(crate) changed: bool,
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) focused: bool,
    pub(crate) enabled: bool,
}

impl Response {
    pub(crate) fn sync_interaction(&mut self, ui: &crate::Ui<'_>, id: NodeId) {
        self.hovered = ui.is_hovered(id);
        self.focused = ui.is_focused(id);
    }

    pub(crate) fn idle(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    #[inline]
    pub const fn clicked(self) -> bool {
        self.clicked
    }

    /// Apply an immediate state change on activation and schedule a rebuild.
    /// The closure is never stored. Use clicked() for actions that need no rebuild.
    pub fn on_click(self, ui: &mut crate::Ui<'_>, update: impl FnOnce()) -> bool {
        if self.clicked {
            update();
            ui.request_rebuild();
        }
        self.clicked
    }

    /// Flip a controlled checkbox, switch or other boolean on activation.
    pub fn toggle_on_click(self, ui: &mut crate::Ui<'_>, value: &mut bool) -> bool {
        self.on_click(ui, || *value = !*value)
    }

    plico::field_getters! {
        const (self);
        /// Whether the secondary pointer button activated this widget.
        secondary_clicked: bool,
        changed: bool,
        hovered: bool,
        pressed: bool,
        focused: bool,
        enabled: bool,
    }
}

/// Container interaction and the result of mounting its content.
/// Interaction methods such as `.clicked()` refer to the container.
/// Use `.inner` for the child's own result.
#[derive(Clone, Copy, Debug)]
pub struct InnerResponse<R> {
    pub inner: R,
    pub response: Response,
}

impl AsRef<Response> for Response {
    fn as_ref(&self) -> &Response {
        self
    }
}

impl<R> AsRef<Response> for InnerResponse<R> {
    fn as_ref(&self) -> &Response {
        &self.response
    }
}

impl<R> std::ops::Deref for InnerResponse<R> {
    type Target = Response;

    fn deref(&self) -> &Self::Target {
        self.as_ref()
    }
}

/// Layout context passed to [`Widget::layout`], enabling single-pass child measurement.
pub struct LayoutCx<'a> {
    pub(crate) tree: &'a mut crate::tree::TreeInner,
    pub(crate) text: &'a mut TextContext,
    pub(crate) theme: &'a Theme,
    pub(crate) node_id: NodeId,
}

impl<'a> LayoutCx<'a> {
    /// Active theme snapshot.
    #[inline]
    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// Borrow the Parley / native text context for measurement.
    #[inline]
    pub fn text(&mut self) -> &mut TextContext {
        self.text
    }

    /// Physical pixels per logical pixel on this frame's target.
    pub fn device_scale(&self) -> f64 {
        self.tree
            .pod(self.node_id)
            .layout_uses_device_scale
            .set(true);
        self.tree.device_scale
    }

    /// Direct child IDs of the current widget.
    #[inline]
    pub fn children(&self) -> Vec<NodeId> {
        self.tree.children_of(self.node_id)
    }

    #[inline]
    pub(crate) fn has_children(&self) -> bool {
        !self.tree.pod(self.node_id).children.is_empty()
    }

    /// Lay out the current widget's children in the shared layout graph.
    pub(crate) fn layout_children(
        &mut self,
        style: taffy::Style,
        constraints: BoxConstraints,
    ) -> Size {
        self.layout_children_with_baselines(style, constraints).0
    }

    pub(crate) fn layout_children_with_baselines(
        &mut self,
        style: taffy::Style,
        constraints: BoxConstraints,
    ) -> (Size, [Option<f32>; 2]) {
        crate::shared_layout::run(style, self, constraints, &self.children())
    }

    /// Measure and lay out a child widget in a single pass.
    pub fn layout_child(&mut self, child: NodeId, constraints: BoxConstraints) -> Size {
        self.tree
            .layout_node(child, constraints, self.text, self.theme)
    }

    /// Read a Taffy measurement without discarding geometry from the final
    /// placement pass when an ancestor repeats the same intrinsic query.
    pub(crate) fn measure_child(&mut self, child: NodeId, constraints: BoxConstraints) -> Size {
        self.measure_child_layout(child, constraints).size
    }

    pub(crate) fn measure_child_layout(
        &mut self,
        child: NodeId,
        constraints: BoxConstraints,
    ) -> crate::layout_measurements::LayoutMeasurement {
        self.tree
            .measure_node(child, constraints, self.text, self.theme)
    }

    /// Place a laid-out child at `origin` relative to this widget's top-left corner.
    pub fn place_child(&mut self, child: NodeId, origin: Point) {
        self.tree.set_child_origin(child, origin);
    }

    /// Read a child's `BoxStyle` if it participates in Flex/Grid layout.
    pub fn child_taffy_style(&self, child: NodeId) -> taffy::Style {
        self.tree.taffy_style_of(child)
    }
}

/// Paint context passed to [`Widget::paint`].
pub struct PaintCx<'a> {
    pub(crate) tree: &'a mut crate::tree::TreeInner,
    pub(crate) text: &'a mut TextContext,
    pub(crate) theme: &'a Theme,
    pub(crate) node_id: NodeId,
    pub(crate) rect: Rect,
    pub(crate) hovered: bool,
    pub(crate) pressed: bool,
    pub(crate) focused: bool,
    pub(crate) focus_visible: bool,
}

/// Retarget a binary visual state without declaring or laying out the widget.
#[derive(Default)]
pub(crate) struct InteractionProgress(std::cell::Cell<Option<plico::Animated>>);

impl InteractionProgress {
    pub(crate) fn sample(&self, cx: &mut PaintCx<'_>, on: bool, ms: u16) -> f32 {
        if !on && self.0.get().is_none() {
            return 0.;
        }
        let mut value = self.0.get().unwrap_or_else(|| plico::Animated::new(0.));
        let now = cx.now();
        if ms == 0 || !cx.tree.window_focused || cx.display_preferences().reduce_motion {
            value.snap(f64::from(on));
        } else {
            value.retarget(
                now,
                f64::from(on),
                std::time::Duration::from_millis(ms.into()),
                plico::Easing::EaseOut,
            );
        }
        let moving = value.active(now);
        if moving {
            cx.repaint_next_frame();
        }
        self.0.set((moving || on).then_some(value));
        value.value(now) as f32
    }
}

impl<'a> PaintCx<'a> {
    /// Resolve a color token for painting with the current theme, preserving alpha.
    pub fn color(&self, token: crate::Color) -> peniko::Color {
        resolve_color(self.theme, token)
    }

    /// Stroke an arbitrary control contour only when keyboard focus is visible.
    pub fn paint_focus_outline(&self, scene: &mut Scene, shape: &impl kurbo::Shape, width: f64) {
        if self.focus_visible() {
            scene.stroke_shape(&Stroke::new(width), self.color(crate::Color::Focus), shape);
        }
    }

    plico::field_getters! {
        (&self);
        theme: &Theme,
        rect: Rect,
    }

    #[inline]
    pub fn size(&self) -> Size {
        Size::new(self.rect.width() as f32, self.rect.height() as f32)
    }

    plico::field_getters! {
        (&self);
        hovered: bool,
        pressed: bool,
        focused: bool,
        /// Whether keyboard focus should draw an indicator in the active window.
        focus_visible: bool,
    }

    #[inline]
    pub fn text(&mut self) -> &mut TextContext {
        self.text
    }

    plico::field_getters! {
        (&self);
        /// Physical pixels per logical pixel on this frame's target.
        device_scale: f64 => self.tree.device_scale,
        /// Monotonic time of the current frame.
        now: std::time::Duration => self.tree.event_time,
    }

    /// Estimated display time for sampling an existing visual transition.
    /// Keep event handling, retargeting and deadlines on [Self::now].
    pub fn presentation_time(&self) -> std::time::Duration {
        self.now().saturating_add(self.tree.presentation_lead)
    }

    /// Accessibility settings supplied by the window or browser.
    pub fn display_preferences(&self) -> plico::DisplayPreferences {
        self.tree.display_preferences
    }

    /// Repaint this widget at the given frame-clock time without running a declaration.
    /// Deadlines are suspended while the widget is outside the visible region.
    /// Request the next deadline from each paint for repeated animation.
    pub fn repaint_at(&mut self, at: std::time::Duration) {
        self.schedule_paint(at, false);
    }

    /// Sample a visual channel and schedule only this node until it settles.
    /// The second result indicates whether the animation is still running.
    /// Use declaration-time animation instead when the value changes layout.
    pub fn sample_animation(
        &mut self,
        channel: &mut plico::ValueChannel,
        target: f32,
        timing: plico::Animation,
    ) -> (f32, bool) {
        let sample = channel.sample(
            self.now(),
            target,
            timing,
            self.display_preferences().reduce_motion,
        );
        if sample.1 {
            self.repaint_next_frame();
        }
        sample
    }

    /// Request a display frame without rebuilding the view. Use for running
    /// transitions that can settle, rather than timers such as a blinking caret.
    pub fn repaint_next_frame(&mut self) {
        self.schedule_paint(
            self.now()
                .saturating_add(std::time::Duration::from_nanos(1)),
            true,
        );
    }

    fn schedule_paint(&mut self, at: std::time::Duration, next_frame: bool) {
        self.tree
            .paint_deadlines
            .entry(self.node_id)
            .and_modify(|schedule| {
                schedule.at = schedule.at.min(at);
                schedule.next_frame |= next_frame;
            })
            .or_insert(crate::tree::PaintSchedule { at, next_frame });
    }

    pub(crate) fn embedded_view_opening(&self) -> Option<Rect> {
        self.tree
            .embedded_views
            .openings
            .get(&self.node_id)
            .copied()
    }

    /// Submit an active shared picture above ordinary window content.
    pub(crate) fn paint_image_flight(&mut self, image: Scene) {
        self.tree.image_flights.push((self.node_id, image));
    }

    /// Reuse a stationary layer during the widget's own timed repaint.
    /// Changes to content or placement clear the pod snapshot, so a timer
    /// firing alongside such a change cannot reuse stale child commands.
    pub(crate) fn paint_timed_content(
        &mut self,
        scene: &mut Scene,
        layer: &std::cell::Cell<Option<Scene>>,
        keep: bool,
        paint: impl FnOnce(&mut Self, &mut Scene),
    ) {
        let previous = layer
            .take()
            .filter(|_| self.tree.pod(self.node_id).cached_scene.is_some());
        if !keep && previous.is_none() {
            return paint(self, scene);
        }
        let content = previous.unwrap_or_else(|| {
            let mut body = Scene::new();
            paint(self, &mut body);
            body
        });
        if keep {
            layer.set(Some(content.clone()));
        }
        scene.append_cached_scene(content, Affine::IDENTITY);
    }

    /// Paint all children of the current widget in order.
    pub fn paint_children(&mut self, scene: &mut Scene) {
        self.paint_child_range(scene, 0..self.tree.pod(self.node_id).children.len());
    }

    // Painting cannot change the mounted child order. Copy only the current
    // id so the mutable paint call doesn't require a snapshot of the list.
    pub(crate) fn paint_child_range(&mut self, scene: &mut Scene, range: Range<usize>) {
        // Each visible child usually appends one retained fragment. Bound the
        // hint for sparse containers whose children may emit no commands.
        if range.len() > 4 {
            scene.commands.reserve_exact(range.len().min(64));
        }
        for index in range {
            let child = self.tree.pod(self.node_id).children[index].1;
            self.paint_child(child, scene);
        }
    }

    pub(crate) fn paint_clipped_flow(&mut self, scene: &mut Scene) -> bool {
        let Some(range) = self.tree.clipped_flow(self.node_id) else {
            return false;
        };
        let count = self.tree.pod(self.node_id).children.len();
        for index in (0..range.start).chain(range.end..count) {
            let child = self.tree.pod(self.node_id).children[index].1;
            // A skipped pending paint must not block a future style change
            // (e.g. adding a shadow) from propagating to this parent.
            let pod = self.tree.pod_mut(child);
            if pod.dirty.contains(DirtyFlags::PAINT) {
                pod.cached_scene = None;
                pod.dirty.remove(DirtyFlags::PAINT);
            }
        }
        self.paint_child_range(scene, range);
        true
    }

    /// Paint a child using the current widget's coordinate space.
    pub(crate) fn paint_child(&mut self, child: NodeId, scene: &mut Scene) {
        self.tree
            .paint_node(child, self.rect.origin(), scene, self.text, self.theme);
    }

    pub(crate) fn paint_box_children(&mut self, scene: &mut Scene, style: &BoxStyle) {
        if style.clip {
            if self.rect.is_zero_area() {
                return;
            }
            scene.push_box_clip(Affine::IDENTITY, style.contour(self.rect));
        }
        if !style.clip || !self.paint_clipped_flow(scene) {
            self.paint_children(scene);
        }
        if style.clip {
            scene.pop_layer();
        }
    }

    pub(crate) fn box_background(&self, style: &BoxStyle) -> Option<crate::Color> {
        if style.disabled {
            style.background
        } else if self.pressed {
            style
                .pressed_background
                .or(style.hover_background)
                .or(style.background)
        } else if self.hovered {
            style.hover_background.or(style.background)
        } else {
            style.background
        }
    }

    /// Draw the two-DIP keyboard ring at the requested distance from the box.
    pub(crate) fn paint_focus_ring(
        &self,
        scene: &mut Scene,
        style: &BoxStyle,
        offset: f32,
        color: crate::Color,
        opacity: f32,
    ) {
        let gap = offset + 1.;
        let ring = corner_shape(
            self.rect().inflate(f64::from(gap), f64::from(gap)),
            CornerRadii::uniform((style.radius + gap).max(0.)),
            style.corner_smoothing,
        );
        let brush = self.color(color).multiply_alpha(opacity);
        scene.stroke_shape(&Stroke::new(2.), brush, &ring);
    }

    /// Shared helper: paint layered elevation shadows, continuous-corner fill / material,
    /// and optional inside border.
    pub fn paint_box(&self, scene: &mut Scene, style: &BoxStyle) {
        let contour = style.contour(self.rect);
        let surface_color = |color| {
            let brush = self.color(color);
            if style.opacity < 1. {
                brush.multiply_alpha(style.opacity)
            } else {
                brush
            }
        };

        // 1. Layered elevation shadows (ambient + contact)
        if let Some(elevation) = style.elevation {
            for shadow in [elevation.ambient, elevation.contact].into_iter().flatten() {
                let mut brush = self.color(shadow.color);
                brush = brush.multiply_alpha(shadow.opacity);
                let scale = self.device_scale();
                let rect = plico_renderer::scene::snap_box(self.rect, scale);
                let spread = f64::from(shadow.spread);
                let offset =
                    kurbo::Vec2::new(f64::from(shadow.offset_x), f64::from(shadow.offset_y));
                let srect =
                    plico_renderer::scene::snap_box(rect.inflate(spread, spread) + offset, scale);
                let profile = plico_renderer::ShadowProfile::new(
                    f64::from((style.radius + shadow.spread).max(0.)),
                    f64::from(shadow.blur.max(0.)) * 0.5,
                )
                .smoothing(style.corner_smoothing);
                scene.draw_outer_rounded_box_shadow(
                    Affine::IDENTITY,
                    rect,
                    style.radius,
                    srect,
                    brush,
                    profile,
                );
            }
        }

        // 2. Material surface (LiquidGlass or opaque fallback) or regular background fill
        if let Some(glass) = style.material {
            let shape = contour.shape();
            if glass.enabled && !self.tree.display_preferences.reduce_transparency {
                let tint = self.color(crate::Color::Panel).multiply_alpha(0.68);
                scene.fill_shape(tint, &shape);
                let rim = peniko::Color::from_rgba8(255, 255, 255, 90);
                let rim_shape = corner_shape(
                    self.rect.inset(-0.5),
                    CornerRadii::uniform((style.radius - 0.5).max(0.)),
                    style.corner_smoothing,
                );
                scene.stroke_shape(&Stroke::new(1.), rim, &rim_shape);
            } else {
                let fallback = self.color(glass.fallback);
                scene.fill_shape(fallback, &shape);
            }
        } else if let Some(color) = self.box_background(style) {
            scene.draw_box_fill(Affine::IDENTITY, contour, surface_color(color));
        }

        // 3. Optional inside border
        if style.border_width > 0.
            && let Some(border_color) = style.border_color
        {
            let brush = surface_color(border_color);
            let width =
                plico_renderer::scene::snap_border_width(style.border_width, self.device_scale());
            scene.draw_inside_border(Affine::IDENTITY, contour, width, brush);
        }
    }
}

#[derive(Default)]
pub(crate) struct WheelRoute {
    pub(crate) axes_resolved: bool,
    pub(crate) remaining: Option<kurbo::Vec2>,
}

/// Event dispatch context passed to [`Widget::on_event`].
pub struct EventCx<'a> {
    pub(crate) node_id: NodeId,
    pub(crate) rect: Rect,
    pub(crate) focused: bool,
    pub(crate) request_focus: &'a mut Option<NodeId>,
    pub(crate) multi_click_settings: plico_renderer::MultiClickSettings,
    pub(crate) now: std::time::Duration,
    pub(crate) wheel_route: Option<&'a mut WheelRoute>,
    pub(crate) smooth_wheel: bool,
}

impl<'a> EventCx<'a> {
    plico::field_getters! {
        (&self);
        node_id: NodeId,
        rect: Rect,
        focused: bool,
        /// Timestamp sampled from the host clock for the current input.
        now: std::time::Duration,
    }

    /// Request keyboard focus for this widget.
    #[inline]
    pub fn focus_self(&mut self) {
        self.focus_node(self.node_id);
    }

    pub(crate) fn focus_node(&mut self, node: NodeId) {
        *self.request_focus = Some(node);
    }
}

/// Accessibility context passed to [`Widget::accessibility`].
pub struct AccessCx<'a> {
    pub theme: &'a Theme,
    pub rect: Rect,
    pub focused: bool,
}

/// Optional host editing commands. Keeping these on the client lets the linker
/// discard field editing, hit testing and clipboard code in views without fields.
pub trait TextEditClient: Widget {
    /// Suppress PRIMARY export for secrets, codes and ongoing compositions.
    fn allows_primary_selection(&self) -> bool;
    fn handles_find_shortcut(&self) -> bool;
    fn navigate_find(&mut self, previous: bool) -> EventResult;
    /// Invalidate a pending menu or paste after a document or selection change.
    fn menu_revision(&self) -> Option<u64>;
    fn menu_items(&self) -> Vec<plico::ContextMenuItem>;
    fn menu_anchor(&self) -> [f32; 2];
    fn prepare_pointer_menu(&mut self, position: kurbo::Vec2);
    fn apply_menu_command(&mut self, command: &str) -> EventResult;
    fn paste_from_menu(&mut self, text: String) -> EventResult;
}

/// Open retained widget trait.
///
/// Built-in widgets (`Flex`, `Text`, `Button`, `Switch`, `TextInput`, `Slider`,
/// `Form`, `AspectFit`) and user/framework widgets (`Editor`, `Terminal`, `Chart`)
/// all implement this single trait.
pub trait Widget: Any {
    #[doc(hidden)]
    fn inspection_type(&self) -> &'static str {
        std::any::type_name::<Self>()
    }

    /// Optional presentation transform, outside layout and the local scene.
    fn presentation(&self) -> crate::Presentation {
        crate::Presentation::default()
    }

    /// Answer a speculative parent measurement without changing final placement,
    /// selection geometry or paint state. Return the constrained size and baselines.
    /// By default measurement uses the ordinary layout callback.
    fn measure_intrinsic(
        &mut self,
        _constraints: BoxConstraints,
        _text: &mut TextContext,
        _theme: &Theme,
    ) -> Option<(Size, [Option<f32>; 2])> {
        None
    }

    /// First and last alphabetic baselines relative to the top of the last layout.
    fn layout_baselines(&self) -> [Option<f32>; 2] {
        [None; 2]
    }

    /// Style sampled by the retained host for opt-in style animation.
    #[doc(hidden)]
    fn animated_box_style(&mut self) -> Option<&mut BoxStyle> {
        None
    }

    /// Return a `taffy::Style` if this widget supplies Flex/Grid item properties
    /// to an enclosing Flex/Grid parent.
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style::DEFAULT
    }

    /// Whether this widget can receive pointer/keyboard focus.
    fn focusable(&self) -> bool {
        false
    }

    /// Keyboard focus owner to use when assistive technology focuses this widget.
    fn accessibility_focus_proxy(&self) -> Option<NodeId> {
        None
    }

    /// Opt in to host editing commands independently of IME support.
    fn text_edit_client(&self) -> Option<&dyn TextEditClient> {
        None
    }

    fn text_edit_client_mut(&mut self) -> Option<&mut dyn TextEditClient> {
        None
    }

    /// Return the current committed text if this widget accepts IME input when focused.
    fn ime_text(&self) -> Option<&str> {
        None
    }

    /// Whether the focused widget accepts platform text entry.
    fn accepts_text_input(&self) -> bool {
        self.ime_text().is_some()
    }

    /// Whether a platform text composition currently owns keyboard input.
    fn ime_composing(&self) -> bool {
        false
    }

    /// Text that the focused widget can offer to its host clipboard.
    fn selected_text(&self) -> Option<String> {
        None
    }

    /// Composition and selection state in widget-local coordinates.
    fn ime_state(&self) -> Option<WidgetImeState> {
        None
    }

    fn ime_query_text(&self, _range: Range<usize>) -> Option<plico::ImeRangeResult<String>> {
        None
    }

    fn ime_query_bounds(&self, _range: Range<usize>) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        None
    }

    fn ime_character_index_for_point(&self, _point: plico_renderer::Point) -> Option<usize> {
        None
    }

    /// Notify the widget when keyboard focus changes, including window activation.
    fn focus_changed(&mut self, _focused: bool) -> DirtyFlags {
        DirtyFlags::empty()
    }

    /// Whether focus changes are consumed by the declaration.
    fn rebuild_on_focus(&self) -> bool {
        false
    }

    /// Update retained hover interest. Return true when the declaration
    /// consumes hover changes.
    fn hover_changed(&mut self, _hovered: bool) -> bool {
        false
    }

    /// Whether a focusable widget participates in keyboard Tab traversal.
    fn tab_stop(&self) -> bool {
        true
    }

    /// Whether pressing this widget moves keyboard focus to it.
    fn focus_on_pointer(&self) -> bool {
        self.focusable()
    }

    /// Whether a press here keeps the current keyboard focus.
    fn retains_focus_on_pointer(&self, _bounds: Rect, _point: kurbo::Point) -> bool {
        false
    }

    /// Cursor over this widget. Transparent content inherits from the hit area below it.
    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        self.interactive().then_some(crate::CursorStyle::Default)
    }

    /// A painted part of this widget that receives hits before its children.
    fn pointer_overlay(&self, _bounds: Rect, _point: kurbo::Point) -> Option<crate::CursorStyle> {
        None
    }

    /// Promoted children in paint order, above siblings in normal flow.
    fn pointer_priority_children(&self) -> &[NodeId] {
        &[]
    }

    /// Override the cursor while this widget owns the pressed pointer.
    fn captured_cursor(&self) -> Option<crate::CursorStyle> {
        None
    }

    /// Distance the focus indicator extends beyond the layout bounds.
    fn focus_ring_outset(&self) -> f64 {
        0.
    }

    /// Whether an interactive widget accepts a pointer at this widget-local point.
    fn pointer_hit_test(&self, _point: kurbo::Point) -> bool {
        true
    }

    /// Whether a widget participates in choosing a scroll event target.
    fn accepts_wheel(&self) -> bool {
        self.interactive()
    }

    /// Whether pointer hits inside this widget should target it (rather than pass through).
    fn interactive(&self) -> bool {
        false
    }

    /// Whether moving the widget in window space invalidates its local paint.
    fn tracks_world_rect(&self) -> bool {
        false
    }

    /// Whether changing between resting and scaled glyphs invalidates local paint.
    fn tracks_glyph_hinting(&self) -> bool {
        false
    }

    /// Extra painted area on each horizontal and vertical edge, in logical pixels.
    fn paint_outset(&self) -> [f32; 2] {
        [0.; 2]
    }

    /// Whether descendants are clipped to this widget's layout box.
    fn clips_children(&self) -> bool {
        false
    }

    /// Whether this region intercepts input above a native embedded view.
    fn covers_embedded_view(&self) -> bool {
        self.interactive()
    }

    /// Whether this widget renders in the top-level window overlay pass,
    /// escaping ancestor `clip` and `scroll` containers.
    fn is_overlay(&self) -> bool {
        false
    }

    /// Whether this portal participates in the visible overlay pass.
    fn overlay_present(&self) -> bool {
        true
    }

    /// Whether this subtree is paint-only and excluded from input and accessibility.
    fn is_inert(&self) -> bool {
        false
    }

    /// Anchor of a light-dismiss popup, if any.
    fn overlay_anchor(&self) -> Option<NodeId> {
        None
    }

    /// Last window-relative origin produced by this overlay's layout.
    fn overlay_origin(&self) -> Point {
        Point::ZERO
    }

    /// Node whose position determines this portal's layout.
    fn overlay_layout_target(&self) -> Option<NodeId> {
        self.overlay_anchor()
    }

    /// Ask a light-dismiss popup to close.
    fn dismiss_overlay(&mut self) {}

    /// Whether Tab dismisses this non-modal dialog and resumes at its anchor.
    fn dismisses_on_tab(&self) -> bool {
        false
    }

    /// Whether this overlay routes arrow keys between menu items.
    fn is_menu_overlay(&self) -> bool {
        false
    }

    /// Whether this overlay blocks events & focus behind it (modal focus trap).
    fn is_modal(&self) -> bool {
        false
    }

    /// Whether this widget receives unhandled window key events and window focus
    /// changes even when not keyboard-focused (e.g. game surfaces).
    fn wants_window_keys(&self) -> bool {
        false
    }

    /// Whether this widget repaints whenever its parent's pressed state changes (e.g. ink ripple).
    fn observes_parent_press(&self) -> bool {
        false
    }

    /// Capture a touch pair on this widget or its descendants. The innermost
    /// common recognizer receives both contacts until all fingers lift.
    fn accepts_multi_touch(&self) -> bool {
        false
    }

    /// Opt in to ancestor arbitration. Candidates are tried deepest first.
    fn gesture_axis(&self, _down: &plico_renderer::PointerEvent) -> Option<crate::GestureAxis> {
        None
    }

    /// Minimum displacement in local DIPs before competing for a descendant's drag.
    fn gesture_slop(&self, _down: &plico_renderer::PointerEvent) -> f64 {
        6.
    }

    /// Replay the original press just before the first qualifying move.
    /// Handle that move to capture, or decline and receive Cancel.
    fn observe_pointer_down(
        &mut self,
        _ev: &plico_renderer::PointerEvent,
        _at: std::time::Duration,
    ) {
    }

    /// Synchronize any text or layout caches needed by the next event.
    fn prepare_for_event(&mut self, _text: &mut TextContext) -> DirtyFlags {
        DirtyFlags::empty()
    }

    /// Measure and lay out this widget (and any children) within `constraints`.
    /// Containers default to the same shared layout as built-in rows and
    /// columns. Override [`Self::taffy_style`] to choose the layout.
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        cx.layout_children(self.taffy_style(), constraints)
    }

    /// Emit 2D paint commands into Plico's backend-neutral [`Scene`].
    /// The default paints children in declaration order without extra chrome.
    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    /// Invoke this widget from its native projection or accessibility action.
    fn activate(&mut self) -> EventResult {
        EventResult::IGNORED
    }

    /// Focus this control on an assistive click without interpreting it as pointer input.
    fn focus_only_on_semantic_click(&self) -> bool {
        false
    }

    /// Opt in to a secondary pointer press that starts on this widget.
    fn accepts_secondary_click(&self) -> bool {
        false
    }

    /// Invoke the secondary action after release on the original widget.
    fn activate_secondary(&mut self) -> EventResult {
        EventResult::IGNORED
    }

    /// Apply an explicit expansion state from assistive technology.
    fn set_expanded(&mut self, _expanded: bool) -> EventResult {
        EventResult::IGNORED
    }

    /// Accept a numeric value from assistive technology or scripted input.
    fn set_numeric_value(&mut self, _value: f64) -> EventResult {
        EventResult::IGNORED
    }

    /// Apply one authored numeric step for an accessibility increment or decrement.
    fn step_numeric_value(&mut self, _increase: bool) -> EventResult {
        EventResult::IGNORED
    }

    /// Accept a replacement value from a native text control.
    fn replace_native_text(&mut self, _text: &str) -> EventResult {
        EventResult::IGNORED
    }

    /// Accept submission from a native text control.
    fn submit_native_text(&mut self) -> EventResult {
        EventResult::IGNORED
    }

    /// Handle pointer, keyboard, wheel, or IME events.
    fn on_event(&mut self, _cx: &mut EventCx<'_>, _event: &UiEvent) -> EventResult {
        EventResult::IGNORED
    }

    /// Install host services on an embedded renderer widget.
    #[doc(hidden)]
    fn install_host_services(
        &mut self,
        _gpu: Option<plico_renderer::source::GpuContext>,
        _wake: Option<plico_renderer::WakeCallback>,
        _clicks: plico_renderer::MultiClickSettings,
    ) {
    }

    #[doc(hidden)]
    fn sync_hosted_geometry(
        &mut self,
        _geometry: plico_renderer::WidgetGeometry,
        _time: FrameTime,
    ) {
    }

    #[doc(hidden)]
    fn hosted_layout_feedback(
        &mut self,
        _text: &mut TextContext,
        _rect: &dyn Fn(NodeId) -> Option<Rect>,
    ) -> plico_renderer::WidgetChanges {
        plico_renderer::WidgetChanges::empty()
    }

    #[doc(hidden)]
    fn poll_hosted(&mut self) -> plico_renderer::WidgetChanges {
        plico_renderer::WidgetChanges::empty()
    }

    #[doc(hidden)]
    fn hosted_animation_deadline(&self) -> Option<web_time::Instant> {
        None
    }

    #[doc(hidden)]
    fn take_due_hosted_frame(&self, _now: web_time::Instant) -> bool {
        false
    }

    #[doc(hidden)]
    fn take_hosted_effect(&mut self) -> Option<(u64, plico_renderer::EffectRequest)> {
        None
    }

    #[doc(hidden)]
    fn complete_hosted_effect(
        &mut self,
        _instance: u64,
        _completion: plico_renderer::EffectCompletion,
    ) {
    }

    /// Prepare focused text geometry for navigation that depends on the incoming key.
    fn prepare_for_key_event(&mut self, _text: &mut TextContext, _key: &plico_renderer::KeyEvent) {}

    /// Activate a link in the current accessible text document.
    fn activate_text_link(&mut self, _revision: u64, _start: usize) -> EventResult {
        EventResult::IGNORED
    }

    /// Set an accessible selection in a particular document revision.
    fn set_text_selection(&mut self, _revision: u64, _selection: [usize; 2]) -> EventResult {
        EventResult::IGNORED
    }

    /// Replace the accessible editor's complete document or current selection.
    fn replace_text(&mut self, _range: plico::TextReplacement, _text: &str) -> EventResult {
        EventResult::IGNORED
    }

    /// Supply the plain document and current selection of an editable control.
    fn semantic_text(
        &self,
        _cx: &AccessCx<'_>,
    ) -> Option<plico_renderer::platform::accessibility::SemanticText> {
        None
    }

    /// Populate accessibility metadata for assistive technology and testing.
    fn accessibility(&self, _cx: &AccessCx<'_>, _node: &mut SemanticNode) {}

    /// Advance host-driven animations. Return `true` to request another frame.
    fn on_anim_frame(&mut self, _time: FrameTime) -> bool {
        false
    }
}

impl dyn Widget {
    /// Upcast directly instead of adding two virtual methods per widget type.
    pub fn as_any(&self) -> &dyn Any {
        self
    }

    pub fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Existing external widgets can drop this invocation. Upcasting is automatic.
#[deprecated(note = "remove impl_widget_any!() from the Widget implementation")]
#[macro_export]
macro_rules! impl_widget_any {
    () => {};
}

/// Fixed capabilities for built-in widgets.
/// State-dependent methods stay explicit in the impl.
macro_rules! capabilities {
    ($($name:ident = $value:literal),+ $(,)?) => {

        $(fn $name(&self) -> bool { $value })+
    };
}
pub(crate) use capabilities;

/// Reuse a retained child's widget operations in a composite widget. List
/// the forwarded operations explicitly so e.g. delegation of painting never
/// implicitly opts a wrapper into focus or pointer interaction.
macro_rules! delegate_widget {
    ($field:ident: $($method:ident),+ $(,)?) => {
        $($crate::widget::delegate_widget!(@method $field $method);)+
    };
    (@method $field:ident taffy_style) => {
        fn taffy_style(&self) -> taffy::Style {
            self.$field.taffy_style()
        }
    };
    (@method $field:ident layout) => {
        fn layout(
            &mut self,
            cx: &mut $crate::LayoutCx<'_>,
            constraints: $crate::BoxConstraints,
        ) -> $crate::Size {
            self.$field.layout(cx, constraints)
        }
    };
    (@method $field:ident paint) => {
        fn paint(&self, cx: &mut $crate::PaintCx<'_>, scene: &mut $crate::Scene) {
            self.$field.paint(cx, scene)
        }
    };
    (@method $field:ident interactive) => {
        fn interactive(&self) -> bool {
            self.$field.interactive()
        }
    };
    (@method $field:ident focusable) => {
        fn focusable(&self) -> bool {
            self.$field.focusable()
        }
    };
    (@method $field:ident clips_children) => {
        fn clips_children(&self) -> bool {
            self.$field.clips_children()
        }
    };
    (@method $field:ident pointer_cursor) => {
        fn pointer_cursor(&self) -> Option<$crate::CursorStyle> {
            self.$field.pointer_cursor()
        }
    };
}
pub(crate) use delegate_widget;

/// Delegate a BoxStyle-backed widget's Taffy style and optional box painting.
macro_rules! impl_taffy_box_style {
    ($direction:ident) => {
        fn taffy_style(&self) -> ::taffy::Style {
            self.style
                .to_taffy_flex($crate::style::FlexDirection::$direction)
        }
    };
    ($direction:ident, paint) => {
        $crate::widget::impl_taffy_box_style!($direction);
        $crate::widget::impl_paint_box!(style);
    };
}

macro_rules! impl_paint_box {
    ($($style:tt)+) => {
        fn paint(&self, cx: &mut $crate::PaintCx<'_>, scene: &mut $crate::Scene) {
            cx.paint_box(scene, &self.$($style)+);
            cx.paint_children(scene);
        }
    };
}

pub(crate) use {impl_paint_box, impl_taffy_box_style};

/// Common WidgetSpec contract for builders with a stored optional key.
/// Computed keys and keys delegated to child specs stay explicit.
macro_rules! keyed_spec {
    ($widget:ty => $response:ty) => {
        type Widget = $widget;
        type Response = $response;

        fn explicit_key(&self) -> Option<$crate::Key> {
            self.key
        }
    };
}
pub(crate) use keyed_spec;

/// A spec that already is its retained widget needs only its update policy.
macro_rules! mount_self {
    () => {
        type Widget = Self;
        type Response = ();

        fn mount(self) -> (Self, ()) {
            (self, ())
        }
    };
}
pub(crate) use mount_self;

/// Owned declarative specification that reconciles into a retained [`Widget`].
///
/// Implementing [`WidgetSpec`] makes any custom widget a first-class owned builder
/// usable with `.show(ui)` — identical to built-in widgets.
pub trait WidgetSpec: Sized {
    type Widget: Widget;
    type Response;

    /// Optional explicit identity for dynamic lists and reordered children.
    fn explicit_key(&self) -> Option<crate::Key> {
        None
    }

    /// Opt in to post-layout position and bounds interpolation. The widget
    /// must paint relative to PaintCx::rect without remeasuring its children.
    fn layout_animation(&self) -> Option<plico::Animation> {
        None
    }

    /// Opt in to retained interpolation of this declaration's box style.
    #[doc(hidden)]
    fn style_animation(&self) -> Option<plico::Animation> {
        None
    }

    /// Create the retained widget on first mount.
    fn mount(self) -> (Self::Widget, Self::Response);

    /// Update an already-mounted retained widget in place, returning `(dirty, response)`.
    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response);
}
