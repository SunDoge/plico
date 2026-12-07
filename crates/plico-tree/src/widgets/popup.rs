//! Attached non-modal portals following the MyGO popup placement rules.

use std::{borrow::Cow, time::Duration};

use kurbo::Affine;
use peniko::BlendMode;

use plico::{
    Animation, AttachmentPoint, Direction, Easing, Motion, ValueChannel,
    popup_attachment::place_axis,
};
use plico_renderer::{KeyPhase, Scene, SemanticNode, SemanticPopup, SemanticRole, UiEvent};

use crate::{
    LiquidGlass, NodeId, Ui,
    style::{Color, Elevation},
    widget::{
        AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Point, Size,
        Widget, WidgetSpec,
    },
    widgets::{Button, button, column, glass_surface, scroll},
};

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Placement {
    pub(super) anchor: NodeId,
    pub(super) target: Option<PlacementTarget>,
    pub(super) points: [AttachmentPoint; 2],
    pub(super) direction: Direction,
    pub(super) width: Option<f32>,
    pub(super) height_limit: f32,
    pub(super) gap: f32,
    pub(super) margin: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum PlacementTarget {
    Node(NodeId),
    Pointer(kurbo::Point),
}

struct PopupWidget {
    label: String,
    place: Placement,
    role: SemanticRole,
    dismissed: bool,
    open: bool,
    presence: Presence,
}

/// Sample the same scalar channel used by the declaration runtime. Retargeting
/// takes the current sampled opacity, so reopening continues the fade in place.
struct Presence {
    channel: ValueChannel,
    motion: Motion,
    exit_at: Option<Duration>,
}

impl Presence {
    fn set_open(&mut self, now: Duration, open: bool, motion: Motion) {
        self.motion = motion;
        self.exit_at = (!open && motion != Motion::None)
            .then(|| now.saturating_add(Duration::from_millis(u64::from(motion.duration_ms()))));
        self.channel.sample(
            now,
            f32::from(open),
            self.settings(),
            motion == Motion::None,
        );
    }

    fn settings(&self) -> Animation {
        Animation::tween(
            Duration::from_millis(u64::from(self.motion.duration_ms())),
            Easing::EaseOut,
        )
    }
}

impl Widget for PopupWidget {
    fn is_overlay(&self) -> bool {
        true
    }

    fn overlay_present(&self) -> bool {
        self.open || self.presence.exit_at.is_some()
    }

    fn is_inert(&self) -> bool {
        !self.open
    }

    fn overlay_anchor(&self) -> Option<NodeId> {
        Some(self.place.anchor)
    }

    fn dismiss_overlay(&mut self) {
        self.dismissed = true;
    }

    fn is_menu_overlay(&self) -> bool {
        self.role == SemanticRole::Menu
    }

    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::None,
            ..taffy::Style::DEFAULT
        }
    }

    fn interactive(&self) -> bool {
        true
    }

    fn focus_on_pointer(&self) -> bool {
        false
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children = cx.children();
        let [child] = children.as_slice() else {
            return Size::ZERO;
        };
        let child = *child;
        let p = self.place;
        let bounds = match p.target {
            Some(PlacementTarget::Node(target)) => cx.tree.rect_of(target),
            Some(PlacementTarget::Pointer(point)) => Some(kurbo::Rect::from_points(point, point)),
            None => cx.tree.rect_of(p.anchor),
        };
        let Some(bounds) = bounds else {
            return Size::ZERO;
        };
        let [a, b] = p.points.map(|point| point.fractions(p.direction));
        let viewport = constraints.max;
        let edges = |extent: f32| {
            let margin = p.margin.min(extent * 0.5);
            [margin, extent - margin]
        };
        let x = [bounds.x0 as f32, bounds.x1 as f32];
        let y = [bounds.y0 as f32, bounds.y1 as f32];
        let preferred_width = p.width.unwrap_or_else(|| bounds.width() as f32);
        let inline = place_axis(
            x,
            [a[0], b[0]],
            preferred_width,
            p.gap,
            edges(viewport.width),
        );
        let width = preferred_width.min(inline.available);
        let block = place_axis(y, [a[1], b[1]], 0., p.gap, edges(viewport.height));
        let size = cx.layout_child(
            child,
            BoxConstraints {
                min: Size::new(width, 0.),
                max: Size::new(width, block.available.min(p.height_limit)),
            },
        );
        let y = place_axis(y, [a[1], b[1]], size.height, p.gap, edges(viewport.height)).start;
        cx.place_child(child, Point::ZERO);
        cx.tree
            .set_child_origin(cx.node_id, Point::new(inline.start, y));
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let now = cx.now();
        let mut channel = self.presence.channel;
        let (opacity, moving) = channel.sample(
            now,
            f32::from(self.open),
            self.presence.settings(),
            cx.display_preferences().reduce_motion,
        );
        if moving {
            cx.repaint_next_frame();
        }
        if opacity <= 0. {
            return;
        }
        if opacity >= 1. {
            cx.paint_children(scene);
            return;
        }
        // Include the panel elevation in the group fade.
        scene.push_layer(
            BlendMode::default(),
            opacity,
            Affine::IDENTITY,
            &cx.rect().inset(36.),
            None,
        );
        cx.paint_children(scene);
        scene.pop_layer();
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Key(key) if key.phase == KeyPhase::Down && key.key == "Escape" => {
                self.dismissed = true;
                EventResult::REBUILD
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = self.role;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

struct PopupSpec<'a> {
    label: &'a str,
    place: Placement,
    role: SemanticRole,
    open: bool,
    now: Duration,
    motion: Motion,
}

struct PopupState {
    opened: bool,
    closed: bool,
    presence_changed: bool,
    dismissed: bool,
    exit_at: Option<Duration>,
}

impl WidgetSpec for PopupSpec<'_> {
    type Widget = PopupWidget;
    type Response = PopupState;

    fn mount(self) -> (PopupWidget, Self::Response) {
        let mut presence = Presence {
            channel: ValueChannel::new(0., self.now),
            motion: self.motion,
            exit_at: None,
        };
        if self.open {
            presence.set_open(self.now, true, self.motion);
        }
        (
            PopupWidget {
                label: self.label.into(),
                place: self.place,
                role: self.role,
                dismissed: false,
                open: self.open,
                presence,
            },
            PopupState {
                opened: self.open,
                closed: false,
                presence_changed: self.open,
                dismissed: false,
                exit_at: None,
            },
        )
    }

    fn update(self, widget: &mut PopupWidget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label || widget.role != self.role {
            self.label.clone_into(&mut widget.label);
            widget.role = self.role;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.place != self.place {
            widget.place = self.place;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let opened = self.open && !widget.open;
        let closed = !self.open && widget.open;
        let was_present = widget.overlay_present();
        if opened || closed || widget.presence.motion != self.motion {
            widget.open = self.open;
            widget.presence.set_open(self.now, self.open, self.motion);
            if !was_present && !self.open {
                widget.presence.exit_at = None;
            }
            dirty |= DirtyFlags::PAINT | DirtyFlags::ACCESS;
        }
        if widget.presence.exit_at.is_some_and(|end| self.now >= end) {
            widget.presence.exit_at = None;
        }
        let presence_changed = was_present != widget.overlay_present();
        if presence_changed {
            dirty |= DirtyFlags::LAYOUT;
        }
        (
            dirty,
            PopupState {
                opened,
                closed,
                presence_changed,
                dismissed: std::mem::take(&mut widget.dismissed),
                exit_at: widget.presence.exit_at,
            },
        )
    }
}

/// A button and attached portal. The caller owns the panel's open state.
#[must_use = "call .show(ui, |ui| ...) to render"]
pub struct AnchoredPopover<'a> {
    label: Cow<'a, str>,
    trigger: Button<'a>,
    open: &'a mut bool,
    points: [AttachmentPoint; 2],
    width: f32,
    gap: f32,
    margin: f32,
    motion: Motion,
    material: Option<LiquidGlass>,
    focus_on_open: bool,
}

impl<'a> AnchoredPopover<'a> {
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = width.max(0.);
        }
        self
    }

    /// Supply a standard button with custom styling or an icon for the anchor.
    pub fn trigger(mut self, trigger: Button<'a>) -> Self {
        self.trigger = trigger;
        self
    }

    /// Keep the existing keyboard focus when opening programmatically.
    pub fn focus_on_open(mut self, focus: bool) -> Self {
        self.focus_on_open = focus;
        self
    }

    pub fn material(mut self, material: LiquidGlass) -> Self {
        self.material = Some(material);
        self
    }

    pub(super) fn icon_trigger(mut self, asset: &plico::SvgAsset) -> Self {
        self.trigger = button("")
            .aria_label(self.label.clone())
            .icon(asset)
            .ghost()
            .padding(4.);
        self
    }

    pub(super) fn preferred_width(&self) -> f32 {
        self.width
    }

    pub fn attachment(mut self, target: AttachmentPoint, panel: AttachmentPoint) -> Self {
        self.points = [target, panel];
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        if gap.is_finite() {
            self.gap = gap.max(0.);
        }
        self
    }

    pub fn edge_margin(mut self, margin: f32) -> Self {
        if margin.is_finite() {
            self.margin = margin.max(0.);
        }
        self
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<Cow<'a, str>>) -> Self {
        self.trigger = self.trigger.tooltip(tooltip);
        self
    }

    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> Option<R> {
        self.show_popup(ui, SemanticPopup::Dialog, |ui| (body(ui), false))
    }

    #[track_caller]
    pub(super) fn show_popup<R>(
        self,
        ui: &mut Ui<'_>,
        kind: SemanticPopup,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        ui.scope(|ui| {
            let (anchor, response) = self.trigger.popup(kind, *self.open).show_id(ui);
            if response.clicked() {
                *self.open = !*self.open;
                ui.request_rebuild();
            }
            let menu = kind == SemanticPopup::Menu;
            let place = Placement {
                anchor,
                target: None,
                points: self.points,
                width: Some(self.width),
                height_limit: f32::INFINITY,
                margin: self.margin,
                gap: self.gap,
                direction: ui.env::<Direction>().copied().unwrap_or(Direction::Ltr),
            };
            let role = if menu {
                SemanticRole::Menu
            } else {
                SemanticRole::Dialog
            };
            Portal {
                label: &self.label,
                place,
                role,
                motion: self.motion,
                keyboard: response.keyboard_activation,
            }
            .show_surface(
                ui,
                self.open,
                self.focus_on_open || response.clicked(),
                self.material,
                body,
            )
        })
    }
}

pub(super) struct Portal<'a> {
    pub(super) label: &'a str,
    pub(super) place: Placement,
    pub(super) role: SemanticRole,
    pub(super) motion: Motion,
    pub(super) keyboard: Option<plico::MenuKeyboardFocus>,
}

impl Portal<'_> {
    #[track_caller]
    pub(super) fn show<R>(
        self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        self.show_with_focus(ui, open, true, body)
    }

    #[track_caller]
    pub(super) fn show_with_focus<R>(
        self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        focus_on_open: bool,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        self.show_surface(ui, open, focus_on_open, None, body)
    }

    #[track_caller]
    pub(super) fn show_surface<R>(
        mut self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        focus_on_open: bool,
        material: Option<LiquidGlass>,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        let trigger = self.place.anchor;
        let overflow = ui.tree.overflow_openers.get(&trigger).copied();
        let mut moved_to_toolbar = false;
        if let Some(anchor) = overflow {
            self.place.anchor = anchor;
            self.place.target = None;
            moved_to_toolbar = !ui.tree.layout_hidden(trigger) || ui.tree.layout_hidden(anchor);
            if moved_to_toolbar {
                *open = false;
                ui.request_rebuild();
            }
        }
        let anchor = self.place.anchor;
        let menu = self.role == SemanticRole::Menu;
        let compact = menu || self.role == SemanticRole::ListBox;
        let (popup, status) = ui.widget(PopupSpec {
            label: self.label,
            place: self.place,
            role: self.role,
            open: *open,
            now: ui.tree.event_time,
            motion: if moved_to_toolbar || ui.display_preferences().reduce_motion {
                Motion::None
            } else {
                self.motion
            },
        });
        let relocated = overflow.is_some() && (*open || status.exit_at.is_some());
        if relocated {
            ui.tree.relocated_popups.insert(popup, anchor);
        } else {
            ui.tree.relocated_popups.remove(&popup);
            if overflow.is_some() {
                ui.tree.overflow_openers.remove(&trigger);
            }
        }
        if status.closed {
            let restore = moved_to_toolbar
                && !ui.tree.layout_hidden(trigger)
                && ui
                    .tree
                    .focused
                    .is_some_and(|id| ui.tree.contains_node(popup, id));
            ui.tree.close_popup(popup, anchor);
            if restore {
                ui.set_focus(trigger);
            }
        }
        if status.presence_changed
            && let Some(parent) = ui.tree.pod(popup).parent
        {
            // Dormant portals have no layout pass of their own. Their
            // local dirty bits cannot stand in for ancestor invalidation.
            ui.tree.mark_dirty(parent, DirtyFlags::LAYOUT);
        }
        if !*open {
            if let Some(deadline) = status.exit_at {
                ui.request_rebuild_at(deadline);
            } else {
                ui.tree.paint_deadlines.remove(&popup);
                if !ui.tree.pod(popup).children.is_empty() {
                    ui.with_parent(popup, |_| {});
                }
            }
            return None;
        }
        let (inner, selected) = ui.with_parent(popup, |ui| {
            let spacing = f32::from(ui.theme().metrics.spacing);
            let radius = f32::from(ui.theme().metrics.panel_radius());
            let content = scroll()
                .fit_content()
                .width_full()
                .padding(if compact { spacing } else { spacing * 3. })
                .gap(if compact { spacing * 0.5 } else { spacing * 2. })
                .radius(radius);
            if let Some(material) = material {
                column()
                    .width_full()
                    .radius(radius)
                    .elevation(Elevation::FLOATING)
                    .show(ui, |ui| {
                        let _ = glass_surface(ui, material, radius, 1.);
                        content.show(ui, body).inner
                    })
                    .inner
            } else {
                content
                    .border(1., Color::Border)
                    .background(Color::Panel)
                    .elevation(Elevation::FLOATING)
                    .show(ui, body)
                    .inner
            }
        });
        if status.opened {
            ui.tree.popup_controls.insert(anchor, popup);
            ui.tree.modal_openers.insert(popup, anchor);
            ui.tree.tooltips.popup_opened(anchor);
            if menu && (focus_on_open || self.keyboard.is_some()) {
                let items = ui.tree.menu_entries(popup);
                let entry = if self.keyboard == Some(plico::MenuKeyboardFocus::Last) {
                    items.last()
                } else {
                    items.first()
                };
                if let Some(&entry) = entry {
                    ui.tree.focus_with_reveal(entry);
                }
            }
        }
        if status.dismissed || selected {
            *open = false;
            ui.request_rebuild();
        }
        Some(inner)
    }
}

/// Declare a naturally sized trigger and a portal below it, flipping at the window edge.
pub fn anchored_popover<'a>(
    label: impl Into<Cow<'a, str>>,
    open: &'a mut bool,
) -> AnchoredPopover<'a> {
    let label = label.into();
    AnchoredPopover {
        trigger: button(label.clone()),
        label,
        open,
        points: [AttachmentPoint::Bottom, AttachmentPoint::Top],
        width: 220.,
        gap: 8.,
        margin: 12.,
        motion: Motion::Quick,
        material: None,
        focus_on_open: true,
    }
}

/// Declare the indexed actions of a split control.
#[track_caller]
pub(super) fn menu_items(ui: &mut Ui<'_>, items: &[&str]) -> Option<usize> {
    let mut selected = None;
    column().gap(2.).show(ui, |ui| {
        for (index, &label) in items.iter().enumerate() {
            if button(label)
                .menu_item()
                .key(index)
                .ghost()
                .width_full()
                .show(ui)
                .clicked()
            {
                selected = Some(index);
            }
        }
    });
    selected
}
