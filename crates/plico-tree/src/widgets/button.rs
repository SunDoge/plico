//! Owned `button(...)` and `button_base(...)` builders with hover/press/focus/click
//! and keyboard activation (Enter / Space).

use crate::widget::prelude::*;

use plico::SvgAsset;

use super::control_label::{ControlLabel, Fit};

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
use super::panel_glass::GlassProgram;
use glass_motion::GlassMotion;

mod horizontal_drag;
pub(super) use horizontal_drag::DragPosition;
use horizontal_drag::HorizontalDrag;

// Only Button::icon binds the SVG parser. Referencing it from paint would
// retain the entire decoder stack even in text-only applications.
type ResolveIcon = fn(
    &super::svg::RetainedSvg,
    &mut plico_renderer::svg::SvgCache,
    &str,
    Option<u32>,
) -> Option<plico_renderer::svg::SvgImage>;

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
    paragraph: ControlLabel,
    resolve_icon: Option<ResolveIcon>,
    icon: super::svg::RetainedSvg,
    face_motion: Option<Box<FaceMotion>>,
    glass_motion: Option<Box<GlassMotion>>,
    pub(super) popup_morphing: bool,
    horizontal_drag: Option<Box<HorizontalDrag>>,
}

impl ButtonWidget {
    fn handle_key(&mut self, ev: &plico::KeyEvent) -> EventResult {
        if self.semantics.pressed.is_some()
            && let Some(key) = ToggleKey::from_key(&ev.key)
        {
            // Toggle buttons activate on the matching release, never on repeat.
            if ev.phase == KeyPhase::Down {
                if !ev.repeat && !ev.synthetic {
                    self.armed_toggle_key = Some(key);
                }
                return EventResult::HANDLED;
            }
            if self.armed_toggle_key != Some(key) {
                return EventResult::IGNORED;
            }
            self.armed_toggle_key = None;
            return if ev.synthetic {
                EventResult::HANDLED
            } else {
                self.activate()
            };
        }
        if ev.phase != KeyPhase::Down {
            return EventResult::IGNORED;
        }
        if let Some(intent) = self.semantics.navigate(ev) {
            self.pending_click = Some(Activation::Navigate(intent));
            return EventResult::REBUILD;
        }
        if ev.repeat && self.semantics.suppress_repeat() {
            return EventResult::IGNORED;
        }
        if ev.is_activation_key() || self.semantics.menu_keys() && ev.key == "ArrowDown" {
            return self.activate();
        }
        if self.semantics.menu_keys() && ev.key == "ArrowUp" {
            self.pending_click = Some(Activation::Keyboard(plico::MenuKeyboardFocus::Last));
            return EventResult::REBUILD;
        }
        EventResult::IGNORED
    }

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

    fn label_layout(
        &self,
        text: &mut plico_renderer::TextContext,
        color: [u8; 4],
        fit: Fit,
    ) -> plico_renderer::text::ShapedParagraph {
        self.paragraph
            .resolve(text, &self.label, self.font_size, self.weight, color, fit)
    }

    fn icon_gap(&self, icon: f32) -> f32 {
        if icon > 0. {
            self.style.gap.max(0.)
        } else {
            0.
        }
    }

    pub(super) fn paint_label(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let fg = self.foreground();
        let rect = cx.rect();
        let icon = self.icon_source.and_then(|source| {
            let color = cx.theme().resolve(fg);
            (self.resolve_icon?)(&self.icon, &mut cx.tree.svg_cache, source, Some(color))
        });
        let icon_width = if icon.is_some() { self.icon_size } else { 0. };
        let icon_w = f64::from(icon_width);
        let icon_gap = f64::from(self.icon_gap(icon_width));
        let text_layout = (!self.label.is_empty()).then(|| {
            let rgba = cx.theme().resolve_rgba(fg).to_be_bytes();
            let available = (rect.width()
                - icon_w
                - icon_gap
                - f64::from(self.style.padding.left + self.style.padding.right))
            .max(0.);
            self.label_layout(cx.text(), rgba, Fit::Ellipsis(available as f32))
        });
        let text_w = text_layout.as_ref().map_or(0., |l| f64::from(l.width()));
        let gap = if text_w > 0. { icon_gap } else { 0. };
        let total = icon_w + gap + text_w;
        let mut cursor_x = rect.x0 + ((rect.width() - total).max(0.) * 0.5);
        if let Some(img) = icon {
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
            let y_off = layout.center_offset(rect.height() as f32);
            layout.draw(
                cx.text(),
                scene,
                Affine::translate((cursor_x, rect.y0 + y_off)),
            );
        }
    }

    pub(crate) fn is_select_option(&self) -> bool {
        self.semantics.role == Some(SemanticRole::Option)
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
}

impl Widget for ButtonWidget {
    fn animated_box_style(&mut self) -> Option<&mut BoxStyle> {
        Some(&mut self.style)
    }

    crate::widget::impl_taffy_box_style!(Row);

    fn hover_changed(&mut self, _: bool) -> bool {
        self.is_select_option() || self.semantics.track_menu_hover || self.semantics.track_hover
    }

    fn rebuild_on_focus(&self) -> bool {
        self.semantics.track_focus
    }

    fn focusable(&self) -> bool {
        !self.style.disabled && !self.is_select_option() && !self.semantics.keep_focus
    }

    fn focus_on_pointer(&self) -> bool {
        self.focusable() && !self.semantics.keep_pointer_focus
    }

    fn retains_focus_on_pointer(&self, _: Rect, _: kurbo::Point) -> bool {
        self.semantics.keep_pointer_focus || self.semantics.keep_focus || self.is_select_option()
    }

    fn interactive(&self) -> bool {
        !self.style.disabled
    }

    fn tab_stop(&self) -> bool {
        self.semantics
            .group_tab_stop
            .unwrap_or_else(|| !self.semantics.is_choice() || self.style.selected)
    }

    fn pointer_cursor(&self) -> Option<CursorStyle> {
        (!self.style.disabled).then(|| self.style.cursor.unwrap_or(CursorStyle::Pointer))
    }

    fn captured_cursor(&self) -> Option<CursorStyle> {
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
            return cx.layout_children(self.taffy_style(), constraints);
        }

        let fg = self.foreground();
        let icon_w = if self.icon_source.is_some() {
            self.icon_size
        } else {
            0.
        };
        let (text_w, text_h) = if self.label.is_empty() {
            (0., 0.)
        } else {
            let rgba = cx.theme().resolve_rgba(fg).to_be_bytes();
            let layout = self.label_layout(cx.text(), rgba, Fit::Natural);
            (layout.width().ceil(), layout.height().ceil())
        };
        let gap = if text_w > 0. {
            self.icon_gap(icon_w)
        } else {
            0.
        };
        let fallback_w = icon_w + gap + text_w + self.style.padding.left + self.style.padding.right;
        let min_h = match self.style.min_height {
            Length::Px(v) => v,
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
                let theme = cx.theme();
                if theme.metrics.desktop_chrome
                    && style.material.is_none()
                    && style.background.is_none()
                {
                    style.background = Some(if theme.is_dark() {
                        theme.blend(Color::Panel, Color::Foreground, 0.22)
                    } else {
                        Color::Panel
                    });
                    if !cx.pressed() {
                        style
                            .elevation
                            .get_or_insert_with(|| super::selection::selection_shadow(0.12));
                    }
                }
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

        let rest = cx.rect;
        if let Some(motion) = &self.face_motion
            && style.material.is_none()
        {
            motion.apply(cx, &mut style);
            if self.semantics.press_feedback && self.semantics.popup.is_none() {
                let offset = motion.press_offset(cx, style.disabled);
                cx.rect = rest + kurbo::Vec2::new(0., offset);
            }
        }
        let dimmed = style.disabled && self.variant != ButtonVariant::CustomBase;
        scene.fade(if dimmed { 0.45 } else { 1. }, None, |scene| {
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

            let ring_visible =
                cx.focus_visible() && !style.disabled && !self.semantics.track_menu_hover;
            let ring_opacity = self
                .face_motion
                .as_ref()
                .map_or(f32::from(ring_visible), |motion| {
                    motion.focus_opacity(cx, ring_visible, style.disabled)
                });
            if ring_opacity > 0. {
                cx.paint_focus_ring(
                    scene,
                    &style,
                    self.focus_ring_offset,
                    self.focus_ring_color,
                    ring_opacity,
                );
            }

            if self.variant == ButtonVariant::CustomBase {
                cx.paint_box_children(scene, &style);
            } else {
                self.paint_label(cx, scene);
            }
            cx.rect = rest;
        });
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
        DirtyFlags::PAINT.only_if(!focused && self.armed_toggle_key.take().is_some())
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
                    EventResult::REPAINT.with_rebuild(self.semantics.track_press)
                }
                PointerPhase::Move if self.pressed_inside => EventResult::REBUILD.only_if(
                    self.horizontal_drag
                        .as_mut()
                        .is_some_and(|drag| drag.sample(cx, ev)),
                ),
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
                    let inside = cx.rect().contains(ev.position);
                    if inside {
                        self.pending_click = Some(Activation::Pointer);
                        EventResult::REBUILD
                    } else {
                        EventResult::REPAINT.with_rebuild(self.semantics.track_press)
                    }
                }
                PointerPhase::Cancel => {
                    self.pressed_inside = false;
                    let dragging = self
                        .horizontal_drag
                        .as_mut()
                        .is_some_and(|drag| drag.clear());
                    EventResult::BUBBLE_PAINT.with_rebuild(self.semantics.track_press || dragging)
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev) if cx.focused() => self.handle_key(ev),
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.semantics.role.unwrap_or(SemanticRole::Button);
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
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ButtonSemantics {
    keep_focus: bool,
    keep_pointer_focus: bool,
    group_tab_stop: Option<bool>,
    checked: Option<bool>,
    pressed: Option<bool>,
    submenu: bool,
    disclosure: Option<bool>,
    aria_expanded: Option<bool>,
    current_page: bool,
    navigation_selection: bool,
    accordion_header: bool,
    track_menu_hover: bool,
    track_hover: bool,
    track_focus: bool,
    track_press: bool,
    press_feedback: bool,
    track_horizontal_drag: bool,
    secondary_clicks: bool,
    role: Option<SemanticRole>,
    popup: Option<(plico_renderer::SemanticPopup, bool)>,
    option_set: Option<(usize, usize)>,
}

impl ButtonSemantics {
    fn suppress_repeat(&self) -> bool {
        self.popup.is_some()
            || self.disclosure.is_some()
            || matches!(
                self.role,
                Some(SemanticRole::Switch | SemanticRole::CheckBox)
            )
    }

    fn navigate(&self, ev: &plico::KeyEvent) -> Option<ChoiceNavigation> {
        use ChoiceNavigation::{Down, Left, Right};
        let intent = ChoiceNavigation::from_key(&ev.key)?;
        let horizontal = matches!(intent, Left | Right);
        let group = self.group_tab_stop.is_some() && !ev.repeat;
        let allowed = if ev.modifiers.is_empty() {
            self.is_choice()
                || if horizontal {
                    group
                } else {
                    self.accordion_header
                }
        } else {
            group && ev.modifiers == Modifiers::ALT && intent == Down && !self.menu_keys()
        };
        allowed.then_some(intent)
    }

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

#[derive(Default)]
struct ButtonTip<'a> {
    message: Option<Cow<'a, str>>,
    immediate: bool,
    bounds: Option<Rect>,
}

/// Owned button builder.
#[must_use = "call .show(ui) to render"]
#[derive(plico::Defaults)]
#[required(label, variant)]
pub struct Button<'t> {
    key: Option<Key>,
    label: Cow<'t, str>,
    aria_label: Option<Cow<'t, str>>,
    aria_value: Option<Cow<'t, str>>,
    aria_shortcut: Option<Cow<'t, str>>,
    tooltip: ButtonTip<'t>,
    semantics: ButtonSemantics,
    icon: Option<(&'static str, ResolveIcon)>,
    #[initial(15.)]
    icon_size: f32,
    variant: ButtonVariant,
    explicit: crate::style::ExplicitStyle,
    style: BoxStyle,
    glass_program: Option<GlassProgram>,
    style_animation: Option<plico::Animation>,
    font_size: Option<f32>,
    text_color: Option<Color>,
    #[initial(0.5)]
    focus_ring_offset: f32,
    #[initial(Color::Focus)]
    focus_ring_color: Color,
    #[initial(500)]
    weight: u16,
}

impl<'t> Button<'t> {
    fn animates_face(&self) -> bool {
        self.variant != ButtonVariant::CustomBase || self.semantics.press_feedback
    }

    /// Animate compatible layout lengths, padding, gap, and surface paint.
    /// Frames are sampled by the host and run layout only when geometry changes.
    pub fn animate_style(mut self, animation: plico::Animation) -> Self {
        self.style_animation = Some(crate::style::style_animation(animation));
        self
    }

    impl_box_style_methods!(style, glass_program; explicit);

    plico::builder_setters! {
        cursor(cursor: CursorStyle) => style.cursor = Some(cursor);
        key(key: impl Hash) => key = Some(Key::of(key));
        icon(asset: &SvgAsset) => icon = Some((asset.source(), super::svg::RetainedSvg::resolve));
        icon_size(size: f32);
        /// Expose the expanded state of content associated with this control.
        aria_expanded(expanded: bool) => semantics.aria_expanded = Some(expanded);
        aria_label(label: impl Into<Cow<'t, str>>) => aria_label = Some(label.into());
        /// Publish a distinct click when the secondary pointer button is released on this button.
        secondary_clicks() => semantics.secondary_clicks = true;
        /// Activate with the pointer without taking focus from an editor.
        keep_pointer_focus() => semantics.keep_pointer_focus = true;
        /// Preserve existing keyboard focus and skip this pointer-only control during Tab navigation.
        keep_focus() => semantics.keep_focus = true;
        /// Expose the pressed state of a toggle to assistive technology.
        toggle_state(pressed: bool) => semantics.pressed = Some(pressed);
    }

    plico::builder_setters! {
        pub(super) {
            aria_shortcut(value: impl Into<Cow<'t, str>>) => aria_shortcut = Some(value.into());
            aria_value(value: impl Into<Cow<'t, str>>) => aria_value = Some(value.into());
            popup(role: plico_renderer::SemanticPopup, expanded: bool) => semantics.popup = Some((role, expanded));
            choice(role: SemanticRole) => semantics.role = Some(role);
            navigation_selection() => semantics.navigation_selection = true;
            current_page(current: bool) => semantics.current_page = current;
            split_segment(tab_stop: bool) => semantics.group_tab_stop = Some(tab_stop);
            menu_item() => semantics.role = Some(SemanticRole::MenuItem);
            track_menu_hover() => semantics.track_menu_hover = true;
        }
    }

    plico::builder_setters! {
        /// Request a declaration when the pointer enters or leaves this button.
        track_hover() => semantics.track_hover = true;
        /// Request a declaration when this button gains or loses focus.
        track_focus() => semantics.track_focus = true;
        /// Request declaration on pointer press and release for custom content feedback.
        track_press() => semantics.track_press = true;
        /// Animate the face and lower it one logical pixel while pressed.
        /// Popup triggers keep the anchored face still. Hit targets never move.
        press_feedback() => semantics.press_feedback = true;
    }

    pub(super) fn track_horizontal_drag(mut self) -> Self {
        self.semantics.track_press = true;
        self.semantics.track_horizontal_drag = true;
        self
    }

    /// Attach a delayed, accessible tooltip to this button.
    pub fn tooltip(mut self, message: impl Into<Cow<'t, str>>) -> Self {
        self.tooltip = ButtonTip {
            message: Some(message.into()),
            ..Default::default()
        };
        self
    }

    /// Attach an immediate (zero-delay) accessible tooltip to this button.
    pub fn tooltip_immediate(mut self, message: impl Into<Cow<'t, str>>) -> Self {
        self = self.tooltip(message);
        self.tooltip.immediate = true;
        self
    }

    /// Use the standard tooltip interaction and accessibility with caller-drawn
    /// content. The bounds are relative to the top-left of the laid-out button.
    /// Use [`Ui::tooltip_open`] to drive the contents and [`Ui::tooltip_layer`] to draw them.
    pub fn custom_tooltip(mut self, message: impl Into<Cow<'t, str>>, bounds: Rect) -> Self {
        self = self.tooltip_immediate(message);
        self.tooltip.bounds =
            (bounds.is_finite() && bounds.width() > 0. && bounds.height() > 0.).then_some(bounds);
        self
    }

    pub(super) fn disclosure(mut self, open: bool, in_accordion: bool) -> Self {
        self.semantics.disclosure = Some(open);
        self.semantics.accordion_header = in_accordion;
        self
    }

    pub(super) fn is_disabled(&self) -> bool {
        self.style.disabled
    }

    pub(super) fn select_option(mut self, index: usize, count: usize) -> Self {
        self.semantics.role = Some(SemanticRole::Option);
        self.semantics.option_set = Some((index + 1, count));
        self
    }

    pub(super) fn command_option(mut self, index: usize, count: usize, selected: bool) -> Self {
        self.semantics.checked = Some(selected);
        self.select_option(index, count)
            .selected(selected)
            .keep_focus()
    }

    pub(super) fn menu_check(mut self, checked: bool) -> Self {
        self.semantics.role = Some(SemanticRole::MenuItemCheckBox);
        self.semantics.checked = Some(checked);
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

    plico::builder_setters! {
        primary() => variant = ButtonVariant::Primary;
        ghost() => variant = ButtonVariant::Ghost;
        /// Space from the control's edge to the inside of the focus ring.
        focus_ring_offset(offset: f32);
        focus_ring_color(color: Color);
        text_color(color: Color) => text_color = Some(color);
        font_size(size: f32) => font_size = Some(size);
        weight(weight: u16);
    }

    fn apply_toggle_group(&mut self, ui: &Ui<'_>) -> bool {
        let Some(group) = super::toggle_group::parent_group(ui) else {
            return false;
        };
        self.style.disabled |= group.disabled;
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        self.explicit.resolve(
            &mut self.style,
            f32::from(metrics.radius),
            Edges::from([spacing * 1.5, spacing * 3.]),
        );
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
            self.style.width = Length::Px(0.);
            self.style.min_width = Length::Px(0.);
            self.style.grow = 1.;
            self.style.clip = true;
        }
        true
    }

    /// Submit a standard label button.
    pub fn show(self, ui: &mut Ui<'_>) -> Response {
        self.show_id(ui).1
    }

    pub fn show_id(mut self, ui: &mut Ui<'_>) -> (NodeId, Response) {
        let m = ui.theme().metrics;
        if !self.apply_toggle_group(ui) {
            let padding = if self.variant == ButtonVariant::Standard
                && ui.env::<super::toolbar::ToolbarButtons>().is_some()
            {
                self.variant = ButtonVariant::Ghost;
                let spacing = f32::from(m.spacing);
                [m.control_inset(spacing * 1.5), spacing * 2.5]
            } else {
                [m.control_inset(6.), 12.]
            };
            self.explicit
                .resolve(&mut self.style, f32::from(m.radius), Edges::from(padding));
        }
        if self.icon.is_some() && !self.explicit.gap {
            self.style.gap = 6.;
        }
        self.font_size.get_or_insert(ui.label_style.font_size);
        if self.variant != ButtonVariant::Primary {
            self.text_color.get_or_insert(ui.label_style.color);
        }
        let tooltip = std::mem::take(&mut self.tooltip);
        let (id, mut resp) = ui.widget(self);
        finish_button(ui, id, &mut resp, tooltip);
        (id, resp)
    }

    child_component!(show_children => InnerResponse<C::Response>);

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
    ) -> (NodeId, InnerResponse<R>) {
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
        let tooltip = std::mem::take(&mut self.tooltip);
        let (id, mut response, inner) =
            ui.container(self, |ui| ui.with_label_style(labels, children));
        finish_button(ui, id, &mut response, tooltip);
        (id, InnerResponse { inner, response })
    }
}

leaf_component!(Button<'_> => Response);

fn finish_button(ui: &mut Ui<'_>, id: NodeId, response: &mut Response, tooltip: ButtonTip<'_>) {
    // The handler can change state already read by an earlier sibling.
    ui.request_rebuild_if(response.clicked());
    if !response.enabled && ui.is_focused(id) {
        ui.tree.set_focus(None);
    }
    ui.tree.tooltips.set_surface(
        id,
        tooltip.message.as_deref(),
        tooltip.immediate,
        tooltip.bounds.map(crate::tooltip::TooltipPlacement::Fixed),
    );
    response.sync_interaction(ui, id);
}

impl WidgetSpec for Button<'_> {
    crate::widget::keyed_spec!(ButtonWidget => Response);

    fn style_animation(&self) -> Option<plico::Animation> {
        self.style_animation
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        let (icon_source, resolve_icon) = self.icon.unzip();
        let face_motion = self.animates_face().then(Box::default);
        let enabled = !self.style.disabled;
        (
            ButtonWidget {
                label: self.label.into_owned(),
                aria_label: self.aria_label.map(Cow::into_owned),
                aria_value: self.aria_value.map(Cow::into_owned),
                aria_shortcut: self.aria_shortcut.map(Cow::into_owned),
                icon_source,
                resolve_icon,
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
                paragraph: ControlLabel::default(),
                icon: Default::default(),
                glass_motion: self.glass_program.map(GlassMotion::new),
                popup_morphing: false,
                horizontal_drag: self.semantics.track_horizontal_drag.then(Box::default),
                face_motion,
            },
            Response::idle(enabled),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let animate = self.animates_face();
        let mut dirty = update_fields!(widget, self, PAINT_ACCESS => semantics);
        if self.semantics.track_horizontal_drag && !self.style.disabled {
            widget.horizontal_drag.get_or_insert_with(Box::default);
        } else {
            widget.horizontal_drag = None;
        }
        widget.style.cursor = self.style.cursor;
        dirty |=
            update_fields!(widget, self, PAINT => focus_ring_offset, focus_ring_color, text_color);
        if widget.style.selected != self.style.selected {
            widget.style.selected = self.style.selected;
            dirty |= DirtyFlags::ACCESS;
        }
        let font_size = self.font_size.unwrap_or(14.);
        if dirty.update_text(&mut widget.label, self.label, DirtyFlags::LAYOUT_PAINT) {
            widget.paragraph = ControlLabel::default();
        }
        for (current, next) in [
            (&mut widget.aria_label, self.aria_label),
            (&mut widget.aria_value, self.aria_value),
            (&mut widget.aria_shortcut, self.aria_shortcut),
        ] {
            if current.as_deref() != next.as_deref() {
                *current = next.map(Cow::into_owned);
                dirty |= DirtyFlags::ACCESS;
            }
        }
        let (icon_source, resolve_icon) = self.icon.unzip();
        if dirty.update(
            &mut widget.icon_source,
            icon_source,
            DirtyFlags::LAYOUT_PAINT,
        ) {
            widget.icon = Default::default();
            widget.resolve_icon = resolve_icon;
        }
        dirty |= update_fields!(widget, self, LAYOUT_PAINT => icon_size, variant, weight);
        dirty.update(&mut widget.font_size, font_size, DirtyFlags::LAYOUT_PAINT);
        if widget.style != self.style {
            if let Some(program) = self.glass_program {
                widget
                    .glass_motion
                    .get_or_insert_with(|| GlassMotion::new(program));
            } else {
                widget.glass_motion = None;
            }
            dirty |= widget.style.update(self.style);
        }
        if animate != widget.face_motion.is_some() {
            widget.face_motion = animate.then(Box::default);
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
    Button::with_defaults(label.into(), ButtonVariant::Standard)
}

/// Declare an unstyled button container (render children via `.show_children(ui, |ui| ...)`).
#[inline]
pub fn button_base<'t>(accessible_label: impl Into<Cow<'t, str>>) -> Button<'t> {
    Button::with_defaults(accessible_label.into(), ButtonVariant::CustomBase)
}

/// An unstyled switch with custom content. Update the controlled value when clicked.
pub fn switch_base<'t>(accessible_label: impl Into<Cow<'t, str>>, checked: bool) -> Button<'t> {
    toggle_base(accessible_label.into(), checked, SemanticRole::Switch)
}

/// An unstyled checkbox with custom content. Update the controlled value when clicked.
pub fn checkbox_base<'t>(accessible_label: impl Into<Cow<'t, str>>, checked: bool) -> Button<'t> {
    toggle_base(accessible_label.into(), checked, SemanticRole::CheckBox)
}

fn toggle_base(label: Cow<'_, str>, checked: bool, role: SemanticRole) -> Button<'_> {
    let mut base = button_base(label).shrink(0.);
    base.semantics.role = Some(role);
    base.semantics.checked = Some(checked);
    base
}
