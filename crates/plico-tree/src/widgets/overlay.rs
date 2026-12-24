//! Portal overlay widgets (`modal`, `popover`) that escape ancestor `clip` / `scroll`
//! containers, trap focus/events when modal, and expose `SemanticSnapshot::modal_root`.

use std::borrow::Cow;
use std::hash::Hash;
use std::time::Duration;

use kurbo::Rect;
use plico::Motion;
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
};

use crate::{
    impl_box_style_methods,
    key::{Key, NodeId},
    style::{BoxStyle, Edges},
    ui::Ui,
    widget::{
        AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Size,
        Widget, WidgetSpec,
    },
};

pub use super::overlay_presence::OverlayStatus as ModalStatus;

use super::{overlay_presence::Presence, panel_glass::PanelGlass, scroll};

mod surface;

/// Retained modal dialog overlay rendered at the window root above all clipped/scrolled content.
pub struct ModalWidget {
    pub title: String,
    pub style: BoxStyle,
    pub dismiss_on_backdrop: bool,
    dismiss_on_escape: bool,
    backdrop_pressed: bool,
    open: bool,
    presence: Presence,
    glass: Option<Box<PanelGlass>>,
    backdrop_alpha: Option<u8>,
    panel_rect: Rect,
    pending_close: bool,
    alert: bool,
    description: Option<NodeId>,
}

impl ModalWidget {
    pub(super) fn describe(ui: &mut Ui<'_>, modal: NodeId, message: Option<NodeId>) {
        if let Some(widget) = ui.tree.pod_mut(modal).widget_mut::<Self>() {
            widget.description = message;
        }
    }
}

impl Widget for ModalWidget {
    crate::widget::capabilities!(
        is_overlay = true,
        focusable = true,
        focus_only_on_semantic_click = true,
        tab_stop = false,
        focus_on_pointer = false
    );

    fn overlay_present(&self) -> bool {
        self.open || self.presence.exit_at.is_some()
    }

    fn is_inert(&self) -> bool {
        !self.open
    }

    fn is_modal(&self) -> bool {
        self.open
    }

    fn retains_focus_on_pointer(&self, _bounds: Rect, point: kurbo::Point) -> bool {
        self.open && !self.panel_rect.contains(point)
    }

    fn interactive(&self) -> bool {
        self.open
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.layout_surface(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.paint_surface(cx, scene);
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Key(ev) if ev.phase == KeyPhase::Down && ev.key == "Escape" => {
                if self.dismiss_on_escape {
                    self.pending_close = true;
                    EventResult::REBUILD
                } else {
                    EventResult::HANDLED
                }
            }
            UiEvent::Pointer(ev) if ev.phase == PointerPhase::Cancel => {
                self.backdrop_pressed = false;
                EventResult::HANDLED
            }
            UiEvent::Pointer(ev) if ev.button == Some(PointerButton::Primary) => {
                let point = kurbo::Point::new(ev.position.x, ev.position.y);
                let outside = !self.panel_rect.contains(point);
                match ev.phase {
                    PointerPhase::Down => {
                        self.backdrop_pressed = outside && self.dismiss_on_backdrop
                    }
                    PointerPhase::Up
                        if std::mem::take(&mut self.backdrop_pressed)
                            && outside
                            && self.dismiss_on_backdrop =>
                    {
                        self.pending_close = true;
                        return EventResult::REBUILD;
                    }
                    _ => {}
                }
                EventResult::HANDLED
            }
            _ => EventResult::IGNORED,
        }
    }

    fn accessibility(&self, _cx: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = if self.alert {
            SemanticRole::AlertDialog
        } else {
            SemanticRole::Dialog
        };
        node.label = Some(self.title.clone());
        node.states.focus_target = true;
        let panel = self.panel_rect;
        node.bounds = [
            panel.x0 as f32,
            panel.y0 as f32,
            panel.x1 as f32,
            panel.y1 as f32,
        ];
        node.described_by.extend(self.description.map(NodeId::raw));
    }
}

/// Result returned by [`Modal::show`].
pub struct ModalResponse<R> {
    pub inner: Option<R>,
    dismissed: bool,
    pub(super) mounted: Option<(NodeId, bool)>,
}

impl<R> ModalResponse<R> {
    /// Whether the user requested dismissal via Escape or backdrop click this frame.
    #[inline]
    pub const fn dismissed(&self) -> bool {
        self.dismissed
    }
}

/// Owned modal dialog builder. Takes `open: bool` by value so child closures can
/// freely mutate `self.open` without borrow conflicts.
#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Modal<'t> {
    key: Option<Key>,
    title: Cow<'t, str>,
    open: bool,
    style: BoxStyle,
    dismiss_on_backdrop: bool,
    dismiss_on_escape: bool,
    motion: Motion,
    tween: Option<(Duration, plico::Easing)>,
    now: Duration,
    backdrop_alpha: Option<u8>,
    alert: bool,
}

impl<'t> Modal<'t> {
    impl_box_style_methods!(style);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        dismiss_on_backdrop(allow: bool);
        dismiss_on_escape(allow: bool);
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.tween = None;
        self.motion = motion;
        self
    }

    /// Override the entrance and exit curve. Reduced motion still wins.
    pub fn tween(mut self, duration: Duration, easing: plico::Easing) -> Self {
        self.motion = if duration.is_zero() {
            Motion::None
        } else {
            Motion::Quick
        };
        self.tween = Some((duration, easing));
        self
    }

    pub fn backdrop_alpha(mut self, alpha: u8) -> Self {
        self.backdrop_alpha = Some(alpha);
        self
    }

    /// Expose an alert dialog and require an explicit decision instead of a backdrop click.
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self.dismiss_on_backdrop = false;
        self
    }

    pub fn show<R>(
        mut self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> ModalResponse<R> {
        if self.style.radius == 0. {
            self.style.radius = f32::from(ui.theme().metrics.surface_radius());
        }
        if self.style.padding == Edges::all(0.) {
            self.style.padding = Edges::all(f32::from(ui.theme().metrics.space(5)));
        }
        if self.style.gap == 0. {
            self.style.gap = f32::from(ui.theme().metrics.space(3));
        }
        self.now = ui.now();
        if ui.display_preferences().reduce_motion
            || self
                .style
                .material
                .is_some_and(|material| material.reduce_motion)
        {
            self.motion = Motion::None;
        }
        let opener = ui.tree.focused;
        let (open, alert, gap) = (self.open, self.alert, self.style.gap);
        // The scrollport clips outer focus rings. Move just the ring's share
        // of the panel inset inside its clip, keeping child bounds unchanged.
        let ring = if alert {
            0.
        } else {
            ui.theme().metrics.resolved_focus_ring_width().ceil()
        };
        let p = &mut self.style.padding;
        let x = ring.min(p.left).min(p.right).max(0.);
        let y = ring.min(p.top).min(p.bottom).max(0.);
        p.left -= x;
        p.right -= x;
        p.top -= y;
        p.bottom -= y;
        let (id, status) = ui.widget(self);
        if status.closed {
            ui.tree.close_overlay(id, None);
        }
        if (status.presence_changed || status.closed || status.opened)
            && let Some(parent) = ui.tree.pod(id).parent
        {
            ui.tree.mark_dirty(parent, DirtyFlags::LAYOUT);
        }
        if !open {
            status.finish_closed(ui, id);
            return ModalResponse {
                inner: None,
                dismissed: false,
                mounted: None,
            };
        }
        let inner = ui.with_parent(id, |ui| {
            if alert {
                children(ui)
            } else {
                scroll()
                    .fit_content()
                    .padding_x(x)
                    .padding_y(y)
                    .width_full()
                    .gap(gap)
                    .show(ui, children)
                    .inner
            }
        });
        if status.opened {
            if let Some(opener) = opener {
                ui.tree.modal_openers.insert(id, opener);
            }
            if ui.tree.focused == opener {
                let mut focusable = Vec::new();
                ui.tree.collect_focusable(id, &mut focusable);
                let target = focusable
                    .iter()
                    .copied()
                    .find(|&id| {
                        ui.tree
                            .pod(id)
                            .as_widget()
                            .is_some_and(Widget::accepts_text_input)
                    })
                    .or_else(|| focusable.first().copied());
                if let Some(target) = target {
                    ui.set_focus(target);
                } else {
                    ui.tree.set_focus(None);
                }
            }
        }
        ModalResponse {
            inner: Some(inner),
            dismissed: status.dismissed,
            mounted: Some((id, status.opened)),
        }
    }
}

impl WidgetSpec for Modal<'_> {
    crate::widget::keyed_spec!(ModalWidget => ModalStatus);

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ModalWidget {
                title: self.title.into_owned(),
                style: self.style,
                dismiss_on_backdrop: self.dismiss_on_backdrop,
                dismiss_on_escape: self.dismiss_on_escape,
                backdrop_pressed: false,
                open: self.open,
                presence: Presence::with_tween(self.now, self.open, self.motion, self.tween),
                glass: (self.open && self.style.material.is_some_and(|glass| glass.enabled))
                    .then(|| Box::new(PanelGlass::new())),
                backdrop_alpha: self.backdrop_alpha,
                panel_rect: Rect::ZERO,
                pending_close: false,
                alert: self.alert,
                description: None,
            },
            ModalStatus::mounted(self.open, self.open),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let dismissed = std::mem::take(&mut widget.pending_close);
        let opened = self.open && !widget.open;
        let closed = !self.open && widget.open;
        let was_present = widget.overlay_present();
        if opened
            || closed
            || widget.presence.motion != self.motion
            || widget.presence.tween != self.tween
        {
            widget.presence.tween = self.tween;
            widget.open = self.open;
            widget.backdrop_pressed = false;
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
        if self.open {
            if self.style.material.is_some_and(|glass| glass.enabled) {
                if widget.glass.is_none() {
                    widget.glass = Some(Box::new(PanelGlass::new()));
                }
            } else {
                widget.glass = None;
            }
        } else if !widget.overlay_present() {
            widget.glass = None;
        }
        if self.open && widget.backdrop_alpha != self.backdrop_alpha {
            widget.backdrop_alpha = self.backdrop_alpha;
            dirty |= DirtyFlags::PAINT;
        }
        if self.open
            && (widget.title.as_str() != self.title.as_ref()
                || widget.style != self.style
                || widget.dismiss_on_backdrop != self.dismiss_on_backdrop
                || widget.dismiss_on_escape != self.dismiss_on_escape
                || widget.alert != self.alert)
        {
            widget.title.clear();
            widget.title.push_str(&self.title);
            widget.style = self.style;
            widget.dismiss_on_backdrop = self.dismiss_on_backdrop;
            widget.dismiss_on_escape = self.dismiss_on_escape;
            widget.alert = self.alert;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (
            dirty,
            ModalStatus {
                opened,
                closed,
                presence_changed,
                dismissed,
                exit_at: widget.presence.exit_at,
            },
        )
    }
}

/// Declare a portal modal dialog that escapes ancestor clips/scrolls and traps focus.
#[inline]
pub fn modal<'t>(title: impl Into<Cow<'t, str>>, open: bool) -> Modal<'t> {
    Modal {
        key: None,
        title: title.into(),
        open,
        style: BoxStyle::default(),
        dismiss_on_backdrop: true,
        dismiss_on_escape: true,
        motion: Motion::Quick,
        tween: None,
        now: Duration::ZERO,
        backdrop_alpha: None,
        alert: false,
    }
}
