//! Scene-backed Liquid Glass controls composed on `plico-tree`.

use std::ops::RangeInclusive;

use plico::SvgAsset;
use plico_renderer::{PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent};

use crate::{
    AccessCx, Align, BoxConstraints, Color, DirtyFlags, Elevation, EventCx, EventResult, Justify,
    LayoutCx, Length, LiquidGlass, PaintCx, Position, Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection},
    widgets::{
        Flex, MenuItem, SelectOption, anchored_popover, box_, button as plain_button, button_base,
        checkbox, column, glass_surface, icon, menu, row, select as plain_select,
        slider as plain_slider, switch, tabs as plain_tabs, text,
    },
};

pub use plico::widgets::liquid::ActionState;

/// Glass card container.
pub fn card() -> Flex {
    column()
        .padding(20.)
        .gap(12.)
        .radius(24.)
        .material(LiquidGlass::regular())
}

/// Clear frosted card sampling the scene behind it.
#[track_caller]
pub fn frosted_card<R>(
    ui: &mut Ui<'_>,
    width: f32,
    height: f32,
    padding: f32,
    contents: impl FnOnce(&mut Ui<'_>) -> R,
) -> R {
    column()
        .width(width)
        .height(height)
        .position(Position::Relative)
        .radius(28.)
        .corner_smoothing(0.)
        .elevation(Elevation::FLOATING)
        .show(ui, |ui| {
            let _ = glass_surface(ui, LiquidGlass::regular(), 28., 0.);
            column()
                .size_full()
                .padding(padding)
                .justify(Justify::SpaceBetween)
                .show(ui, contents)
                .inner
        })
        .inner
}

/// Positioned glass lens surface.
#[track_caller]
pub fn lens(ui: &mut Ui<'_>, x: f32, y: f32, width: f32, height: f32) {
    let radius = (width.min(height) * 0.5).max(0.);
    box_()
        .absolute(x, y)
        .size(width, height)
        .radius(radius)
        .corner_smoothing(0.)
        .material(LiquidGlass::clear())
        .show(ui);
}

/// Standard pill glass button.
#[track_caller]
pub fn button(ui: &mut Ui<'_>, label: &str) -> bool {
    plain_button(label)
        .height(40.)
        .radius(20.)
        .material(LiquidGlass::regular())
        .show(ui)
        .clicked()
}

/// Large clear glass button with leading icon.
#[track_caller]
pub fn clear_button(ui: &mut Ui<'_>, label: &str, glyph: &SvgAsset) -> bool {
    button_base(label)
        .position(Position::Relative)
        .height(64.)
        .radius(32.)
        .padding_x(32.)
        .gap(10.)
        .align(Align::Center)
        .justify(Justify::Center)
        .material(LiquidGlass::clear())
        .show_children(ui, |ui| {
            icon(glyph)
                .size(20., 20.)
                .color(Color::Literal(0xffffff))
                .show(ui);
            text(label)
                .font_size(18.)
                .weight(600)
                .color(Color::Literal(0xffffff))
                .semantic_hidden()
                .show(ui);
        })
        .clicked()
}

/// Grouped glass button container.
pub fn button_group(vertical: bool) -> Flex {
    let base = if vertical { column() } else { row() };
    base.radius(20.)
        .padding(4.)
        .gap(4.)
        .align(Align::Center)
        .material(LiquidGlass::regular())
}

/// Item inside a [`button_group`].
#[track_caller]
pub fn group_item(ui: &mut Ui<'_>, label: &str) -> bool {
    button_base(label)
        .padding_x(12.)
        .padding_y(6.)
        .radius(16.)
        .hover_background(Color::ControlHover)
        .show_children(ui, |ui| {
            text(label)
                .font_size(14.)
                .weight(500)
                .semantic_hidden()
                .show(ui);
        })
        .clicked()
}

/// Hairline separator inside a [`button_group`].
#[track_caller]
pub fn group_separator(ui: &mut Ui<'_>, vertical: bool) {
    if vertical {
        box_()
            .width_full()
            .height(1.)
            .background(Color::Border)
            .show(ui);
    } else {
        box_()
            .width(1.)
            .height(18.)
            .background(Color::Border)
            .show(ui);
    }
}

/// Rounded glass status badge.
#[track_caller]
pub fn badge(ui: &mut Ui<'_>, label: &str, min_width: f32) {
    row()
        .min_width(min_width)
        .height(28.)
        .padding_x(12.)
        .radius(14.)
        .align(Align::Center)
        .justify(Justify::Center)
        .material(LiquidGlass::regular())
        .show(ui, |ui| {
            text(label).font_size(13.).weight(600).show(ui);
        });
}

/// Morphing glass action button with idle / working / success states.
#[track_caller]
pub fn action_button(ui: &mut Ui<'_>, label: &str, state: ActionState) -> bool {
    let display = match state {
        ActionState::Idle => label,
        ActionState::Pending => "Working…",
        ActionState::Success => "Done",
    };
    let bg = match state {
        ActionState::Success => Color::Accent,
        _ => Color::Panel,
    };
    let fg = match state {
        ActionState::Success => Color::OnAccent,
        _ => Color::Foreground,
    };
    button_base(label)
        .disabled(state == ActionState::Pending)
        .height(44.)
        .padding_x(24.)
        .radius(22.)
        .background(bg)
        .material(LiquidGlass::regular())
        .align(Align::Center)
        .justify(Justify::Center)
        .show_children(ui, |ui| {
            text(display)
                .font_size(15.)
                .weight(600)
                .color(fg)
                .semantic_hidden()
                .show(ui);
        })
        .clicked()
}

struct SlideToConfirmWidget {
    label: String,
    width: f32,
    disabled: bool,
    dragging: bool,
    drag_start_x: f64,
    progress: f32,
    confirmed: bool,
    taffy_layout: super::flex::TaffyLayout,
}

impl Widget for SlideToConfirmWidget {
    fn taffy_style(&self) -> taffy::Style {
        BoxStyle {
            width: Length::Px(self.width),
            height: Length::Px(48.),
            radius: 24.,
            align: Some(Align::Center),
            justify: Some(Justify::Center),
            material: Some(LiquidGlass::regular()),
            ..BoxStyle::default()
        }
        .to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.taffy_style();
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let style = BoxStyle {
            width: Length::Px(self.width),
            height: Length::Px(48.),
            radius: 24.,
            background: Some(Color::Control),
            border_width: 1.,
            border_color: Some(Color::Border),
            material: Some(LiquidGlass::regular()),
            ..BoxStyle::default()
        };
        cx.paint_box(scene, &style);
        cx.paint_children(scene);
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn interactive(&self) -> bool {
        !self.disabled
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if self.disabled {
            return EventResult::IGNORED;
        }
        match event {
            UiEvent::Pointer(ev) => match ev.phase {
                PointerPhase::Down if ev.button == Some(PointerButton::Primary) => {
                    cx.focus_self();
                    self.dragging = true;
                    self.drag_start_x = ev.position.x;
                    EventResult::HANDLED
                }
                PointerPhase::Move if self.dragging => {
                    let travel = (f64::from(self.width) - 48.).max(1.);
                    self.progress =
                        ((ev.position.x - self.drag_start_x) / travel).clamp(0., 1.) as f32;
                    EventResult {
                        handled: true,
                        request_paint: true,
                        ..EventResult::IGNORED
                    }
                }
                PointerPhase::Up | PointerPhase::Cancel if self.dragging => {
                    self.dragging = false;
                    if self.progress >= 0.85 {
                        self.confirmed = true;
                        self.progress = 0.;
                        EventResult::REBUILD
                    } else {
                        self.progress = 0.;
                        EventResult {
                            handled: true,
                            request_paint: true,
                            ..EventResult::IGNORED
                        }
                    }
                }
                _ => EventResult::IGNORED,
            },
            UiEvent::Key(ev)
                if cx.focused()
                    && ev.phase == plico_renderer::KeyPhase::Down
                    && matches!(ev.key.as_str(), "Enter" | " ") =>
            {
                self.confirmed = true;
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Button;
        node.label = Some(self.label.clone());
        node.disabled = self.disabled;
    }

    crate::impl_widget_any!();
}

struct SlideToConfirmSpec<'a> {
    label: &'a str,
    width: f32,
    disabled: bool,
}

impl WidgetSpec for SlideToConfirmSpec<'_> {
    type Widget = SlideToConfirmWidget;
    type Response = bool;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            SlideToConfirmWidget {
                label: self.label.to_owned(),
                width: self.width,
                disabled: self.disabled,
                dragging: false,
                drag_start_x: 0.,
                progress: 0.,
                confirmed: false,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            false,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label || widget.disabled != self.disabled {
            self.label.clone_into(&mut widget.label);
            widget.disabled = self.disabled;
            dirty |= DirtyFlags::ACCESS;
        }
        if (widget.width - self.width).abs() > f32::EPSILON {
            widget.width = self.width;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let confirmed = std::mem::take(&mut widget.confirmed);
        (dirty, confirmed)
    }
}

/// Drag-to-confirm glass pill control.
#[track_caller]
pub fn slide_to_confirm(ui: &mut Ui<'_>, label: &str, state: ActionState, width: f32) -> bool {
    let (_, confirmed, ()) = ui.container(
        SlideToConfirmSpec {
            label,
            width,
            disabled: state == ActionState::Pending,
        },
        |ui| {
            text(label)
                .font_size(14.)
                .weight(600)
                .color(Color::Muted)
                .semantic_hidden()
                .show(ui);
        },
    );
    confirmed
}

/// Glass segmented tab bar.
#[track_caller]
pub fn tabs(ui: &mut Ui<'_>, selected: &mut usize, labels: &[&str], _tab_width: f32) {
    let _ = plain_tabs(selected, labels).show(ui);
}

/// Glass dropdown menu wrapping [`menu`].
#[track_caller]
pub fn dropdown_menu<'a>(
    ui: &mut Ui<'_>,
    label: &'a str,
    open: &'a mut bool,
    items: &'a [MenuItem<'a, &'a str>],
) -> Option<&'a str> {
    menu(label, open).show(ui, items)
}

/// Glass popover wrapping [`anchored_popover`].
#[track_caller]
pub fn popover(ui: &mut Ui<'_>, label: &str, open: &mut bool, content: impl FnOnce(&mut Ui<'_>)) {
    anchored_popover(label, open).show(ui, content);
}

/// Glass select wrapping [`select`].
#[track_caller]
pub fn select<T: Clone + PartialEq + 'static>(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut T,
    options: &[SelectOption<'_, T>],
    width: f32,
) -> bool {
    plain_select(label, value, options).width(width).show(ui)
}

/// Glass switch row with title and muted description.
#[track_caller]
pub fn glass_switch_with_description(
    ui: &mut Ui<'_>,
    title: &str,
    description: &str,
    checked: &mut bool,
) {
    row()
        .width_full()
        .padding_x(12.)
        .padding_y(8.)
        .radius(12.)
        .gap(12.)
        .align(Align::Center)
        .material(LiquidGlass::regular())
        .show(ui, |ui| {
            column().grow(1.).gap(2.).show(ui, |ui| {
                text(title).font_size(14.).weight(600).show(ui);
                text(description)
                    .font_size(12.)
                    .color(Color::Muted)
                    .show(ui);
            });
            switch(title, checked).show(ui);
        });
}

/// Glass checkbox.
#[track_caller]
pub fn glass_checkbox(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    checkbox(label, checked).show(ui);
}

/// Circular glass checkbox.
#[track_caller]
pub fn glass_checkbox_circle(ui: &mut Ui<'_>, label: &str, checked: &mut bool) {
    checkbox(label, checked).show(ui);
}

/// Glass slider.
#[track_caller]
pub fn glass_slider(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    width: f32,
) {
    plain_slider(label, value, range)
        .step(step)
        .width(width)
        .show(ui);
}
