//! Mobile UI components for `plico-tree` following MyGO `ui/mobile/*` (MIT).

mod drawer;
mod list;
mod overlay;
mod pager;
mod sheet;
mod slide_panel;
mod spring;
mod swipe;
mod wheel;
mod zoom;

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use kurbo::{Circle, Rect as KurboRect};
use plico::{Align, Animation, Color, Easing, Justify, Position, SvgAsset};
use plico_renderer::{KeyPhase, SemanticNode, SemanticRole, UiEvent};
use taffy::{
    Dimension, Display as TaffyDisplay, LengthPercentageAuto, Position as TaffyPosition,
    Style as TaffyStyle,
};

pub use drawer::{DrawerOptions, drawer};
pub use list::{RowOptions, list_row, section};
pub use pager::{page_dots, page_view};
pub use plico::widgets::mobile::{BottomBarOptions, Destination, Look, TopBarOptions};
pub use sheet::{ActionSheetOptions, SheetAction, SheetOptions, action_sheet, sheet};
pub use swipe::{SwipeAction, SwipeOptions, SwipeSelection, SwipeState, swipe_row};
pub use wheel::{wheel, wheel_date_picker, wheel_time_picker};
pub use zoom::{ZoomOptions, ZoomState, zoomable};

use crate::style::{FlexDirection, resolve_color};
use crate::widgets::{BoundIcon, button_base, column, row, switch_base, text};
use crate::{
    AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Scene, Size, Ui,
    Widget, WidgetSpec,
};

#[derive(Clone, Copy)]
struct InheritedLook(Look);

#[derive(Clone)]
struct CloseModalFlag(Rc<Cell<bool>>);

/// Override the inherited mobile appearance for descendant mobile widgets.
pub fn with_look<R>(ui: &mut Ui<'_>, look: Look, content: impl FnOnce(&mut Ui<'_>) -> R) -> R {
    ui.provide(InheritedLook(look), content)
}

/// Request closing the enclosing mobile sheet or drawer modal.
pub fn close_modal(ui: &mut Ui<'_>) {
    if let Some(flag) = ui.env::<CloseModalFlag>() {
        flag.0.set(true);
    }
}

pub(crate) fn resolve_look(ui: &Ui<'_>, look: Look) -> Look {
    let resolved = match look {
        Look::Automatic => ui
            .env::<InheritedLook>()
            .map_or(Look::Automatic, |inherited| inherited.0),
        explicit => explicit,
    };
    match resolved {
        Look::Cupertino => Look::Cupertino,
        Look::Material => Look::Material,
        Look::Automatic => {
            if cfg!(any(target_os = "ios", target_os = "macos")) {
                Look::Cupertino
            } else {
                Look::Material
            }
        }
    }
}

pub(crate) fn is_cupertino(ui: &Ui<'_>, look: Look) -> bool {
    resolve_look(ui, look) == Look::Cupertino
}

/// Screen title with slots for navigation and actions at the two ends.
#[rustfmt::skip]
pub fn top_bar(
    ui: &mut Ui<'_>,
    title: &str,
    options: TopBarOptions,
    leading: impl FnOnce(&mut Ui<'_>),
    trailing: impl FnOnce(&mut Ui<'_>),
) {
    let apple = is_cupertino(ui, options.look);
    column().width_percent(100.).shrink(0.).background(options.background.unwrap_or(Color::Surface)).show(ui, |ui| {
        row().height(if apple { 44. } else { 56. }).align(Align::Center).padding_x(4.).gap(4.).show(ui, |ui| {
            row().align(Align::Center).show(ui, leading);
            row().grow(1.).width(0.).min_width(0.).align(Align::Center)
                .justify(if apple { Justify::Center } else { Justify::Start }).show(ui, |ui| {
                    if !options.large {
                        text(title).font_size(if apple { 17. } else { 22. }).weight(600).ellipsis(true)
                            .aria_heading(1).show(ui);
                    }
                });
            row().align(Align::Center).justify(Justify::End).show(ui, trailing);
        });
        if options.large {
            column().padding_x(16.).padding_bottom(8.).show(ui, |ui| {
                text(title).font_size(34.).weight(700).aria_heading(1).show(ui);
            });
        }
    });
}

/// Destination strip extending into the bottom safe area. Returns `true` on selection change.
#[inline]
pub fn bottom_bar(
    ui: &mut Ui<'_>,
    selected: &mut usize,
    destinations: &[Destination<'_>],
    options: BottomBarOptions<'_>,
) -> bool {
    // Keep the icon constructor at the caller so static text-only bars can
    // drop the SVG dependency. Dynamic destinations retain both paths.
    let bind = destinations
        .iter()
        .any(|item| item.icon.is_some())
        .then_some(BoundIcon::new as fn(&SvgAsset) -> BoundIcon);
    destination_strip(ui, selected, destinations, options, bind)
}

#[rustfmt::skip]
fn destination_strip(
    ui: &mut Ui<'_>,
    selected: &mut usize,
    destinations: &[Destination<'_>],
    options: BottomBarOptions<'_>,
    bind: Option<fn(&SvgAsset) -> BoundIcon>,
) -> bool {
    let bottom = ui.safe_area().bottom;
    if bottom > 120. || destinations.is_empty() {
        return false;
    }
    let count = destinations.len();
    if *selected >= count {
        *selected = count - 1;
    }
    let apple = is_cupertino(ui, options.look);
    let indicator_bg = ui.theme().blend(Color::Panel, Color::Accent, 0.18);
    let mut changed = false;

    let (owner, pending_nav) = ui.widget(BottomBarListSpec {
        label: options.label.map(str::to_owned),
        bottom,
        count,
        selected: *selected,
    });
    if let Some(next) = pending_nav
        && next < count
        && next != *selected
    {
        *selected = next;
        changed = true;
    }

    let current = *selected;
    ui.with_parent(owner, |ui| {
        for (index, item) in destinations.iter().enumerate() {
            let is_selected = index == current;
            let color = if is_selected { Color::Accent } else { Color::Muted };
            let indicator = !apple && is_selected;
            let resp = button_base(item.label).key(index).choice(SemanticRole::Tab).selected(is_selected).grow(1.)
                .width(0.).min_width(0.).height(if apple { 49. } else { 80. }).align(Align::Center)
                .justify(Justify::Center).show_children(ui, |ui| {
                column().align(Align::Center).justify(Justify::Center).gap(2.).show(ui, |ui| {
                    let holder = column().align(Align::Center).justify(Justify::Center)
                        .position(Position::Relative);
                    let holder = if indicator {
                        holder.width(56.).height(32.).radius(16.).background(indicator_bg)
                    } else {
                        holder.width(28.).height(24.)
                    };
                    holder.show(ui, |ui| {
                        if let (Some(asset), Some(bind)) = (item.icon, bind) {
                            bind(asset).show(ui, 24., color);
                        }
                        if !item.badge.is_empty() {
                            column().absolute(14., -2.).padding_x(4.).radius(8.).background(Color::Danger)
                                .show(ui, |ui| {
                                text(item.badge).font_size(10.).color(Color::Literal(0xffffff)).show(ui);
                            });
                        }
                    });
                    text(item.label).font_size(if apple { 10. } else { 12. }).color(color).show(ui);
                });
            }).response;
            if resp.clicked() && *selected != index {
                *selected = index;
                changed = true;
            }
            if let Some(nav) = resp.choice_navigation {
                let next = match nav {
                    crate::widgets::button::ChoiceNavigation::Right
                    | crate::widgets::button::ChoiceNavigation::Down => (index + 1) % count,
                    crate::widgets::button::ChoiceNavigation::Left
                    | crate::widgets::button::ChoiceNavigation::Up => (index + count - 1) % count,
                    crate::widgets::button::ChoiceNavigation::First => 0,
                    crate::widgets::button::ChoiceNavigation::Last => count - 1,
                };
                if *selected != next {
                    *selected = next;
                    changed = true;
                }
            }
        }
    });
    changed
}

struct BottomBarListSpec {
    label: Option<String>,
    bottom: f32,
    count: usize,
    selected: usize,
}

struct BottomBarListWidget {
    label: Option<String>,
    bottom: f32,
    count: usize,
    selected: usize,
    pending_nav: Option<usize>,
}

impl BottomBarListWidget {
    fn box_style(&self) -> crate::BoxStyle {
        crate::BoxStyle {
            width: crate::Length::Percent(100.),
            background: Some(Color::Panel),
            padding: plico::Edges {
                bottom: self.bottom,
                ..plico::Edges::all(0.)
            },
            margin: plico::Edges {
                bottom: plico::Length::Px(-self.bottom),
                ..plico::Edges::all(plico::Length::Px(0.))
            },
            ..crate::BoxStyle::default()
        }
    }
}

impl WidgetSpec for BottomBarListSpec {
    type Widget = BottomBarListWidget;
    type Response = Option<usize>;

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            BottomBarListWidget {
                label: self.label,
                bottom: self.bottom,
                count: self.count,
                selected: self.selected,
                pending_nav: None,
            },
            None,
        )
    }

    fn update(self, w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        dirty.update(&mut w.label, self.label, DirtyFlags::ACCESS);
        if (w.bottom - self.bottom).abs() > f32::EPSILON {
            w.bottom = self.bottom;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        w.count = self.count;
        w.selected = self.selected;
        (dirty, w.pending_nav.take())
    }
}

impl Widget for BottomBarListWidget {
    fn taffy_style(&self) -> TaffyStyle {
        self.box_style().to_taffy_flex(FlexDirection::Row)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let style = self.box_style().to_taffy_flex(FlexDirection::Row);
        cx.layout_children(style, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.box_style());
        cx.paint_children(scene);
    }

    crate::widget::capabilities!(wants_window_keys = true);

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Key(ev) = event else {
            return EventResult::IGNORED;
        };
        if ev.phase != KeyPhase::Down || !ev.modifiers.is_empty() || self.count == 0 {
            return EventResult::IGNORED;
        }
        let next = match ev.key.as_str() {
            "ArrowRight" => (self.selected + 1) % self.count,
            "ArrowLeft" => (self.selected + self.count - 1) % self.count,
            "Home" => 0,
            "End" => self.count - 1,
            _ => return EventResult::IGNORED,
        };
        self.pending_nav = Some(next);
        EventResult::REBUILD
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::TabList;
        node.label = self.label.clone();
    }
}

/// A 56-point floating action with platform-specific shape and touch feedback.
#[inline]
pub fn floating_button(ui: &mut Ui<'_>, label: &str, asset: Option<&SvgAsset>, look: Look) -> bool {
    floating_action(ui, label, asset.map(BoundIcon::new), look)
}

#[rustfmt::skip]
fn floating_action(ui: &mut Ui<'_>, label: &str, asset: Option<BoundIcon>, look: Look) -> bool {
    let apple = is_cupertino(ui, look);
    let radius = if apple { 28. } else { 16. };
    button_base(label).width(56.).height(56.).shrink(0.).radius(radius).clip(true).align(Align::Center)
        .justify(Justify::Center).background(Color::Accent).position(Position::Relative).show_children(ui, |ui| {
            if let Some(asset) = asset {
                asset.show(ui, 24., Color::OnAccent);
            }
            if !apple {
                ink(ui);
            }
        }).response.clicked()
}

#[derive(Clone, Copy, PartialEq)]
struct Ripple {
    origin: [f32; 2],
    start: Duration,
    release: Option<Duration>,
}

impl Ripple {
    fn sample(self, now: Duration, [w, h]: [f32; 2]) -> (f32, f32, bool) {
        let elapsed = now.saturating_sub(self.start).as_secs_f32();
        let t = (elapsed / 0.225).min(1.);
        let [x, y] = self.origin;
        let radius = x.max(w - x).hypot(y.max(h - y)) * (1. - (1. - t).powi(2));
        let alpha = self.release.map_or(1., |end| {
            (1. - now.saturating_sub(end).as_secs_f32() / 0.150).max(0.)
        });
        (
            radius,
            0.2 * alpha,
            alpha > 0. && (t < 1. || self.release.is_some()),
        )
    }
}

/// Draw Material ink feedback inside a pressable parent container.
pub fn ink(ui: &mut Ui<'_>) {
    ui.widget(InkSpec);
}

struct InkSpec;

struct InkWidget {
    ripple: Cell<Option<Ripple>>,
}

impl WidgetSpec for InkSpec {
    type Widget = InkWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            InkWidget {
                ripple: Cell::new(None),
            },
            (),
        )
    }

    fn update(self, _w: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        (DirtyFlags::empty(), ())
    }
}

impl Widget for InkWidget {
    crate::widget::capabilities!(observes_parent_press = true);

    fn taffy_style(&self) -> TaffyStyle {
        TaffyStyle {
            display: TaffyDisplay::Flex,
            position: TaffyPosition::Absolute,
            inset: taffy::Rect {
                left: LengthPercentageAuto::length(0.),
                right: LengthPercentageAuto::length(0.),
                top: LengthPercentageAuto::length(0.),
                bottom: LengthPercentageAuto::length(0.),
            },
            size: taffy::Size {
                width: Dimension::percent(1.),
                height: Dimension::percent(1.),
            },
            ..Default::default()
        }
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        constraints.max
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let parent_pressed = cx
            .tree
            .pod(cx.node_id)
            .parent
            .is_some_and(|parent| cx.tree.pressed == Some(parent));
        let now = cx.now();
        let rect = cx.rect();
        let size = [rect.width() as f32, rect.height() as f32];
        let mut ripple = self.ripple.get();
        if parent_pressed {
            if ripple.is_none_or(|r| r.release.is_some()) {
                let pod = cx.tree.pod(cx.node_id);
                let origin =
                    cx.tree
                        .pointer_position()
                        .map_or([size[0] * 0.5, size[1] * 0.5], |pointer| {
                            let local = pod.world_to_local(pointer);
                            [
                                (local.x as f32).clamp(0., size[0]),
                                (local.y as f32).clamp(0., size[1]),
                            ]
                        });
                ripple = Some(Ripple {
                    origin,
                    start: now,
                    release: None,
                });
            }
        } else if let Some(r) = &mut ripple {
            r.release.get_or_insert(now);
        }
        if let Some(r) = ripple {
            let (radius, opacity, animate) = r.sample(now, size);
            if opacity > 0. {
                let color =
                    resolve_color(cx.theme(), Color::Literal(0x808080)).multiply_alpha(opacity);
                scene.push_clip(&KurboRect::new(0., 0., rect.width(), rect.height()));
                scene.fill_shape(
                    color,
                    &Circle::new(
                        (f64::from(r.origin[0]), f64::from(r.origin[1])),
                        f64::from(radius),
                    ),
                );
                scene.pop_layer();
                if animate && !cx.display_preferences().reduce_motion {
                    cx.repaint_next_frame();
                }
            } else {
                ripple = None;
            }
        }
        self.ripple.set(ripple);
    }
}

/// Platform-sized switch with an animated track and thumb. Returns `true` on value change.
pub fn mobile_switch<'a>(
    label: &'a str,
    on: &'a mut bool,
    look: Look,
) -> impl crate::Component<Response = bool> + 'a {
    crate::component_view(move |ui| show_mobile_switch(ui, label, on, look))
}

#[rustfmt::skip]
fn show_mobile_switch(ui: &mut Ui<'_>, label: &str, on: &mut bool, look: Look) -> bool {
    let apple = is_cupertino(ui, look);
    let (width, height) = if apple { (51., 31.) } else { (52., 32.) };
    let progress = ui.animate_to(f32::from(*on), Animation::tween(Duration::from_millis(180), Easing::EaseOut));
    let active = if apple { Color::Literal(0x34c759) } else { Color::Accent };
    let background = ui.theme().blend(Color::Border, active, progress);
    let diameter = if apple { height - 4. } else { 16. + 8. * progress };
    let inset = (height - diameter) / 2.;
    let x = inset + progress * (width - height);

    let clicked = switch_base(label, *on).width(width).height(height).radius(height / 2.).background(background)
        .position(Position::Relative).show_children(ui, |ui| {
            column().absolute(x, inset).width(diameter).height(diameter).radius(diameter / 2.)
                .background(Color::Literal(0xffffff)).show(ui, |_| {});
        }).response.clicked();
    if clicked {
        *on = !*on;
        ui.request_animation_frame();
        true
    } else {
        false
    }
}
