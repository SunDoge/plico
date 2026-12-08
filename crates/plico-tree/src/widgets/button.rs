//! Owned `button(...)` and `button_base(...)` builders with hover/press/focus/click
//! and keyboard activation (Enter / Space).

use std::borrow::Cow;
use std::hash::Hash;
use std::sync::Arc;

use kurbo::{Affine, Stroke};
use plico::SvgAsset;
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticRole, SemanticToggleState, UiEvent,
    corner_shape::corner_shape,
    style::{CornerRadii, TextAlign},
    svg::SvgImage,
    text::{
        brush_for_color, layout_text_styled, layout_text_styled_overflow, single_line_text_metrics,
    },
};

use crate::{
    impl_box_style_methods,
    key::Key,
    style::{BoxStyle, Color, Edges, FlexDirection, resolve_color},
    ui::Ui,
    widget::{
        BoxConstraints, DirtyFlags, EventCx, EventResult, InnerResponse, LayoutCx, PaintCx,
        Response, Size, Widget, WidgetSpec,
    },
};

mod face_motion;
use face_motion::FaceMotion;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Standard,
    Primary,
    Ghost,
    CustomBase,
}

#[derive(Clone, Copy)]
enum Activation {
    Pointer,
    Keyboard(plico::MenuKeyboardFocus),
    Navigate(ChoiceNavigation),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceNavigation {
    Left,
    Right,
    Up,
    Down,
    First,
    Last,
}

impl ChoiceNavigation {
    fn from_key(key: &str) -> Option<Self> {
        Some(match key {
            "ArrowLeft" => Self::Left,
            "ArrowRight" => Self::Right,
            "ArrowUp" => Self::Up,
            "ArrowDown" => Self::Down,
            "Home" => Self::First,
            "End" => Self::Last,
            _ => return None,
        })
    }
}

/// Retained interactive button widget.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ToggleKey {
    Enter,
    Space,
}

impl ToggleKey {
    fn from_key(key: &str) -> Option<Self> {
        match key {
            "Enter" => Some(Self::Enter),
            " " | "Space" => Some(Self::Space),
            _ => None,
        }
    }
}

mod glass_motion;
use glass_motion::GlassMotion;

mod horizontal_drag;
pub(super) use horizontal_drag::DragPosition;
use horizontal_drag::HorizontalDrag;

pub struct ButtonWidget {
    pub label: String,
    pub aria_label: Option<String>,
    aria_value: Option<String>,
    aria_shortcut: Option<String>,
    pub icon_source: Option<&'static str>,
    pub icon_size: f32,
    pub variant: ButtonVariant,
    pub style: BoxStyle,
    pub font_size: f32,
    text_color: Option<Color>,
    focus_ring_offset: f32,
    focus_ring_color: Color,
    pub weight: u16,
    pressed_inside: bool,
    pending_click: Option<Activation>,
    armed_toggle_key: Option<ToggleKey>,
    pending_secondary: bool,
    semantics: ButtonSemantics,
    cached_arc: Arc<str>,
    cached_icon_rgb: u32,
    cached_icon: Option<SvgImage>,
    children_layout: Option<Box<super::flex::TaffyLayout>>,
    face_motion: Option<Box<FaceMotion>>,
    glass_motion: Option<Box<GlassMotion>>,
    pub(super) popup_morphing: bool,
    horizontal_drag: Option<Box<HorizontalDrag>>,
}

impl ButtonWidget {
    pub fn foreground(&self) -> Color {
        self.text_color.unwrap_or(match self.variant {
            ButtonVariant::Primary => Color::OnAccent,
            _ => Color::Foreground,
        })
    }

    pub(super) fn horizontal_drag(&self) -> Option<DragPosition> {
        self.horizontal_drag
            .as_ref()
            .and_then(|drag| drag.position())
    }

    pub(super) fn clear_horizontal_drag(&mut self) {
        if let Some(drag) = &mut self.horizontal_drag {
            drag.clear();
        }
    }

    pub(super) fn paint_label(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let fg = self.foreground();
        let rect = cx.rect();
        let icon_w = if self.cached_icon.is_some() {
            f64::from(self.icon_size)
        } else {
            0.
        };
        let text_layout = if self.label.is_empty() {
            None
        } else {
            let arc = if self.cached_arc.as_ref() == self.label.as_str() {
                self.cached_arc.clone()
            } else {
                Arc::from(self.label.as_str())
            };
            let rgba = brush_for_color(resolve_color(cx.theme(), fg));
            let gap = if icon_w > 0. {
                f64::from(self.style.gap.max(6.))
            } else {
                0.
            };
            let available = (rect.width()
                - icon_w
                - gap
                - f64::from(self.style.padding.left + self.style.padding.right))
            .max(0.);
            Some(layout_text_styled_overflow(
                cx.text(),
                arc,
                self.font_size,
                f32::from(self.weight),
                false,
                0.,
                None,
                TextAlign::Start,
                rgba,
                Arc::from([]),
                None,
                Some(available as f32),
                true,
            ))
        };
        let text_w = text_layout.as_ref().map_or(0., |l| f64::from(l.width()));
        let gap = if icon_w > 0. && text_w > 0. {
            f64::from(self.style.gap.max(6.))
        } else {
            0.
        };
        let total = icon_w + gap + text_w;
        let mut cursor_x = rect.x0 + ((rect.width() - total).max(0.) * 0.5);
        if let Some(img) = &self.cached_icon {
            let [iw, ih] = img.size();
            if iw > 0. && ih > 0. {
                let s = f64::from(self.icon_size);
                let iy = rect.y0 + ((rect.height() - s).max(0.) * 0.5);
                let transform = Affine::translate((cursor_x, iy))
                    * Affine::scale_non_uniform(s / f64::from(iw), s / f64::from(ih));
                scene.draw_svg(img.document().clone(), transform);
                cursor_x += icon_w + gap;
            }
        }
        if let Some(layout) = text_layout {
            let glyph_scene = cx.text().glyph_scene(&layout);
            let y_off = single_line_text_metrics(&layout, rect.height() as f32)
                .map_or(0., |m| f64::from(m.line_box[1]));
            scene.append_cached_scene(
                (*glyph_scene).clone(),
                Affine::translate((cursor_x, rect.y0 + y_off)),
            );
        }
    }

    pub(crate) fn is_select_option(&self) -> bool {
        self.semantics.role == Some(plico_renderer::SemanticRole::Option)
    }

    pub(super) fn menu_projection(&self) -> Option<(Option<bool>, bool)> {
        if self.is_select_option() || self.semantics.keep_focus {
            return None;
        }
        let checked = self
            .semantics
            .checked
            .or(self.semantics.pressed)
            .or_else(|| {
                (self.semantics.role == Some(SemanticRole::RadioButton))
                    .then_some(self.style.selected)
            });
        Some((checked, self.semantics.menu_keys()))
    }

    pub(crate) fn submenu_direction(&self) -> Option<plico::Direction> {
        self.semantics.submenu.then_some(self.style.direction)
    }

    fn ensure_icon(&mut self, rgb: u32) {
        if let Some(src) = self.icon_source {
            if self.cached_icon.is_none() || self.cached_icon_rgb != rgb {
                self.cached_icon_rgb = rgb;
                self.cached_icon = SvgImage::parse_with_current_color(src, rgb).ok();
            }
        } else {
            self.cached_icon = None;
        }
    }
}

impl Widget for ButtonWidget {
    fn animated_box_style(&mut self) -> Option<&mut BoxStyle> {
        Some(&mut self.style)
    }

    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Row)
    }

    fn hover_changed(&mut self, _: bool) -> bool {
        self.is_select_option() || self.semantics.track_menu_hover || self.semantics.track_hover
    }

    fn focusable(&self) -> bool {
        !self.style.disabled && !self.is_select_option() && !self.semantics.keep_focus
    }

    fn focus_on_pointer(&self) -> bool {
        self.focusable() && !self.semantics.keep_pointer_focus
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn tab_stop(&self) -> bool {
        self.semantics
            .group_tab_stop
            .unwrap_or_else(|| !self.semantics.is_choice() || self.style.selected)
    }

    fn pointer_cursor(&self) -> Option<crate::CursorStyle> {
        (!self.style.disabled).then(|| self.style.cursor.unwrap_or(crate::CursorStyle::Pointer))
    }

    fn captured_cursor(&self) -> Option<crate::CursorStyle> {
        self.style.cursor.filter(|_| !self.style.disabled)
    }

    fn focus_ring_outset(&self) -> f64 {
        f64::from(self.focus_ring_offset + 2.).max(0.)
    }

    fn clips_children(&self) -> bool {
        self.style.clip
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if cx.has_children() {
            let style = self.taffy_style();
            return self.children_layout.get_or_insert_with(Box::default).run(
                style,
                cx,
                constraints,
            );
        }

        if self.cached_arc.as_ref() != self.label.as_str() {
            self.cached_arc = Arc::from(self.label.as_str());
        }
        let fg = self.text_color.unwrap_or(match self.variant {
            ButtonVariant::Primary => Color::OnAccent,
            _ => Color::Foreground,
        });
        self.ensure_icon(cx.theme().resolve(fg));
        let icon_w = if self.icon_source.is_some() {
            self.icon_size
        } else {
            0.
        };
        let (text_w, text_h) = if self.label.is_empty() {
            (0., 0.)
        } else {
            let rgba = brush_for_color(resolve_color(cx.theme(), fg));
            let layout = layout_text_styled(
                cx.text(),
                self.cached_arc.clone(),
                self.font_size,
                f32::from(self.weight),
                false,
                None,
                TextAlign::Center,
                rgba,
                Arc::from([]),
                None,
                None,
            );
            (layout.width().ceil(), layout.height().ceil())
        };
        let gap = if icon_w > 0. && text_w > 0. {
            self.style.gap.max(6.)
        } else {
            0.
        };
        let fallback_w = icon_w + gap + text_w + self.style.padding.left + self.style.padding.right;
        let min_h = match self.style.min_height {
            crate::Length::Px(v) => v,
            _ => f32::from(cx.theme().metrics.control_height),
        };
        let fallback_h =
            (text_h.max(icon_w) + self.style.padding.top + self.style.padding.bottom).max(min_h);
        self.style.resolve_size(constraints, fallback_w, fallback_h)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if self.popup_morphing {
            return;
        }
        let mut style = self.style;
        match self.variant {
            ButtonVariant::Primary => {
                style.background.get_or_insert(Color::Accent);
                style.hover_background.get_or_insert(Color::AccentHover);
                style.pressed_background.get_or_insert(Color::AccentPressed);
            }
            ButtonVariant::Standard => {
                style.background.get_or_insert(Color::Control);
                style.hover_background.get_or_insert(Color::ControlHover);
                style
                    .pressed_background
                    .get_or_insert(Color::ControlPressed);
                if style.border_width == 0. {
                    style.border_width = 1.;
                    style.border_color = Some(Color::Border);
                }
            }
            ButtonVariant::Ghost => {
                style.hover_background.get_or_insert(Color::ControlHover);
                style
                    .pressed_background
                    .get_or_insert(Color::ControlPressed);
            }
            ButtonVariant::CustomBase => {}
        }

        if let Some(motion) = &self.face_motion
            && style.material.is_none()
        {
            motion.apply(cx, &mut style);
        }
        let dimmed = style.disabled && self.variant != ButtonVariant::CustomBase;
        if dimmed {
            scene.push_opacity_layer(0.45);
        }
        if let Some(mut glass) = style.material {
            if style.background == Some(Color::Accent) {
                glass.tint = Color::AccentPressed;
                glass.tint_opacity = 1.;
                glass.fallback = Color::Accent;
            }
            if let Some(motion) = &self.glass_motion {
                motion.paint(glass, style, cx, scene);
            } else {
                style.material = Some(glass);
                cx.paint_box(scene, &style);
            }
        } else {
            cx.paint_box(scene, &style);
        }

        let ring_visible = cx.focused()
            && (!self.semantics.focus_visible_only || cx.tree.focus_visible)
            && !style.disabled
            && !self.semantics.track_menu_hover;
        let ring_opacity = self
            .face_motion
            .as_ref()
            .map_or(f32::from(ring_visible), |motion| {
                motion.focus_opacity(cx, ring_visible, style.disabled)
            });
        if ring_opacity > 0. {
            let focus_brush =
                resolve_color(cx.theme(), self.focus_ring_color).multiply_alpha(ring_opacity);
            let gap = self.focus_ring_offset + 1.;
            let ring_rect = cx.rect().inflate(f64::from(gap), f64::from(gap));
            let ring = corner_shape(
                ring_rect,
                CornerRadii::uniform((style.radius + gap).max(0.)),
                style.corner_smoothing,
            );
            scene.stroke(&Stroke::new(2.), Affine::IDENTITY, focus_brush, None, &ring);
        }

        if self.variant == ButtonVariant::CustomBase {
            cx.paint_box_children(scene, &style);
            return;
        }

        self.paint_label(cx, scene);
        if dimmed {
            scene.pop_layer();
        }
    }

    fn set_expanded(&mut self, expanded: bool) -> EventResult {
        if self
            .semantics
            .disclosure
            .is_some_and(|current| current != expanded)
        {
            self.activate()
        } else {
            EventResult::IGNORED
        }
    }

    fn activate(&mut self) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        self.pending_click = Some(Activation::Keyboard(plico::MenuKeyboardFocus::First));
        EventResult::REBUILD
    }

    fn accepts_secondary_click(&self) -> bool {
        self.semantics.secondary_clicks && !self.style.disabled
    }

    fn activate_secondary(&mut self) -> EventResult {
        if !self.accepts_secondary_click() {
            return EventResult::IGNORED;
        }
        self.pending_secondary = true;
        EventResult::REBUILD
    }

    fn focus_changed(&mut self, focused: bool) -> DirtyFlags {
        if !focused && self.armed_toggle_key.take().is_some() {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        }
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.style.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down
                    if ev.button == Some(PointerButton::Primary)
                        || self.horizontal_drag.is_some()
                            && ev.properties.primary
                            && ev.properties.pointer_type == plico_renderer::PointerType::Touch =>
                {
                    self.pressed_inside = true;
                    if let Some(drag) = &mut self.horizontal_drag {
                        drag.start(ev);
                    }
                    if self.focus_on_pointer() {
                        cx.focus_self();
                    }
                    EventResult {
                        handled: true,
                        request_rebuild: self.semantics.track_press,
                        request_paint: true,
                        ..EventResult::IGNORED
                    }
                }
                PointerPhase::Move if self.pressed_inside => {
                    if self
                        .horizontal_drag
                        .as_mut()
                        .is_some_and(|drag| drag.sample(cx, ev))
                    {
                        EventResult::REBUILD
                    } else {
                        EventResult::IGNORED
                    }
                }
                PointerPhase::Up
                    if self.pressed_inside && ev.button != Some(PointerButton::Secondary) =>
                {
                    self.pressed_inside = false;
                    if self
                        .horizontal_drag
                        .as_mut()
                        .is_some_and(|drag| drag.sample(cx, ev))
                    {
                        return EventResult::REBUILD;
                    }
                    let inside = cx
                        .rect()
                        .contains(kurbo::Point::new(ev.position.x, ev.position.y));
                    if inside {
                        self.pending_click = Some(Activation::Pointer);
                        EventResult::REBUILD
                    } else {
                        EventResult {
                            handled: true,
                            request_rebuild: self.semantics.track_press,
                            request_paint: true,
                            ..EventResult::IGNORED
                        }
                    }
                }
                PointerPhase::Cancel => {
                    self.pressed_inside = false;
                    let dragging = self
                        .horizontal_drag
                        .as_mut()
                        .is_some_and(|drag| drag.clear());
                    EventResult {
                        handled: false,
                        request_rebuild: self.semantics.track_press || dragging,
                        request_paint: true,
                        ..EventResult::IGNORED
                    }
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == KeyPhase::Down
                    && self.semantics.group_tab_stop.is_some()
                    && !ev.repeat
                    && ((ev.modifiers.is_empty()
                        && matches!(ev.key.as_str(), "ArrowLeft" | "ArrowRight"))
                        || (ev.modifiers == plico::Modifiers::ALT
                            && ev.key == "ArrowDown"
                            && !self.semantics.menu_keys())) =>
            {
                self.pending_click = ChoiceNavigation::from_key(&ev.key).map(Activation::Navigate);
                EventResult::REBUILD
            }
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == KeyPhase::Down
                    && ev.modifiers.is_empty()
                    && let Some(intent) = ChoiceNavigation::from_key(&ev.key)
                    && (self.semantics.is_choice()
                        || (self.semantics.accordion_header
                            && matches!(
                                intent,
                                ChoiceNavigation::Up
                                    | ChoiceNavigation::Down
                                    | ChoiceNavigation::First
                                    | ChoiceNavigation::Last
                            ))) =>
            {
                self.pending_click = Some(Activation::Navigate(intent));
                EventResult::REBUILD
            }
            UiEvent::Key(ev)
                if cx.focused()
                    && self.semantics.pressed.is_some()
                    && let Some(key) = ToggleKey::from_key(&ev.key) =>
            {
                match ev.phase {
                    KeyPhase::Down => {
                        if !ev.repeat {
                            self.armed_toggle_key = Some(key);
                        }
                        EventResult::HANDLED
                    }
                    KeyPhase::Up if self.armed_toggle_key == Some(key) => {
                        self.armed_toggle_key = None;
                        self.pending_click =
                            Some(Activation::Keyboard(plico::MenuKeyboardFocus::First));
                        EventResult::REBUILD
                    }
                    _ => EventResult::IGNORED,
                }
            }
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == KeyPhase::Down
                    && !(ev.repeat
                        && (self.semantics.popup.is_some()
                            || self.semantics.disclosure.is_some()
                            || matches!(
                                self.semantics.role,
                                Some(SemanticRole::Switch | SemanticRole::CheckBox)
                            )))
                    && (matches!(ev.key.as_str(), "Enter" | " " | "Space")
                        || (self.semantics.menu_keys()
                            && matches!(ev.key.as_str(), "ArrowDown" | "ArrowUp"))) =>
            {
                let focus = if ev.key == "ArrowUp" {
                    plico::MenuKeyboardFocus::Last
                } else {
                    plico::MenuKeyboardFocus::First
                };
                self.pending_click = Some(Activation::Keyboard(focus));
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &crate::AccessCx<'_>, node: &mut plico_renderer::SemanticNode) {
        node.role = self
            .semantics
            .role
            .unwrap_or(plico_renderer::SemanticRole::Button);
        if self.semantics.current_page {
            node.states.current = Some(plico_renderer::SemanticCurrent::Page);
        }
        node.states.popup = self.semantics.popup.map(|(role, _)| role);
        node.states.expanded = self
            .semantics
            .disclosure
            .or(self.semantics.aria_expanded)
            .or_else(|| self.semantics.popup.map(|(_, expanded)| expanded));
        node.label = Some(
            self.aria_label
                .clone()
                .unwrap_or_else(|| self.label.clone()),
        );
        node.disabled = self.style.disabled;
        node.value.clone_from(&self.aria_value);
        if let Some(shortcut) = &self.aria_shortcut {
            node.relations
                .get_or_insert_with(Default::default)
                .keyboard_shortcut = Some(shortcut.clone());
        }
        if node.role == SemanticRole::ColorWell {
            node.relations
                .get_or_insert_with(Default::default)
                .description
                .clone_from(&node.value);
        }
        if node.role == SemanticRole::Option
            && let Some(description) = node.value.take()
        {
            node.relations
                .get_or_insert_with(Default::default)
                .description = Some(description);
        }
        if let Some((position, size)) = self.semantics.option_set {
            node.states.set_position = Some(position);
            node.states.set_size = Some(size);
        }
        if self.style.selected
            || self.is_select_option()
            || self.semantics.is_choice()
            || self.semantics.navigation_selection
        {
            node.states.selected = Some(self.style.selected);
        }
        let toggle_state = |on| {
            if on {
                SemanticToggleState::On
            } else {
                SemanticToggleState::Off
            }
        };
        node.states.pressed = self.semantics.pressed.map(toggle_state);
        node.states.checked = self
            .semantics
            .checked
            .or_else(|| (node.role == SemanticRole::RadioButton).then_some(self.style.selected))
            .map(toggle_state);
    }

    crate::impl_widget_any!();
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ButtonSemantics {
    keep_focus: bool,
    keep_pointer_focus: bool,
    group_tab_stop: Option<bool>,
    checked: Option<bool>,
    pressed: Option<bool>,
    focus_visible_only: bool,
    submenu: bool,
    disclosure: Option<bool>,
    aria_expanded: Option<bool>,
    current_page: bool,
    navigation_selection: bool,
    accordion_header: bool,
    track_menu_hover: bool,
    track_hover: bool,
    track_press: bool,
    track_horizontal_drag: bool,
    secondary_clicks: bool,
    role: Option<plico_renderer::SemanticRole>,
    popup: Option<(plico_renderer::SemanticPopup, bool)>,
    option_set: Option<(usize, usize)>,
}

impl ButtonSemantics {
    fn is_choice(self) -> bool {
        matches!(
            self.role,
            Some(SemanticRole::Tab | SemanticRole::RadioButton)
        )
    }

    fn menu_keys(self) -> bool {
        matches!(self.popup, Some((plico_renderer::SemanticPopup::Menu, _)))
    }
}

/// Owned button builder.
#[must_use = "call .show(ui) to render"]
pub struct Button<'t> {
    key: Option<Key>,
    label: Cow<'t, str>,
    aria_label: Option<Cow<'t, str>>,
    aria_value: Option<Cow<'t, str>>,
    aria_shortcut: Option<Cow<'t, str>>,
    tooltip: Option<Cow<'t, str>>,
    tooltip_immediate: bool,
    tooltip_bounds: Option<kurbo::Rect>,
    semantics: ButtonSemantics,
    icon_source: Option<&'static str>,
    icon_size: f32,
    variant: ButtonVariant,
    style: BoxStyle,
    style_animation: Option<plico::Animation>,
    font_size: Option<f32>,
    text_color: Option<Color>,
    focus_ring_offset: f32,
    focus_ring_color: Color,
    weight: u16,
}

impl<'t> Button<'t> {
    /// Animate compatible layout lengths, padding, gap, and surface paint.
    /// Frames are sampled by the host and run layout only when geometry changes.
    pub fn animate_style(mut self, animation: plico::Animation) -> Self {
        animation.validate();
        self.style_animation = Some(plico::Animation {
            non_motion: false,
            ..animation
        });
        self
    }

    impl_box_style_methods!(style);

    pub fn cursor(mut self, cursor: crate::CursorStyle) -> Self {
        self.style.cursor = Some(cursor);
        self
    }

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn icon(mut self, asset: &SvgAsset) -> Self {
        self.icon_source = Some(asset.source());
        self
    }

    pub fn icon_size(mut self, size: f32) -> Self {
        self.icon_size = size;
        self
    }

    /// Expose the expanded state of content associated with this control.
    pub fn aria_expanded(mut self, expanded: bool) -> Self {
        self.semantics.aria_expanded = Some(expanded);
        self
    }

    pub fn aria_label(mut self, label: impl Into<Cow<'t, str>>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    pub(super) fn aria_shortcut(mut self, value: impl Into<Cow<'t, str>>) -> Self {
        self.aria_shortcut = Some(value.into());
        self
    }

    pub(super) fn aria_value(mut self, value: impl Into<Cow<'t, str>>) -> Self {
        self.aria_value = Some(value.into());
        self
    }

    /// Attach a delayed, accessible tooltip to this button.
    /// Request a declaration when the pointer enters or leaves this button.
    pub fn track_hover(mut self) -> Self {
        self.semantics.track_hover = true;
        self
    }

    /// Request declaration on pointer press and release for custom content feedback.
    pub fn track_press(mut self) -> Self {
        self.semantics.track_press = true;
        self
    }

    pub(super) fn track_horizontal_drag(mut self) -> Self {
        self.semantics.track_press = true;
        self.semantics.track_horizontal_drag = true;
        self
    }

    /// Publish a distinct click when the secondary pointer button is released on this button.
    pub fn secondary_clicks(mut self) -> Self {
        self.semantics.secondary_clicks = true;
        self
    }

    pub fn tooltip(mut self, message: impl Into<Cow<'t, str>>) -> Self {
        self.tooltip = Some(message.into());
        self.tooltip_immediate = false;
        self.tooltip_bounds = None;
        self
    }

    /// Attach an immediate (zero-delay) accessible tooltip to this button.
    pub fn tooltip_immediate(mut self, message: impl Into<Cow<'t, str>>) -> Self {
        self.tooltip = Some(message.into());
        self.tooltip_immediate = true;
        self.tooltip_bounds = None;
        self
    }

    /// Use the standard tooltip interaction and accessibility with caller-drawn
    /// content. The bounds are relative to the top-left of the laid-out button.
    /// Use [`Ui::tooltip_open`] to drive the contents and [`Ui::tooltip_layer`] to draw them.
    pub fn custom_tooltip(mut self, message: impl Into<Cow<'t, str>>, bounds: kurbo::Rect) -> Self {
        self.tooltip = Some(message.into());
        self.tooltip_immediate = true;
        self.tooltip_bounds =
            (bounds.is_finite() && bounds.width() > 0. && bounds.height() > 0.).then_some(bounds);
        self
    }

    pub(super) fn popup(mut self, role: plico_renderer::SemanticPopup, expanded: bool) -> Self {
        self.semantics.popup = Some((role, expanded));
        self
    }

    pub(super) fn choice(mut self, role: SemanticRole, focus_visible_only: bool) -> Self {
        self.semantics.focus_visible_only = focus_visible_only;
        self.semantics.role = Some(role);
        self
    }

    pub(super) fn navigation_selection(mut self) -> Self {
        self.semantics.navigation_selection = true;
        self
    }

    pub(super) fn current_page(mut self, current: bool) -> Self {
        self.semantics.current_page = current;
        self
    }

    pub(super) fn disclosure(mut self, open: bool, in_accordion: bool) -> Self {
        self.semantics.disclosure = Some(open);
        self.semantics.accordion_header = in_accordion;
        self
    }

    pub(super) fn split_segment(mut self, tab_stop: bool) -> Self {
        self.semantics.group_tab_stop = Some(tab_stop);
        self
    }

    /// Activate with the pointer without taking focus from an editor.
    pub fn keep_pointer_focus(mut self) -> Self {
        self.semantics.keep_pointer_focus = true;
        self
    }

    pub(super) fn is_disabled(&self) -> bool {
        self.style.disabled
    }

    pub(super) fn keep_focus(mut self) -> Self {
        self.semantics.keep_focus = true;
        self
    }

    pub(super) fn select_option(mut self, index: usize, count: usize) -> Self {
        self.semantics.role = Some(plico_renderer::SemanticRole::Option);
        self.semantics.option_set = Some((index + 1, count));
        self
    }

    pub(super) fn command_option(mut self, index: usize, count: usize, selected: bool) -> Self {
        self.semantics.checked = Some(selected);
        self.select_option(index, count)
            .selected(selected)
            .keep_focus()
    }

    pub(super) fn menu_item(mut self) -> Self {
        self.semantics.role = Some(plico_renderer::SemanticRole::MenuItem);
        self
    }

    pub(super) fn menu_check(mut self, checked: bool) -> Self {
        self.semantics.role = Some(SemanticRole::MenuItemCheckBox);
        self.semantics.checked = Some(checked);
        self
    }

    pub(super) fn track_menu_hover(mut self) -> Self {
        self.semantics.track_menu_hover = true;
        self
    }

    pub(super) fn menu_radio(mut self, selected: bool) -> Self {
        self.semantics.role = Some(SemanticRole::MenuItemRadio);
        self.semantics.checked = Some(selected);
        self
    }

    pub(super) fn submenu(mut self, open: bool) -> Self {
        self.semantics.submenu = true;
        self.menu_item()
            .popup(plico_renderer::SemanticPopup::Menu, open)
    }

    pub(super) fn toggle_state(mut self, pressed: bool) -> Self {
        self.semantics.pressed = Some(pressed);
        self
    }

    pub fn primary(mut self) -> Self {
        self.variant = ButtonVariant::Primary;
        self
    }

    pub fn ghost(mut self) -> Self {
        self.variant = ButtonVariant::Ghost;
        self
    }

    /// Space from the control's edge to the inside of the focus ring.
    pub fn focus_ring_offset(mut self, offset: f32) -> Self {
        self.focus_ring_offset = offset;
        self
    }

    pub fn focus_ring_color(mut self, color: Color) -> Self {
        self.focus_ring_color = color;
        self
    }

    pub fn text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    fn apply_toggle_group(&mut self, ui: &Ui<'_>) {
        let Some(group) = super::toggle_group::parent_group(ui) else {
            return;
        };
        self.style.disabled |= group.disabled;
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        self.style.padding = Edges::new(spacing * 1.5, spacing * 3., spacing * 1.5, spacing * 3.);
        self.style.radius = f32::from(metrics.radius);
        self.style.border_width = 0.;
        self.style.border_color = None;
        if self.variant == ButtonVariant::Standard {
            self.variant = ButtonVariant::Ghost;
        }
        if let Some(active) = self.semantics.pressed {
            self.style.background = active.then_some(if ui.theme().is_dark() {
                Color::ControlPressed
            } else {
                Color::Surface
            });
            self.style.hover_background = Some(Color::ControlHover);
            self.style.elevation = active.then_some(super::selection::selection_shadow(0.12));
        }
        if group.equal {
            self.style.width = crate::Length::Px(0.);
            self.style.min_width = crate::Length::Px(0.);
            self.style.grow = 1.;
            self.style.clip = true;
        }
    }

    /// Submit a standard label button.

    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        self.show_id(ui).1
    }

    pub fn show_id(mut self, ui: &mut Ui<'_>) -> (crate::NodeId, Response) {
        self.apply_toggle_group(ui);
        let m = ui.theme().metrics;
        if self.variant == ButtonVariant::Standard
            && ui.env::<super::toolbar::ToolbarButtons>().is_some()
        {
            self.variant = ButtonVariant::Ghost;
            if self.style.padding == Edges::all(0.) {
                let spacing = f32::from(m.spacing);
                self.style.padding =
                    Edges::new(spacing * 1.5, spacing * 2.5, spacing * 1.5, spacing * 2.5);
            }
        }
        self.font_size.get_or_insert(ui.label_style.font_size);
        if self.variant != ButtonVariant::Primary {
            self.text_color.get_or_insert(ui.label_style.color);
        }
        if self.style.radius == 0. {
            self.style.radius = f32::from(m.radius);
        }
        if self.style.padding == Edges::all(0.) {
            self.style.padding = Edges::new(6., 12., 6., 12.);
        }
        let tooltip = self.tooltip.take();
        let immediate = self.tooltip_immediate;
        let bounds = self.tooltip_bounds;
        let (id, mut resp) = ui.widget(self);
        finish_button(ui, id, &mut resp, tooltip.as_deref(), immediate, bounds);
        (id, resp)
    }

    /// Submit a custom-content button container (`button_base`).

    pub fn show_children<R>(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> InnerResponse<R> {
        self.show_children_id(ui, children).1
    }

    pub fn show_children_id<R>(
        mut self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> (crate::NodeId, InnerResponse<R>) {
        let mut labels = ui.label_style;
        labels.font_size = self.font_size.unwrap_or(labels.font_size);
        if self.variant == ButtonVariant::Primary {
            self.style.background.get_or_insert(Color::Accent);
            self.style
                .hover_background
                .get_or_insert(Color::AccentHover);
            self.style
                .pressed_background
                .get_or_insert(Color::AccentPressed);
            labels.color = Color::OnAccent;
        }
        labels.color = self.text_color.unwrap_or(labels.color);
        self.variant = ButtonVariant::CustomBase;
        self.apply_toggle_group(ui);
        let tooltip = self.tooltip.take();
        let immediate = self.tooltip_immediate;
        let bounds = self.tooltip_bounds;
        let (id, mut response, inner) =
            ui.container(self, |ui| ui.with_label_style(labels, children));
        finish_button(ui, id, &mut response, tooltip.as_deref(), immediate, bounds);
        (id, InnerResponse { inner, response })
    }
}

fn finish_button(
    ui: &mut Ui<'_>,
    id: crate::NodeId,
    response: &mut Response,
    tooltip: Option<&str>,
    immediate: bool,
    bounds: Option<kurbo::Rect>,
) {
    // The handler can change state already read by an earlier sibling.
    if response.clicked() {
        ui.request_rebuild();
    }
    if !response.enabled && ui.is_focused(id) {
        ui.tree.set_focus(None);
    }
    ui.tree.tooltips.set_surface(
        id,
        tooltip,
        immediate,
        bounds.map(crate::tooltip::TooltipPlacement::Fixed),
    );
    response.hovered = ui.is_hovered(id);
    response.focused = ui.is_focused(id);
}

impl WidgetSpec for Button<'_> {
    type Widget = ButtonWidget;
    type Response = Response;

    fn style_animation(&self) -> Option<plico::Animation> {
        self.style_animation
    }

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let s = self.label.into_owned();
        let cached_arc = Arc::from(s.as_str());
        let enabled = !self.style.disabled;
        (
            ButtonWidget {
                label: s,
                aria_label: self.aria_label.map(Cow::into_owned),
                aria_value: self.aria_value.map(Cow::into_owned),
                aria_shortcut: self.aria_shortcut.map(Cow::into_owned),
                icon_source: self.icon_source,
                icon_size: self.icon_size,
                variant: self.variant,
                style: self.style,
                font_size: self.font_size.unwrap_or(14.),
                text_color: self.text_color,
                focus_ring_offset: self.focus_ring_offset,
                focus_ring_color: self.focus_ring_color,
                weight: self.weight,
                pressed_inside: false,
                pending_click: None,
                armed_toggle_key: None,
                pending_secondary: false,
                semantics: self.semantics,
                cached_arc,
                cached_icon_rgb: 0,
                cached_icon: None,
                children_layout: None,
                glass_motion: self
                    .style
                    .material
                    .is_some_and(|glass| glass.enabled)
                    .then(Box::default),
                popup_morphing: false,
                horizontal_drag: self.semantics.track_horizontal_drag.then(Box::default),
                face_motion: (self.variant != ButtonVariant::CustomBase)
                    .then(|| Box::new(FaceMotion::default())),
            },
            Response {
                enabled,
                ..Response::default()
            },
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.semantics != self.semantics {
            widget.semantics = self.semantics;
            dirty |= DirtyFlags::ACCESS | DirtyFlags::PAINT;
        }
        if self.semantics.track_horizontal_drag && !self.style.disabled {
            widget.horizontal_drag.get_or_insert_with(Box::default);
        } else {
            widget.horizontal_drag = None;
        }
        widget.style.cursor = self.style.cursor;
        if widget.style.selected != self.style.selected {
            widget.style.selected = self.style.selected;
            dirty |= DirtyFlags::ACCESS;
        }
        if self.focus_ring_offset != widget.focus_ring_offset
            || self.focus_ring_color != widget.focus_ring_color
        {
            widget.focus_ring_offset = self.focus_ring_offset;
            widget.focus_ring_color = self.focus_ring_color;
            dirty |= DirtyFlags::PAINT;
        }
        if self.text_color != widget.text_color {
            widget.text_color = self.text_color;
            dirty |= DirtyFlags::PAINT;
        }
        let font_size = self.font_size.unwrap_or(14.);
        if widget.label.as_str() != self.label.as_ref() {
            widget.label.clear();
            widget.label.push_str(&self.label);
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.aria_shortcut.as_deref() != self.aria_shortcut.as_deref() {
            widget.aria_shortcut = self.aria_shortcut.map(Cow::into_owned);
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.aria_value.as_deref() != self.aria_value.as_deref() {
            widget.aria_value = self.aria_value.map(Cow::into_owned);
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.aria_label.as_deref() != self.aria_label.as_deref() {
            widget.aria_label = self.aria_label.map(Cow::into_owned);
        }
        if widget.icon_source != self.icon_source || widget.icon_size != self.icon_size {
            widget.icon_source = self.icon_source;
            widget.icon_size = self.icon_size;
            widget.cached_icon = None;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if widget.style != self.style {
            if self.style.material.is_some_and(|glass| glass.enabled) {
                widget.glass_motion.get_or_insert_with(Box::default);
            } else {
                widget.glass_motion = None;
            }
            if widget.style.clip != self.style.clip
                || widget.style.to_taffy_flex(crate::style::FlexDirection::Row)
                    != self.style.to_taffy_flex(crate::style::FlexDirection::Row)
            {
                dirty |= DirtyFlags::LAYOUT;
            }
            if widget.style.disabled != self.style.disabled {
                dirty |= DirtyFlags::ACCESS;
            }
            widget.style = self.style;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.variant != self.variant
            || widget.font_size != font_size
            || widget.weight != self.weight
        {
            if widget.variant != self.variant {
                widget.face_motion = (self.variant != ButtonVariant::CustomBase)
                    .then(|| Box::new(FaceMotion::default()));
            }
            widget.variant = self.variant;
            widget.font_size = font_size;
            widget.weight = self.weight;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        if self.style.disabled || self.semantics.pressed.is_none() {
            widget.armed_toggle_key = None;
        }
        let activation = widget.pending_click.take().filter(|_| !self.style.disabled);
        (
            dirty,
            Response {
                clicked: matches!(
                    activation,
                    Some(Activation::Pointer | Activation::Keyboard(_))
                ),
                secondary_clicked: std::mem::take(&mut widget.pending_secondary)
                    && widget.accepts_secondary_click(),
                keyboard_activation: match activation {
                    Some(Activation::Keyboard(focus)) => Some(focus),
                    _ => None,
                },
                choice_navigation: match activation {
                    Some(Activation::Navigate(intent)) => Some(intent),
                    _ => None,
                },
                enabled: !self.style.disabled,
                pressed: widget.pressed_inside && !self.style.disabled,
                ..Response::default()
            },
        )
    }
}

/// Declare a themed button.
#[inline]
pub fn button<'t>(label: impl Into<Cow<'t, str>>) -> Button<'t> {
    Button {
        key: None,
        label: label.into(),
        aria_label: None,
        aria_value: None,
        aria_shortcut: None,
        tooltip: None,
        tooltip_immediate: false,
        tooltip_bounds: None,
        semantics: ButtonSemantics {
            focus_visible_only: true,
            ..ButtonSemantics::default()
        },
        icon_source: None,
        icon_size: 15.,
        variant: ButtonVariant::Standard,
        style: BoxStyle::default(),
        style_animation: None,
        font_size: None,
        text_color: None,
        focus_ring_offset: 0.5,
        focus_ring_color: Color::Focus,
        weight: 500,
    }
}

/// Declare an unstyled button container (render children via `.show_children(ui, |ui| ...)`).
#[inline]
pub fn button_base<'t>(accessible_label: impl Into<Cow<'t, str>>) -> Button<'t> {
    Button {
        key: None,
        label: accessible_label.into(),
        aria_label: None,
        aria_value: None,
        aria_shortcut: None,
        tooltip: None,
        tooltip_immediate: false,
        tooltip_bounds: None,
        semantics: ButtonSemantics::default(),
        icon_source: None,
        icon_size: 15.,
        variant: ButtonVariant::CustomBase,
        style: BoxStyle::default(),
        style_animation: None,
        font_size: None,
        text_color: None,
        focus_ring_offset: 0.5,
        focus_ring_color: Color::Focus,
        weight: 500,
    }
}

/// An unstyled switch with custom content. Update the controlled value when clicked.
pub fn switch_base<'t>(accessible_label: impl Into<Cow<'t, str>>, checked: bool) -> Button<'t> {
    let mut base = button_base(accessible_label).shrink(0.);
    base.semantics.role = Some(SemanticRole::Switch);
    base.semantics.checked = Some(checked);
    base
}

/// An unstyled checkbox with custom content. Update the controlled value when clicked.
pub fn checkbox_base<'t>(accessible_label: impl Into<Cow<'t, str>>, checked: bool) -> Button<'t> {
    let mut base = button_base(accessible_label).shrink(0.);
    base.semantics.role = Some(SemanticRole::CheckBox);
    base.semantics.checked = Some(checked);
    base
}
