//! Portal overlay widgets (`modal`, `popover`) that escape ancestor `clip` / `scroll`
//! containers, trap focus/events when modal, and expose `SemanticSnapshot::modal_root`.

use crate::widget::prelude::*;

use plico::Motion;

pub use super::overlay_presence::OverlayStatus as ModalStatus;

use super::{
    overlay_presence::Presence,
    panel_glass::{GlassProgram, PanelGlass},
    scroll,
};

mod surface;

/// Retained modal dialog overlay rendered at the window root above all clipped/scrolled content.
pub struct ModalWidget {
    pub title: String,
    pub style: BoxStyle,
    pub dismiss_on_backdrop: bool,
    dismiss_on_escape: bool,
    backdrop_pressed: bool,
    presence: Presence,
    glass: Option<Box<PanelGlass>>,
    backdrop_alpha: Option<u8>,
    panel_rect: Rect,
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
        self.presence.present()
    }

    fn is_inert(&self) -> bool {
        !self.presence.open
    }

    fn is_modal(&self) -> bool {
        self.presence.open
    }

    fn retains_focus_on_pointer(&self, _bounds: Rect, point: kurbo::Point) -> bool {
        self.presence.open && !self.panel_rect.contains(point)
    }

    fn interactive(&self) -> bool {
        self.presence.open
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
                    self.presence.dismissed = true;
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
                        self.presence.dismissed = true;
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
#[derive(plico::Defaults)]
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
#[derive(plico::Defaults)]
#[required(title, open)]
pub struct Modal<'t> {
    key: Option<Key>,
    title: Cow<'t, str>,
    open: bool,
    explicit: crate::style::ExplicitStyle,
    style: BoxStyle,
    glass_program: Option<GlassProgram>,
    #[initial(true)]
    dismiss_on_backdrop: bool,
    #[initial(true)]
    dismiss_on_escape: bool,
    #[initial(Motion::Quick)]
    motion: Motion,
    tween: Option<(Duration, plico::Easing)>,
    now: Duration,
    backdrop_alpha: Option<u8>,
    alert: bool,
}

impl<'t> Modal<'t> {
    impl_box_style_methods!(style, glass_program; explicit);

    plico::builder_setters! {
        key(key: impl Hash) => key = Some(Key::of(key));
        dismiss_on_backdrop(allow: bool);
        dismiss_on_escape(allow: bool);
        backdrop_alpha(alpha: u8) => backdrop_alpha = Some(alpha);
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

    /// Expose an alert dialog and require an explicit decision instead of a backdrop click.
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self.dismiss_on_backdrop = false;
        self
    }

    child_component!(ModalResponse<C::Response>);

    #[rustfmt::skip]
    pub fn show<R>(
        mut self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> ModalResponse<R> {
        let metrics = ui.theme().metrics;
        self.explicit.resolve(&mut self.style, f32::from(metrics.surface_radius()),
            Edges::all(f32::from(metrics.space(5))));
        if !self.explicit.gap {
            self.style.gap = f32::from(metrics.space(3));
        }
        self.now = ui.now();
        if ui.reduced_motion()
            || self.style.material.is_some_and(|material| material.reduce_motion)
        {
            self.motion = Motion::None;
        }
        let opener = ui.tree.focused;
        let (open, alert, gap) = (self.open, self.alert, self.style.gap);
        // The scrollport clips outer focus rings. Move just the ring's share
        // of the panel inset inside its clip, keeping child bounds unchanged.
        let ring = if alert { 0. } else { ui.theme().metrics.resolved_focus_ring_width().ceil() };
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
            return ModalResponse::default();
        }
        let inner = ui.with_parent(id, |ui| {
            if alert {
                children(ui)
            } else {
                scroll().fit_content().padding([y, x]).width_full().gap(gap).show(ui, children).inner
            }
        });
        if status.opened {
            if let Some(opener) = opener {
                ui.tree.modal_openers.insert(id, opener);
            }
            if ui.tree.focused == opener {
                let mut focusable = Vec::new();
                ui.tree.collect_focusable(id, &mut focusable);
                let target = focusable.iter().copied().find(|&id| {
                    ui.tree.pod(id).as_widget().is_some_and(Widget::accepts_text_input)
                }).or_else(|| focusable.first().copied());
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
                presence: Presence::new(self.now, self.open, self.motion, self.tween),
                glass: self
                    .glass_program
                    .filter(|_| self.open)
                    .map(GlassProgram::panel),
                backdrop_alpha: self.backdrop_alpha,
                panel_rect: Rect::ZERO,
                alert: self.alert,
                description: None,
            },
            ModalStatus::mounted(self.open, self.open),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let (mut dirty, status) =
            widget
                .presence
                .update(self.now, self.open, self.motion, self.tween, None);
        if !dirty.is_empty() {
            widget.backdrop_pressed = false;
        }
        if self.open {
            PanelGlass::update(&mut widget.glass, self.glass_program);
            dirty |= widget.style.update(self.style);
            dirty |= update_fields!(widget, self, PAINT => backdrop_alpha);
            dirty.update_text(&mut widget.title, self.title, DirtyFlags::LAYOUT_PAINT);
            dirty |= update_fields!(widget, self, LAYOUT_PAINT => dismiss_on_backdrop, dismiss_on_escape, alert);
        } else if !widget.overlay_present() {
            widget.glass = None;
        }
        (dirty, status)
    }
}

/// Declare a portal modal dialog that escapes ancestor clips/scrolls and traps focus.
#[inline]
pub fn modal<'t>(title: impl Into<Cow<'t, str>>, open: bool) -> Modal<'t> {
    Modal::with_defaults(title.into(), open)
}
