//! Width-based toolbar overflow following MyGO ui/toolbar.go at e577a4d7.

use plico::{AttachmentPoint, Direction, Motion, icons};
use plico_renderer::{Scene, SemanticNode, SemanticPopup, SemanticRole};

use crate::{
    Align, BoxConstraints, BoxStyle, Color, FlexDirection, LayoutCx, NodeId, PaintCx, Size, Ui,
    Widget, WidgetSpec, impl_box_style_methods,
    widget::{AccessCx, DirtyFlags},
};

use super::{
    ButtonWidget, ToggleWidget, button, column, divider,
    flex::TaffyLayout,
    popup::{Placement, Portal},
};

pub(super) struct ToolbarButtons;

#[must_use = "call .show(ui, |ui| ...) to render"]
pub struct Toolbar {
    label: String,
    style: BoxStyle,
}

pub fn toolbar() -> Toolbar {
    Toolbar {
        label: "Toolbar".into(),
        style: BoxStyle::default(),
    }
    .width_full()
    .min_width(0.)
    .padding_x(8.)
    .padding_y(6.)
    .gap(8.)
    .radius(8.)
    .background(Color::Panel)
    .border(1., Color::Border)
    .align(Align::Center)
}

impl Toolbar {
    impl_box_style_methods!(style);

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Keep controls mounted when they move into or out of the overflow menu.
    /// Configure `.wrap(true)` to keep all controls inline across multiple rows.

    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        ui.local(|| false, |open, ui| self.declare(ui, open, body))
    }

    #[rustfmt::skip]
    fn declare<R>(
        mut self,
        ui: &mut Ui<'_>,
        open: &mut bool,
        body: impl FnOnce(&mut Ui<'_>) -> R,
    ) -> R {
        let direction = ui.env::<Direction>().copied().unwrap_or(self.style.direction);
        self.style.direction = direction;
        let chevron = if direction == Direction::Rtl { &icons::CHEVRONS_LEFT } else { &icons::CHEVRONS_RIGHT };
        let disabled = self.style.disabled;
        let (bar, (), (result, anchor, response)) = ui.container(self, |ui| {
            let result = ui.provide(ToolbarButtons, body);
            let (anchor, response) = button("").aria_label("More").icon(chevron).ghost().shrink(0.).disabled(disabled)
                .popup(SemanticPopup::Menu, *open).show_id(ui);
            (result, anchor, response)
        });
        let widget = ui.tree.pod(bar).widget.as_deref().unwrap().as_any().downcast_ref::<ToolbarWidget>().unwrap();
        let overflow = !widget.hidden.is_empty();
        if !overflow || disabled {
            *open = false;
        } else if response.clicked() {
            *open = !*open;
            if let Some(&popup) = ui.tree.popup_controls.get(&anchor)
                && ui.tree.relocated_popups.contains_key(&popup)
                && let Some(widget) = ui.tree.pod_mut(popup).widget.as_deref_mut()
            {
                widget.dismiss_overlay();
            }
            ui.request_rebuild();
        }
        let mut commands = Vec::new();
        if *open {
            let widget = ui.tree.pod(bar).widget.as_deref().unwrap().as_any().downcast_ref::<ToolbarWidget>().unwrap();
            for &id in &widget.hidden {
                let start = commands.len();
                collect_commands(ui, id, &mut commands);
                let grouped = commands.len() - start > 1;
                if start > 0 && commands.len() > start && (grouped || commands[start - 1].grouped) {
                    commands[start].separator = true;
                }
                if grouped {
                    for item in &mut commands[start..] {
                        item.grouped = true;
                    }
                }
            }
            if commands.is_empty() {
                *open = false;
            }
        }

        let restore = !overflow
            && ui.tree.popup_controls.get(&anchor).is_some_and(|&popup| {
                ui.tree.focused.is_some_and(|focused| ui.tree.contains_node(popup, focused))
            });
        let chosen = Portal {
            label: "More",
            place: Placement {
                anchor,
                target: None,
                points: [AttachmentPoint::BottomEnd, AttachmentPoint::TopEnd],
                direction,
                width: Some(200.),
                height_limit: f32::INFINITY,
                gap: 8.,
                margin: 12.,
            },
            role: SemanticRole::Menu,
            motion: if overflow { Motion::Quick } else { Motion::None },
            keyboard: response.keyboard_activation,
        }.show(ui, open, |ui| {
            let chosen = column().gap(2.).show(ui, |ui| {
                let mut selected = None;
                for item in &commands {
                    if item.separator {
                        divider().key(("separator", item.id)).background(Color::Border).show(ui);
                    }
                    let row = button(item.label.as_str()).key(item.id).ghost().width_full().disabled(item.disabled);
                    let row = match item.checked {
                        Some(checked) => row.menu_check(checked).selected(checked),
                        None => row.menu_item(),
                    };
                    if row.show(ui).clicked() {
                        selected = Some(item.id);
                    }
                }
                selected
            }).inner;
            (chosen, chosen.is_some())
        }).flatten();
        if let Some(item) = chosen.and_then(|target| commands.iter().find(|item| item.id == target)) {
            if item.opens_menu {
                ui.tree.overflow_openers.insert(item.id, anchor);
            }
            if let Some(widget) = ui.tree.pod_mut(item.id).widget.as_deref_mut()
                && widget.activate().request_rebuild
            {
                ui.request_rebuild();
            }
        }
        if restore {
            let mut entries = Vec::new();
            ui.tree.collect_focusable(bar, &mut entries);
            if let Some(&entry) = entries.first() {
                ui.set_focus(entry);
            }
        }
        result
    }
}

struct Command {
    id: NodeId,
    label: String,
    checked: Option<bool>,
    disabled: bool,
    opens_menu: bool,
    separator: bool,
    grouped: bool,
}

fn collect_commands(ui: &Ui<'_>, id: NodeId, out: &mut Vec<Command>) {
    let pod = ui.tree.pod(id);
    let Some(widget) = pod.widget.as_deref() else {
        return;
    };
    if widget.is_overlay() {
        return;
    }
    let command = if let Some(button) = widget.as_any().downcast_ref::<ButtonWidget>() {
        button.menu_projection().map(|(checked, opens_menu)| {
            let label = button.aria_label.as_deref().unwrap_or(&button.label);
            (label, checked, opens_menu, button.style.disabled)
        })
    } else {
        widget
            .as_any()
            .downcast_ref::<ToggleWidget>()
            .map(|toggle| {
                (
                    toggle.label.as_str(),
                    Some(toggle.is_checked()),
                    false,
                    toggle.disabled,
                )
            })
    };
    if let Some((label, checked, opens_menu, disabled)) = command {
        if !label.is_empty() {
            out.push(Command {
                id,
                label: label.to_owned(),
                checked,
                disabled,
                opens_menu,
                separator: false,
                grouped: false,
            });
        }
        return;
    }
    if !widget.is_inert() {
        for &(_, child) in &pod.children {
            collect_commands(ui, child, out);
        }
    }
}

pub struct ToolbarWidget {
    pub(crate) last_focus: Option<NodeId>,
    pub(crate) style: BoxStyle,
    label: String,
    hidden: Vec<NodeId>,
    layout: TaffyLayout,
    widths: Vec<f32>,
}

impl Widget for ToolbarWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let mut children = cx.children();
        let Some(more) = children.pop() else {
            return constraints.min;
        };
        let style = self.style;
        let chrome = style.padding.left + style.padding.right + style.border_width * 2.;
        let available = constraints
            .constrain(Size::new(
                BoxStyle::resolve_axis(style.width, constraints.max.width, constraints.max.width)
                    .min(BoxStyle::resolve_axis(
                        style.max_width,
                        constraints.max.width,
                        f32::INFINITY,
                    )),
                constraints.max.height,
            ))
            .width;
        let available = (available - chrome).max(0.);
        let fits = if !style.wrap && available.is_finite() {
            self.widths.clear();
            self.widths
                .extend(children.iter().map(|&id| natural_width(cx, id, available)));
            let total = self.widths.iter().sum::<f32>()
                + style.gap * children.len().saturating_sub(1) as f32;
            if total > available + 0.5 {
                let room = available - natural_width(cx, more, available);
                let mut used = 0.;
                self.widths
                    .iter()
                    .take_while(|&&width| {
                        used += width + style.gap;
                        used <= room + 0.5
                    })
                    .count()
            } else {
                children.len()
            }
        } else {
            children.len()
        };
        let hidden = &children[fits..];
        let overflow = !hidden.is_empty();
        let restore = cx.tree.focused;
        for (index, &child) in children.iter().enumerate() {
            cx.tree.set_layout_hidden(child, index >= fits);
        }
        cx.tree.set_layout_hidden(more, !overflow);
        if restore.is_some() && cx.tree.focused.is_none() && overflow && !style.disabled {
            cx.tree.focus_with_reveal(more);
        }
        if self.hidden != hidden {
            self.hidden.clear();
            self.hidden.extend_from_slice(hidden);
            cx.tree.layout_needs_rebuild = true;
        }
        children.truncate(fits);
        if overflow {
            children.push(more);
        }
        self.layout
            .run_children(self.taffy_style(), cx, constraints, &children)
    }

    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Row)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Toolbar;
        node.label = Some(self.label.clone());
        node.disabled = self.style.disabled;
    }

    fn is_inert(&self) -> bool {
        self.style.disabled
    }

    crate::impl_widget_any!();
}

fn natural_width(cx: &mut LayoutCx<'_>, id: NodeId, available: f32) -> f32 {
    let style = cx.child_taffy_style(id);
    let margin = |edge: taffy::LengthPercentageAuto| {
        edge.resolve_to_option(available, |_, _| 0.).unwrap_or(0.)
    };
    let margins = margin(style.margin.left) + margin(style.margin.right);
    cx.layout_child(
        id,
        BoxConstraints {
            min: Size::ZERO,
            max: Size::new(f32::INFINITY, f32::INFINITY),
        },
    )
    .width
        + margins
}

impl WidgetSpec for Toolbar {
    type Widget = ToolbarWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            ToolbarWidget {
                style: self.style,
                label: self.label,
                hidden: Vec::new(),
                last_focus: None,
                layout: TaffyLayout::default(),
                widths: Vec::new(),
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, ()) {
        let mut dirty = DirtyFlags::empty();
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::ALL;
        }
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, ())
    }
}
