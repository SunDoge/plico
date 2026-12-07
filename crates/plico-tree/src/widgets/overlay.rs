//! Portal overlay widgets (`modal`, `popover`) that escape ancestor `clip` / `scroll`
//! containers, trap focus/events when modal, and expose `SemanticSnapshot::modal_root`.

use std::borrow::Cow;
use std::hash::Hash;

use kurbo::{Affine, Rect};
use peniko::Fill;
use plico_renderer::{
    KeyPhase, PointerButton, PointerPhase, Scene, SemanticNode, SemanticRole, UiEvent,
};

use crate::{
    impl_box_style_methods,
    key::{Key, NodeId},
    style::{BoxStyle, Color, Edges},
    ui::Ui,
    widget::{
        AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Point, Size,
        Widget, WidgetSpec,
    },
};

/// Retained modal dialog overlay rendered at the window root above all clipped/scrolled content.
pub struct ModalWidget {
    pub title: String,
    pub style: BoxStyle,
    pub dismiss_on_backdrop: bool,
    backdrop_alpha: Option<u8>,
    panel_rect: Rect,
    pending_close: bool,
    alert: bool,
    description: Option<NodeId>,
}

impl ModalWidget {
    pub(super) fn describe(ui: &mut Ui<'_>, modal: NodeId, message: Option<NodeId>) {
        if let Some(widget) = ui
            .tree
            .pod_mut(modal)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<Self>())
        {
            widget.description = message;
        }
    }
}

impl Widget for ModalWidget {
    fn is_overlay(&self) -> bool {
        true
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn focusable(&self) -> bool {
        self.alert
    }

    fn tab_stop(&self) -> bool {
        false
    }

    fn focus_on_pointer(&self) -> bool {
        false
    }

    fn interactive(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        // Modal occupies full window viewport so backdrop intercepts background clicks.
        let vw = constraints.max.width;
        let vh = constraints.max.height;
        let children = cx.children();
        let panel_w = if self.alert {
            let metrics = cx.theme().metrics;
            let room = (vw - f32::from(metrics.space(10))).max(0.);
            let actions = children.last().copied().map_or(0., |id| {
                cx.layout_child(
                    id,
                    BoxConstraints::loose(Size::new(f32::INFINITY, f32::INFINITY)),
                )
                .width
            });
            (actions + self.style.padding.left + self.style.padding.right)
                .clamp(f32::from(metrics.space(75)).min(room), room)
        } else {
            let room = (vw - 32.).max(0.);
            let max_panel_w = match self.style.max_width {
                crate::Length::Px(v) => v.min(room),
                _ => 420.0_f32.min(room),
            };
            match self.style.width {
                crate::Length::Px(v) => v.min(room),
                _ => max_panel_w,
            }
        };
        let inner_w = (panel_w - self.style.padding.left - self.style.padding.right).max(0.);
        let vertical_insets = self.style.padding.top + self.style.padding.bottom;
        let panel_h = if self.alert {
            let height_limit = (vh - 32.).max(0.);
            let inner_limit = (height_limit - vertical_insets).max(0.);
            let [body, actions] = children.as_slice() else {
                return Size::new(vw, vh);
            };
            let constrained = |max_height| BoxConstraints {
                min: Size::new(inner_w, 0.),
                max: Size::new(inner_w, max_height),
            };
            let action_height = cx.layout_child(*actions, constrained(inner_limit)).height;
            let body_limit = (inner_limit - action_height - self.style.gap).max(0.);
            let body_height = cx.layout_child(*body, constrained(body_limit)).height;
            (vertical_insets + body_height + self.style.gap + action_height).min(height_limit)
        } else {
            let heights = children
                .iter()
                .map(|&child| {
                    cx.layout_child(
                        child,
                        BoxConstraints::loose(Size::new(inner_w, (vh - 64.).max(80.))),
                    )
                    .height
                })
                .sum::<f32>();
            let gaps = self.style.gap * children.len().saturating_sub(1) as f32;
            (vertical_insets + heights + gaps).min((vh - 32.).max(80.))
        };
        let px = ((vw - panel_w) * 0.5).max(0.);
        let py = ((vh - panel_h) * 0.5).max(0.);
        self.panel_rect = Rect::new(
            f64::from(px),
            f64::from(py),
            f64::from(px + panel_w),
            f64::from(py + panel_h),
        );

        let mut cy = py + self.style.padding.top;
        for (i, child) in children.iter().copied().enumerate() {
            if i > 0 {
                cy += self.style.gap;
            }
            let sz = cx.tree.pod(child).size;
            cx.place_child(child, Point::new(px + self.style.padding.left, cy));
            cy += sz.height;
        }
        Size::new(vw, vh)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        // Translucent backdrop covering full viewport
        let alpha = self
            .backdrop_alpha
            .unwrap_or(if self.alert { 102 } else { 110 });
        let backdrop = peniko::Color::from_rgba8(0, 0, 0, alpha);
        scene.fill(Fill::NonZero, Affine::IDENTITY, backdrop, None, &cx.rect());

        let mut panel_style = self.style;
        panel_style.background.get_or_insert(Color::Panel);
        if !self.alert && panel_style.border_width == 0. {
            panel_style.border_width = 1.;
            panel_style.border_color = Some(Color::Border);
        }
        let previous = cx.rect;
        cx.rect = self.panel_rect;
        cx.paint_box(scene, &panel_style);
        cx.rect = previous;
        cx.paint_children(scene);
    }

    fn on_event(&mut self, _cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        match event {
            UiEvent::Key(ev) if ev.phase == KeyPhase::Down && ev.key == "Escape" => {
                self.pending_close = true;
                EventResult::REBUILD
            }
            UiEvent::Pointer(ev)
                if ev.phase == PointerPhase::Down && ev.button == Some(PointerButton::Primary) =>
            {
                let pt = kurbo::Point::new(ev.position.x, ev.position.y);
                if !self.panel_rect.contains(pt) && self.dismiss_on_backdrop {
                    self.pending_close = true;
                    return EventResult::REBUILD;
                }
                // Always consume background clicks while modal is open (event isolation!)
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
        let panel = self.panel_rect;
        node.bounds = [
            panel.x0 as f32,
            panel.y0 as f32,
            panel.x1 as f32,
            panel.y1 as f32,
        ];
        node.described_by.extend(self.description.map(NodeId::raw));
    }

    crate::impl_widget_any!();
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
    backdrop_alpha: Option<u8>,
    alert: bool,
}

impl<'t> Modal<'t> {
    impl_box_style_methods!(style);

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn dismiss_on_backdrop(mut self, allow: bool) -> Self {
        self.dismiss_on_backdrop = allow;
        self
    }

    pub(super) fn backdrop_alpha(mut self, alpha: u8) -> Self {
        self.backdrop_alpha = Some(alpha);
        self
    }

    pub(super) fn alert(mut self) -> Self {
        self.alert = true;
        self.dismiss_on_backdrop = false;
        self
    }

    #[track_caller]
    pub fn show<R>(
        mut self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> ModalResponse<R> {
        if !self.open {
            return ModalResponse {
                inner: None,
                dismissed: false,
                mounted: None,
            };
        }
        if self.style.radius == 0. {
            self.style.radius = 14.;
        }
        if self.style.padding == Edges::all(0.) {
            self.style.padding = Edges::all(20.);
        }
        if self.style.gap == 0. {
            self.style.gap = 12.;
        }
        let opener = ui.tree.focused;
        let (id, (opened, dismissed), inner) = ui.container(self, children);
        if opened && let Some(opener) = opener {
            ui.tree.modal_openers.insert(id, opener);
            if ui.tree.focused == Some(opener) {
                ui.tree.set_focus(None);
            }
        }
        ModalResponse {
            inner: Some(inner),
            dismissed,
            mounted: Some((id, opened)),
        }
    }
}

impl WidgetSpec for Modal<'_> {
    type Widget = ModalWidget;
    type Response = (bool, bool);

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ModalWidget {
                title: self.title.into_owned(),
                style: self.style,
                dismiss_on_backdrop: self.dismiss_on_backdrop,
                backdrop_alpha: self.backdrop_alpha,
                panel_rect: Rect::ZERO,
                pending_close: false,
                alert: self.alert,
                description: None,
            },
            (true, false),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        let dismissed = std::mem::take(&mut widget.pending_close);
        if widget.backdrop_alpha != self.backdrop_alpha {
            widget.backdrop_alpha = self.backdrop_alpha;
            dirty |= DirtyFlags::PAINT;
        }
        if widget.title.as_str() != self.title.as_ref()
            || widget.style != self.style
            || widget.dismiss_on_backdrop != self.dismiss_on_backdrop
            || widget.alert != self.alert
        {
            widget.title.clear();
            widget.title.push_str(&self.title);
            widget.style = self.style;
            widget.dismiss_on_backdrop = self.dismiss_on_backdrop;
            widget.alert = self.alert;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, (false, dismissed))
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
        backdrop_alpha: None,
        alert: false,
    }
}
