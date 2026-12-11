//! Disclosure and accordion controls following MyGO ui/collapsible.go at e577a4d7 (MIT).

mod panel;

use std::{cell::RefCell, rc::Rc, time::Duration};

use kurbo::{BezPath, Vec2};
use plico::{Animation, Direction, Easing, ValueChannel, drawing::Drawing};

use crate::{Align, Color, NodeId, Ui};

use super::{CanvasFrame, button::ChoiceNavigation, button_base, canvas, column, divider, text};
use panel::Panel;

#[derive(Clone, Default)]
struct Headers(Rc<RefCell<HeaderOrder>>, Option<f32>);

#[derive(Default)]
struct HeaderOrder {
    entries: Vec<(NodeId, bool)>,
    pending: Option<(NodeId, ChoiceNavigation)>,
}

impl HeaderOrder {
    fn destination(&self) -> Option<NodeId> {
        let (id, navigation) = self.pending?;
        let at = self.entries.iter().position(|&(entry, _)| entry == id)?;
        let enabled = |(entry, enabled): (NodeId, bool)| enabled.then_some(entry);
        match navigation {
            ChoiceNavigation::Up => self.entries[..at].iter().rev().copied().find_map(enabled),
            ChoiceNavigation::Down => self.entries[at + 1..].iter().copied().find_map(enabled),
            ChoiceNavigation::First => self.entries.iter().copied().find_map(enabled),
            ChoiceNavigation::Last => self.entries.iter().rev().copied().find_map(enabled),
            ChoiceNavigation::Left | ChoiceNavigation::Right => None,
        }
    }
}

#[must_use = "call .show(ui, |ui| ...) to render"]
pub struct Accordion {
    plain_row_height: Option<f32>,
}

pub fn accordion() -> Accordion {
    Accordion {
        plain_row_height: None,
    }
}

impl Accordion {
    /// Remove the surrounding frame and separators, giving each trigger a
    /// minimum height. Keyboard navigation is shared with a framed accordion.
    pub fn plain_rows(mut self, min_height: f32) -> Self {
        self.plain_row_height = Some(if min_height.is_finite() {
            min_height.max(0.)
        } else {
            0.
        });
        self
    }

    /// Header navigation stays within this accordion. Tab can enter open panels.
    #[rustfmt::skip]
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        ui.local(Headers::default, |headers, ui| {
            {
                let mut order = headers.0.borrow_mut();
                order.entries.clear();
                order.pending = None;
            }
            let radius = f32::from(ui.theme().metrics.radius);
            let plain = self.plain_row_height;
            let value = column().width_full().shrink(0.).clip(true)
                .border(if plain.is_some() { 0. } else { 1. }, Color::Border).radius(radius)
                .show(ui, |ui| ui.provide(Headers(headers.0.clone(), plain), body)).inner;
            if let Some(id) = headers.0.borrow().destination() {
                ui.set_focus(id);
            }
            value
        })
    }
}

#[must_use = "call .show(ui, |ui| ...) to render"]
pub struct Disclosure<'a> {
    label: &'a str,
    open: &'a mut bool,
    section: bool,
    disabled: bool,
    pose: Option<DisclosurePose>,
    label_size: Option<f32>,
}

/// An externally sampled disclosure frame. Extent controls layout and the
/// chevron. Opacity controls only the panel content.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DisclosurePose {
    pub extent: f32,
    pub opacity: f32,
}

/// Show a clipped disclosure body below an application-supplied header.
/// Children keep their natural size during the animation. Closed panels
/// paint their departing contents without receiving input.
pub fn disclosure_panel<R>(
    ui: &mut Ui<'_>,
    open: bool,
    pose: DisclosurePose,
    body: impl FnOnce(&mut Ui<'_>) -> R,
) -> Option<R> {
    let extent = if ui.display_preferences().reduce_motion {
        f32::from(open)
    } else if pose.extent.is_finite() {
        pose.extent.clamp(0., 1.)
    } else {
        f32::from(open)
    };
    if !open && extent <= 0. {
        return None;
    }
    let opacity = if pose.opacity.is_finite() {
        pose.opacity.clamp(0., 1.)
    } else {
        1.
    };
    let (_, (), result) = ui.container(
        Panel {
            progress: extent,
            opacity,
            open,
        },
        |ui| column().width_full().show(ui, body).inner,
    );
    open.then_some(result)
}

pub fn collapsible<'a>(label: &'a str, open: &'a mut bool) -> Disclosure<'a> {
    Disclosure {
        label,
        open,
        section: false,
        disabled: false,
        pose: None,
        label_size: None,
    }
}

pub fn accordion_item<'a>(label: &'a str, open: &'a mut bool) -> Disclosure<'a> {
    Disclosure {
        section: true,
        ..collapsible(label, open)
    }
}

struct DisclosureState {
    progress: ValueChannel,
    panel: Option<NodeId>,
}

impl Disclosure<'_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Use a shared timeline pose instead of starting this item's own motion.
    /// The open binding still controls input and accessibility.
    pub fn at_pose(mut self, pose: DisclosurePose) -> Self {
        self.pose =
            (pose.extent.is_finite() && pose.opacity.is_finite()).then_some(DisclosurePose {
                extent: pose.extent.clamp(0., 1.),
                opacity: pose.opacity.clamp(0., 1.),
            });
        self
    }

    pub fn label_size(mut self, size: f32) -> Self {
        self.label_size = (size.is_finite() && size > 0.).then_some(size);
        self
    }

    /// Returns the panel's result when open. Content stays painted during the closing animation.
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        let now = ui.now();
        let open = *self.open;
        ui.local(
            || DisclosureState {
                progress: ValueChannel::new(f32::from(open), now),
                panel: None,
            },
            |state, ui| self.declare(ui, state, body),
        )
    }

    #[rustfmt::skip]
    fn declare<R>(
        self,
        ui: &mut Ui<'_>,
        state: &mut DisclosureState,
        body: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> Option<R> {
        let motion = Animation::tween(Duration::from_millis(200), Easing::EaseOut);
        let now = ui.now();
        let reduced = ui.display_preferences().reduce_motion;
        let pose = self.pose.filter(|_| !reduced);
        let (progress, _) = pose.map_or_else(
            || {
                state.progress.sample(now, f32::from(*self.open), motion, reduced)
            },
            |pose| (pose.extent, false),
        );
        let headers = self.section.then(|| ui.env::<Headers>().cloned()).flatten();
        let plain = headers.as_ref().and_then(|h| h.1);
        let separator = plain.is_none()
            && headers.as_ref().is_some_and(|headers| !headers.0.borrow().entries.is_empty());
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let (space, radius, label_size) = {
            let metrics = ui.theme().metrics;
            (
                f32::from(metrics.spacing),
                f32::from(metrics.radius),
                self.label_size.unwrap_or(f32::from(metrics.font_size)),
            )
        };
        let group = column().width_full().shrink(0.);
        let group = if plain.is_some() && (*self.open || progress > 0.) {
            let background = pose.map_or(Color::Surface, |pose| {
                let rgba = ui.theme().resolve_rgba(Color::Surface);
                let alpha = ((rgba & 255) as f32 * pose.extent).round() as u32;
                Color::Rgba((rgba & !255) | alpha)
            });
            group.background(background).radius(radius)
        } else {
            group
        };
        group.show(ui, |ui| {
            if separator {
                divider().background(Color::Border).show(ui);
            }
            let header = button_base(self.label).disclosure(*self.open, headers.is_some()).direction(direction)
                .disabled(self.disabled).align(Align::Center).shrink(0.).hover_background(Color::ControlHover)
                .pressed_background(Color::ControlPressed);
            let header = if let Some(height) = plain {
                header.width_full().min_height(height).gap(space).padding_x(space * 2.).radius(radius)
                    .focus_ring_offset(-3.)
            } else if self.section {
                header.width_full().gap(space * 2.).padding_x(space * 3.).padding_y(space * 2.5).radius(radius)
                    .focus_ring_offset(-3.)
            } else {
                header.gap(space).padding_y(space).padding_x(space * 0.5).radius(radius)
            };
            let (trigger, response) = header.show_children_id(ui, |ui| {
                let chevron = canvas((progress, direction, self.section), paint_chevron)
                    .size(space * 4., space * 4.).shrink(0.);
                if self.section {
                    text(self.label).font_size(label_size).weight(500).grow(1.).semantic_hidden().show(ui);
                    chevron.show(ui);
                } else {
                    chevron.show(ui);
                    text(self.label).font_size(label_size).semantic_hidden().show(ui);
                }
            });
            if let Some(headers) = &headers {
                let mut order = headers.0.borrow_mut();
                order.entries.push((trigger, !self.disabled));
                if let Some(intent) = response.response.choice_navigation {
                    order.pending = Some((trigger, intent));
                }
            }
            if response.clicked() {
                *self.open = !*self.open;
                ui.request_rebuild();
            }
            if (!*self.open || self.disabled)
                && let Some(panel) = state.panel
                && ui.tree.focused.is_some_and(|focus| ui.tree.contains_node(panel, focus))
            {
                if self.disabled {
                    ui.tree.set_focus(None);
                } else {
                    ui.set_focus(trigger);
                }
            }
            let (progress, moving) = if let Some(pose) = pose {
                state.progress = ValueChannel::new(pose.extent, now);
                (pose.extent, false)
            } else {
                state.progress.sample(now, f32::from(*self.open), motion, reduced)
            };
            if moving {
                ui.request_animation_frame();
            }
            if !*self.open && progress <= 0. {
                state.panel = None;
                return None;
            }
            let (panel, (), result) = ui.container(
                Panel {
                    progress,
                    opacity: pose.map_or(1., |pose| pose.opacity),
                    open: *self.open && !self.disabled,
                },
                |ui| {
                    let body_container = column().width_full().gap(space * 2.);
                    let padded = if plain.is_some() {
                        body_container.padding_x(space * 2.).padding_bottom(space * 2.)
                    } else if self.section {
                        body_container.padding_x(space * 3.).padding_y(space * 2.)
                    } else if direction == Direction::Rtl {
                        body_container.padding_right(space * 5.5)
                    } else {
                        body_container.padding_left(space * 5.5)
                    };
                    padded.show(ui, body).inner
                },
            );
            state.panel = Some(panel);
            (*self.open).then_some(result)
        }).inner
    }
}

fn paint_chevron(
    &(progress, direction, section): &(f32, Direction, bool),
    frame: CanvasFrame,
    drawing: &mut Drawing,
) -> bool {
    let size = f64::from(frame.size.width.min(frame.size.height));
    let center = kurbo::Point::new(
        f64::from(frame.size.width) * 0.5,
        f64::from(frame.size.height) * 0.5,
    );
    let step = size / 8.;
    let direction = if direction == Direction::Rtl { -1. } else { 1. };
    let angle = if section {
        90. + 180. * progress
    } else {
        90. * progress
    };
    let (sin, cos) = (f64::from(angle).to_radians() * direction).sin_cos();
    let rotate = |x, y| {
        let x = x * direction;
        center + Vec2::new(cos * x - sin * y, sin * x + cos * y)
    };
    let mut path = BezPath::new();
    path.move_to(rotate(-step, -2. * step));
    path.line_to(rotate(step, 0.));
    path.line_to(rotate(-step, 2. * step));
    drawing.stroke(path, Color::Muted, 1.5);
    false
}
