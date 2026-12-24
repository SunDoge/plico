//! Attached non-modal portals following the MyGO popup placement rules.

use std::time::Duration;

use plico::{AttachmentPoint, Direction, Motion, popup_attachment::place_axis};
use plico_renderer::{KeyPhase, Scene, SemanticNode, SemanticRole, UiEvent};

use crate::{
    NodeId, Ui,
    style::{BoxStyle, Color, Elevation},
    widget::{
        AccessCx, BoxConstraints, DirtyFlags, EventCx, EventResult, LayoutCx, PaintCx, Point, Size,
        Widget, WidgetSpec,
    },
    widgets::{button, column, scroll},
};

use super::{
    overlay_presence::{OverlayStatus, Presence},
    panel_glass::{BoundGlass, GlassProgram, PanelGlass, paint_panel},
};

mod anchored;
mod glass;

pub use anchored::{AnchoredPopover, anchored_popover, popover_at};
use glass::GlassPopup;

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

/// The stretch effect includes a separate paint path for the moving trigger
/// and rows. Plain menus and fixed glass panels never bind that path.
pub(super) struct StretchGlass {
    create: fn(BoundGlass, bool, Duration, bool) -> GlassPopup,
    paint: fn(&GlassPopup, &mut PaintCx<'_>, &mut Scene, kurbo::Rect, GlassPaint),
}

impl StretchGlass {
    pub(super) fn bind() -> &'static Self {
        static EFFECT: StretchGlass = StretchGlass {
            create: GlassPopup::new,
            paint: GlassPopup::paint,
        };
        &EFFECT
    }
}

impl PartialEq for StretchGlass {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct PanelGeometry {
    height: Option<f32>,
    scale: f32,
    attached_origin: bool,
    stretch_glass: Option<&'static StretchGlass>,
    fit_width: bool,
}

impl PanelGeometry {
    pub(super) fn fit_width(mut self, enabled: bool) -> Self {
        self.fit_width = enabled;
        self
    }

    pub(super) fn stretch_glass(stretch_glass: Option<&'static StretchGlass>) -> Self {
        Self {
            stretch_glass,
            ..Self::default()
        }
    }
}

impl Default for PanelGeometry {
    fn default() -> Self {
        Self {
            height: None,
            scale: 1.,
            attached_origin: false,
            stretch_glass: None,
            fit_width: false,
        }
    }
}

struct PopupWidget {
    label: String,
    place: Placement,
    geometry: PanelGeometry,
    origin: Point,
    role: SemanticRole,
    dismissed: bool,
    open: bool,
    preview: bool,
    dismiss_on_tab: bool,
    presence: Presence,
    glass: Option<Box<GlassPopup>>,
    material: Option<BoundGlass>,
    material_face: Option<Box<PanelGlass>>,
    flipped: bool,
    pivot: [f32; 2],
}

struct PopupListOwner(Option<NodeId>);

impl PopupWidget {
    fn hidden_trigger(&self) -> Option<NodeId> {
        (self.overlay_present() && self.glass.as_deref().is_some_and(GlassPopup::centered))
            .then_some(self.place.anchor)
    }
}

impl crate::tree::TreeInner {
    // An externally supplied anchor can outlive its popover, even during exit.
    pub(crate) fn restore_popup_trigger(&mut self, overlay: &dyn Widget) {
        if let Some(popup) = overlay.as_any().downcast_ref::<PopupWidget>()
            && let Some(trigger) = popup.hidden_trigger()
        {
            self.set_popup_trigger_hidden(trigger, false);
        }
    }

    fn set_popup_trigger_hidden(&mut self, trigger: NodeId, hidden: bool) {
        if self.get_pod(trigger).is_some()
            && let Some(button) = self.pod_mut(trigger).widget_mut::<super::ButtonWidget>()
            && button.popup_morphing != hidden
        {
            button.popup_morphing = hidden;
            self.mark_dirty(trigger, DirtyFlags::PAINT);
        }
    }
}

pub(super) fn register_popup_rows(ui: &mut Ui<'_>, list: NodeId) {
    let Some(owner) = ui.env::<PopupListOwner>().and_then(|owner| owner.0) else {
        return;
    };
    if let Some(popup) = ui.tree.pod_mut(owner).widget_mut::<PopupWidget>()
        && let Some(glass) = &mut popup.glass
    {
        glass.rows = Some(list);
    }
}

struct GlassPaint {
    anchor_id: NodeId,
    flipped: bool,
    menu: bool,
    open: bool,
}

fn panel_radius(metrics: crate::Metrics, role: SemanticRole, stretch: bool, centered: bool) -> f32 {
    if stretch {
        if centered && !matches!(role, SemanticRole::Menu | SemanticRole::ListBox) {
            26.
        } else {
            glass::RADIUS
        }
    } else {
        f32::from(metrics.panel_radius())
    }
}

impl Widget for PopupWidget {
    crate::widget::capabilities!(
        is_overlay = true,
        interactive = true,
        focus_on_pointer = false
    );

    fn overlay_present(&self) -> bool {
        self.open || self.presence.exit_at.is_some()
    }

    fn is_inert(&self) -> bool {
        !self.open || self.preview
    }

    fn overlay_anchor(&self) -> Option<NodeId> {
        Some(self.place.anchor)
    }

    fn overlay_origin(&self) -> Point {
        self.origin
    }

    fn overlay_layout_target(&self) -> Option<NodeId> {
        match self.place.target {
            Some(PlacementTarget::Node(target)) => Some(target),
            Some(PlacementTarget::Pointer(_)) => None,
            None => Some(self.place.anchor),
        }
    }

    fn dismiss_overlay(&mut self) {
        self.dismissed = true;
    }

    fn dismisses_on_tab(&self) -> bool {
        self.dismiss_on_tab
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
        let block = place_axis(y, [a[1], b[1]], 0., p.gap, edges(viewport.height));
        let max_height = block.available.min(p.height_limit);
        let mut preferred_width = p.width.unwrap_or_else(|| bounds.width() as f32);
        if self.geometry.fit_width {
            let [left, right] = edges(viewport.width);
            let intrinsic = cx.measure_child(
                child,
                BoxConstraints::loose(Size::new(right - left, max_height)),
            );
            preferred_width = preferred_width.max(intrinsic.width);
        }
        let inline = place_axis(
            x,
            [a[0], b[0]],
            preferred_width,
            p.gap,
            edges(viewport.width),
        );
        let width = preferred_width.min(inline.available);
        let height = self.geometry.height.map(|height| height.min(max_height));
        let size = cx.layout_child(
            child,
            BoxConstraints {
                min: Size::new(width, height.unwrap_or(0.)),
                max: Size::new(width, height.unwrap_or(max_height)),
            },
        );
        let block = place_axis(y, [a[1], b[1]], size.height, p.gap, edges(viewport.height));
        cx.place_child(child, Point::ZERO);
        self.origin = Point::new(inline.start, block.start);
        self.flipped = block.flipped;
        self.pivot = [inline.origin, block.origin];
        cx.tree.set_child_origin(cx.node_id, self.origin);
        let scale = self.geometry.scale;
        let [dx, dy] = if self.geometry.attached_origin {
            [
                (inline.origin - 0.5) * size.width * (1. - scale),
                (block.origin - 0.5) * size.height * (1. - scale),
            ]
        } else {
            [0., 0.]
        };
        cx.tree.apply_presentation(
            cx.node_id,
            crate::Presentation::default()
                .scaled(scale)
                .translated(dx, dy),
        );
        size
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        if let Some(effect) = self.geometry.stretch_glass
            && let Some(glass) = &self.glass
            && let Some(anchor) = cx.tree.rect_of(self.place.anchor)
        {
            let origin = kurbo::Vec2::new(f64::from(self.origin.x), f64::from(self.origin.y));
            (effect.paint)(
                glass,
                cx,
                scene,
                anchor - origin,
                GlassPaint {
                    anchor_id: self.place.anchor,
                    flipped: self.flipped,
                    menu: self.role == SemanticRole::Menu,
                    open: self.open,
                },
            );
            return;
        }
        let opacity = self.presence.sample(cx, self.open);
        if opacity <= 0. {
            return;
        }
        if opacity < 1. {
            // Include panel elevation in the group fade.
            scene.push_clipped_layer(opacity, &cx.rect().inset(36.));
        }
        let rect = cx.rect();
        let [x, y] = self.pivot.map(f64::from);
        let origin = kurbo::Point::new(rect.x0 + x * rect.width(), rect.y0 + y * rect.height());
        let [a, b] = self.place.points.map(|p| p.fractions(self.place.direction));
        let mut slide = kurbo::Vec2::ZERO;
        let distance = f64::from(cx.theme().metrics.popup_slide);
        if distance.is_finite() {
            if a[1] != b[1] {
                slide.y = (2. * y - 1.) * distance;
            } else if a[0] != b[0] {
                slide.x = (2. * x - 1.) * distance;
            }
        }
        super::overlay_presence::paint_transformed(
            cx,
            scene,
            opacity,
            origin,
            slide,
            |cx, scene| {
                if let Some(material) = self.material {
                    let radius = panel_radius(
                        cx.theme().metrics,
                        self.role,
                        self.geometry.stretch_glass.is_some(),
                        self.place.points == [AttachmentPoint::Center; 2],
                    );
                    paint_panel(
                        self.material_face.as_deref(),
                        BoxStyle {
                            radius,
                            material: Some(material.value),
                            elevation: Some(Elevation::FLOATING),
                            ..BoxStyle::default()
                        },
                        cx,
                        scene,
                    );
                }
                cx.paint_children(scene);
            },
        );
        if opacity < 1. {
            scene.pop_layer();
        }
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
        if self.role == SemanticRole::Dialog {
            node.states.modal = Some(false);
        }
        node.label = Some(self.label.clone());
    }
}

struct PopupSpec<'a> {
    label: &'a str,
    place: Placement,
    geometry: PanelGeometry,
    role: SemanticRole,
    open: bool,
    preview: bool,
    dismiss_on_tab: bool,
    now: Duration,
    motion: Motion,
    material: Option<BoundGlass>,
    glass: Option<(&'static StretchGlass, BoundGlass, bool)>,
}

impl WidgetSpec for PopupSpec<'_> {
    type Widget = PopupWidget;
    type Response = (OverlayStatus, Option<NodeId>);

    fn mount(self) -> (PopupWidget, Self::Response) {
        let presence = Presence::new(self.now, self.open, self.motion);
        let glass = self.glass.map(|(effect, material, centered)| {
            let mut list = (effect.create)(material, centered, self.now, false);
            list.set_open(self.now, self.open);
            Box::new(list)
        });
        (
            PopupWidget {
                label: self.label.into(),
                place: self.place,
                geometry: self.geometry,
                origin: Point::ZERO,
                role: self.role,
                dismissed: false,
                open: self.open,
                preview: self.preview,
                dismiss_on_tab: self.dismiss_on_tab,
                presence,
                glass,
                material: self.material,
                material_face: self
                    .material
                    .filter(|_| self.open && self.glass.is_none())
                    .and_then(BoundGlass::enabled_program)
                    .map(GlassProgram::panel),
                flipped: false,
                pivot: [0.5; 2],
            },
            (
                OverlayStatus::mounted(self.open, self.open && !self.preview),
                None,
            ),
        )
    }

    fn update(self, widget: &mut PopupWidget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        // Record the previous owner before changing placement or detaching
        // the effect. The popup may stay open when the binding changes.
        let was_present = widget.overlay_present();
        let hidden_trigger = widget.hidden_trigger();
        if widget.label != self.label || widget.role != self.role {
            self.label.clone_into(&mut widget.label);
            widget.role = self.role;
            dirty |= DirtyFlags::ACCESS;
        }
        if crate::widget::update_fields!(widget, self, place, geometry) {
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        let was_interactive = widget.open && !widget.preview;
        let interactive = self.open && !self.preview;
        dirty.update(&mut widget.preview, self.preview, DirtyFlags::ACCESS);
        widget.dismiss_on_tab = self.dismiss_on_tab;
        let opened = self.open && !widget.open;
        let closed = !self.open && widget.open;
        let old_glass = widget
            .glass
            .as_ref()
            .map(|glass| (glass.material, glass.centered()));
        if old_glass
            != self
                .glass
                .map(|(_, glass, centered)| (glass.value, centered))
        {
            match (&mut widget.glass, self.glass) {
                (Some(glass), Some((_, material, centered))) if glass.centered() == centered => {
                    glass.material = material.value;
                }
                (_, glass) => {
                    widget.glass = glass.map(|(effect, material, centered)| {
                        Box::new((effect.create)(material, centered, self.now, widget.open))
                    });
                }
            }
            dirty |= DirtyFlags::PAINT;
        }
        if let Some(glass) = &mut widget.glass {
            glass.set_open(self.now, self.open);
        }
        if opened || closed || widget.presence.motion != self.motion {
            widget.open = self.open;
            widget.presence.set_open(self.now, self.open, self.motion);
            if closed && let Some(glass) = &widget.glass {
                widget.presence.exit_at = Some(self.now.saturating_add(glass.exit_duration()));
            }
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
        if self.open && widget.material != self.material {
            widget.material = self.material;
            dirty |= DirtyFlags::PAINT;
        }
        let program = widget
            .material
            .filter(|_| widget.overlay_present() && widget.glass.is_none())
            .and_then(BoundGlass::enabled_program);
        PanelGlass::update(&mut widget.material_face, program);
        let status = OverlayStatus {
            opened: interactive && !was_interactive,
            closed: !interactive && was_interactive,
            presence_changed,
            dismissed: std::mem::take(&mut widget.dismissed),
            exit_at: widget.presence.exit_at,
        };
        (dirty, (status, hidden_trigger))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PopupAccess {
    Focus,
    PreserveFocus,
    Preview,
    Dialog {
        focus_on_open: bool,
        dismiss_on_tab: bool,
    },
}

impl PopupAccess {
    fn interactive(focus_on_open: bool) -> Self {
        if focus_on_open {
            Self::Focus
        } else {
            Self::PreserveFocus
        }
    }
}

pub(super) struct Portal<'a> {
    pub(super) label: &'a str,
    pub(super) place: Placement,
    pub(super) role: SemanticRole,
    pub(super) motion: Motion,
    pub(super) keyboard: Option<plico::MenuKeyboardFocus>,
}

impl<'a> Portal<'a> {
    /// Standard control attachment. Menus keep a wider inset from the viewport edge.
    pub(super) fn below(
        label: &'a str,
        role: SemanticRole,
        anchor: NodeId,
        direction: Direction,
        width: Option<f32>,
        gap: f32,
    ) -> Self {
        Self {
            label,
            role,
            place: Placement {
                anchor,
                target: None,
                points: [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                direction,
                width,
                height_limit: f32::INFINITY,
                gap,
                margin: if role == SemanticRole::Menu { 12. } else { 8. },
            },
            motion: Motion::Quick,
            keyboard: None,
        }
    }

    pub(super) fn show<R>(
        self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        self.show_with_focus(ui, open, true, body)
    }

    pub(super) fn show_with_focus<R>(
        self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        focus_on_open: bool,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        self.show_surface(ui, open, focus_on_open, None, body)
    }

    pub(super) fn show_surface<R>(
        self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        focus_on_open: bool,
        material: Option<BoundGlass>,
        body: impl FnOnce(&mut Ui<'_>) -> (R, bool),
    ) -> Option<R> {
        self.show_configured(
            ui,
            open,
            PopupAccess::interactive(focus_on_open),
            material,
            PanelGeometry::default(),
            body,
        )
    }

    pub(super) fn show_configured<R>(
        mut self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        access: PopupAccess,
        material: Option<BoundGlass>,
        geometry: PanelGeometry,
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
        let preferences = ui.display_preferences();
        let centered = self.place.points == [AttachmentPoint::Center; 2];
        let glass = geometry.stretch_glass.zip(material).filter(|(_, glass)| {
            let glass = glass.value;
            glass.enabled
                && !glass.reduce_motion
                && !preferences.reduce_transparency
                && !preferences.reduce_motion
                && self.motion != Motion::None
                && !moved_to_toolbar
        });
        let (popup, (status, previously_hidden)) = ui.widget(PopupSpec {
            label: self.label,
            place: self.place,
            geometry,
            role: self.role,
            open: *open,
            preview: access == PopupAccess::Preview,
            dismiss_on_tab: matches!(
                access,
                PopupAccess::Dialog {
                    dismiss_on_tab: true,
                    ..
                }
            ),
            now: ui.tree.event_time,
            glass: glass.map(|(effect, material)| (effect, material, centered)),
            material,
            motion: if moved_to_toolbar || ui.display_preferences().reduce_motion {
                Motion::None
            } else {
                self.motion
            },
        });
        let hidden =
            (glass.is_some() && centered && (*open || status.exit_at.is_some())).then_some(anchor);
        if previously_hidden != hidden {
            if let Some(trigger) = previously_hidden {
                ui.tree.set_popup_trigger_hidden(trigger, false);
            }
            if let Some(trigger) = hidden {
                ui.tree.set_popup_trigger_hidden(trigger, true);
            }
        }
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
            ui.tree.close_overlay(popup, Some(anchor));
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
            status.finish_closed(ui, popup);
            return None;
        }
        let previous_focus = ui.tree.focused;
        let (inner, selected) = ui.with_parent(popup, |ui| {
            let spacing = f32::from(ui.theme().metrics.spacing);
            let radius = panel_radius(
                ui.theme().metrics,
                self.role,
                geometry.stretch_glass.is_some(),
                centered,
            );
            let content = scroll()
                .fit_content()
                .width_full()
                .padding(if compact { spacing } else { spacing * 3. })
                .gap(if compact { spacing * 0.5 } else { spacing * 2. })
                .radius(radius);
            let content = if geometry.fit_width {
                content.fit_cross_axis()
            } else {
                content
            };
            let body = |ui: &mut Ui<'_>| {
                let owner = (glass.is_some() && !centered).then_some(popup);
                if owner.is_some() || ui.env::<PopupListOwner>().is_some() {
                    ui.provide(PopupListOwner(owner), body)
                } else {
                    body(ui)
                }
            };
            if material.is_some() {
                content.show(ui, body).inner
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
            let is_dialog = self.role == SemanticRole::Dialog;
            let opener = previous_focus
                .filter(|&id| is_dialog && !ui.tree.contains_node(popup, id))
                .unwrap_or(anchor);
            ui.tree.modal_openers.insert(popup, opener);
            ui.tree.tooltips.popup_opened(anchor);
            if matches!(
                access,
                PopupAccess::Dialog {
                    focus_on_open: true,
                    ..
                }
            ) && ui.tree.focused == previous_focus
            {
                let entries = ui.tree.menu_entries(popup);
                let first_input = entries.iter().copied().find(|&id| {
                    ui.tree
                        .pod(id)
                        .as_widget()
                        .is_some_and(Widget::accepts_text_input)
                });
                if let Some(entry) = first_input.or_else(|| entries.first().copied()) {
                    ui.tree.focus_with_reveal(entry);
                }
            }
            if menu && (access == PopupAccess::Focus || self.keyboard.is_some()) {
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

/// Declare the indexed actions of a split control.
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
