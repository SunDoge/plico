//! Drawn command menus following MyGO ui/popovermenu.go at e577a4d7 (MIT).

mod native;
pub(super) use native::{native_choice, native_items};

use std::{borrow::Cow, hash::Hash, time::Duration};

use kurbo::{Point, Rect};
use plico::{AttachmentPoint, Direction, Shortcut, SvgAsset, icons};
use plico_renderer::{SemanticPopup, SemanticRole};

use crate::{Align, Color, LiquidGlass, NodeId, Ui};

use super::{AnchoredPopover, BoundIcon, anchored_popover, box_, column, popup::Portal, text};

#[derive(Clone, Copy)]
enum Mark {
    Check(Option<BoundIcon>),
    Radio(bool),
}

#[derive(Clone, Copy)]
enum Entry<'a, A> {
    Command(A),
    Submenu(A, &'a [MenuItem<'a, A>], fn(Direction) -> BoundIcon),
    Separator,
}

/// A stable command identifier, presentation, and optionally a submenu.
/// Identifiers are unique among siblings and independent of the displayed label.
pub struct MenuItem<'a, A = &'a str> {
    label: &'a str,
    entry: Entry<'a, A>,
    mark: Option<Mark>,
    icon: Option<BoundIcon>,
    icon_color: Option<Color>,
    disabled: bool,
    destructive: bool,
    shortcut: Option<Shortcut>,
    tooltip: Option<&'a str>,
}

impl<'a, A> MenuItem<'a, A> {
    fn item(label: &'a str, entry: Entry<'a, A>) -> Self {
        Self {
            label,
            entry,
            mark: None,
            icon: None,
            icon_color: None,
            disabled: false,
            destructive: false,
            shortcut: None,
            tooltip: None,
        }
    }

    pub fn new(action: A, label: &'a str) -> Self {
        Self::item(label, Entry::Command(action))
    }

    pub fn submenu(id: A, label: &'a str, children: &'a [Self]) -> Self {
        Self::item(
            label,
            Entry::Submenu(id, children, |direction| {
                BoundIcon::new(if direction == Direction::Rtl {
                    &icons::CHEVRON_LEFT
                } else {
                    &icons::CHEVRON_RIGHT
                })
            }),
        )
    }

    pub fn separator() -> Self {
        Self::item("", Entry::Separator)
    }

    plico::builder_setters! {
        checked(checked: bool) => mark = Some(Mark::Check(checked.then(|| BoundIcon::new(&icons::CHECK))));
        radio(selected: bool) => mark = Some(Mark::Radio(selected));
        icon(asset: &SvgAsset) => icon = Some(BoundIcon::new(asset));
        icon_color(color: Color) => icon_color = Some(color);
        disabled(disabled: bool);
        shortcut(shortcut: Shortcut) => shortcut = Some(shortcut);
        tooltip(tooltip: &'a str) => tooltip = Some(tooltip);
        destructive(destructive: bool);
    }
}

#[must_use = "call .show(ui, items) to render"]
pub struct Menu<'a> {
    popup: AnchoredPopover<'a>,
    row_height: Option<f32>,
}

pub fn menu<'a>(label: &'a str, open: &'a mut bool) -> Menu<'a> {
    Menu {
        row_height: None,
        popup: anchored_popover(label, open)
            .attachment(AttachmentPoint::BottomStart, AttachmentPoint::TopStart)
            .width(220.),
    }
}

impl<'a> Menu<'a> {
    /// Minimum target height, including nested menu items.
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = Some(height.max(24.));
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        self.popup = self.popup.width(width);
        self
    }

    pub fn material(mut self, material: LiquidGlass) -> Self {
        self.popup = self.popup.material(material);
        self
    }

    /// Use a refractive panel that stretches from the trigger or morphs over it.
    pub fn glass(mut self) -> Self {
        self.popup = self
            .popup
            .stretch_glass()
            .material(LiquidGlass::regular())
            .width(176.)
            .attachment(AttachmentPoint::Bottom, AttachmentPoint::Top)
            .gap(12.);
        self
    }

    /// Paint a preview while closed, without activating its commands.
    pub fn preview(mut self, visible: bool) -> Self {
        self.popup = self.popup.preview(visible);
        self
    }

    pub fn focus_on_open(mut self, focus: bool) -> Self {
        self.popup = self.popup.focus_on_open(focus);
        self
    }

    pub fn over_anchor(mut self, centered: bool) -> Self {
        if centered {
            self.popup = self
                .popup
                .attachment(AttachmentPoint::Center, AttachmentPoint::Center)
                .gap(0.);
        }
        self
    }

    pub fn tooltip(mut self, text: impl Into<Cow<'a, str>>) -> Self {
        self.popup = self.popup.tooltip(text);
        self
    }

    /// Use a styled label or icon while preserving menu focus and popup semantics.
    pub fn trigger(mut self, trigger: super::Button<'a>) -> Self {
        self.popup = self.popup.trigger(trigger);
        self
    }

    pub fn icon_trigger(mut self, asset: &SvgAsset) -> Self {
        self.popup = self.popup.icon_trigger(asset);
        self
    }

    /// Returns the original command ID, including commands inside submenus.
    pub fn show<A: Copy + Hash>(self, ui: &mut Ui<'_>, items: &[MenuItem<'_, A>]) -> Option<A> {
        self.render(ui, items, None)
    }

    /// Compose the button contents without losing its menu keyboard or focus semantics.
    pub fn show_with_trigger<A: Copy + Hash>(
        self,
        ui: &mut Ui,
        items: &[MenuItem<'_, A>],
        mut content: impl FnMut(&mut Ui),
    ) -> Option<A> {
        self.render(ui, items, Some(&mut content))
    }

    fn render<A: Copy + Hash>(
        self,
        ui: &mut Ui,
        items: &[MenuItem<'_, A>],
        content: Option<&mut dyn FnMut(&mut Ui)>,
    ) -> Option<A> {
        let layout = MenuLayout {
            direction: ui.env::<Direction>().copied().unwrap_or(Direction::Ltr),
            width: self.popup.preferred_width(),
            glass: self.popup.has_glass_motion(),
            row_height: self.row_height,
        };
        self.popup
            .show_popup(ui, SemanticPopup::Menu, content, |ui| {
                let chosen = show_level(ui, layout, items);
                (chosen, chosen.is_some())
            })
            .flatten()
    }
}

#[derive(Clone, Copy)]
pub(super) struct MenuLayout {
    pub(super) direction: Direction,
    pub(super) width: f32,
    pub(super) glass: bool,
    pub(super) row_height: Option<f32>,
}

#[derive(Default)]
struct Level {
    hover: Option<NodeId>,
    submenu: Option<NodeId>,
    pointer: Option<Point>,
    aim_until: Option<Duration>,
}

impl Level {
    fn aimed_at_submenu(
        &mut self,
        ui: &mut Ui<'_>,
        anchor: NodeId,
        previous: Option<Point>,
    ) -> bool {
        let Some(submenu) = self.submenu.filter(|&id| id != anchor) else {
            self.aim_until = None;
            return false;
        };
        let now = ui.now();
        if previous != self.pointer {
            self.aim_until = (|| {
                let panel = *ui.tree.popup_controls.get(&submenu)?;
                let bounds = ui.rect_of(panel)?;
                toward_submenu(bounds, previous?, self.pointer?)
                    .then(|| now.saturating_add(Duration::from_millis(300)))
            })();
        }
        if let Some(deadline) = self.aim_until.filter(|&deadline| now < deadline) {
            ui.request_rebuild_at(deadline);
            true
        } else {
            self.aim_until = None;
            false
        }
    }
}

/// Follow the triangle from the last pointer position to the submenu's near edge,
/// keeping the current submenu open as the pointer crosses neighboring rows.
fn toward_submenu(bounds: Rect, from: Point, to: Point) -> bool {
    if bounds.is_zero_area() {
        return false;
    }
    let edge = if from.x < bounds.x0 {
        bounds.x0
    } else if from.x > bounds.x1 {
        bounds.x1
    } else {
        return false;
    };
    if (to.x - from.x) * (edge - from.x) <= 0. {
        return false;
    }
    let a = Point::new(edge, bounds.y0);
    let b = Point::new(edge, bounds.y1);
    let sides = [(from, a), (a, b), (b, from)].map(|(p, q)| (q - p).cross(to - p));
    sides.iter().all(|&side| side >= 0.) || sides.iter().all(|&side| side <= 0.)
}

struct Columns {
    marks: bool,
    icons: bool,
    slot: f32,
    space: f32,
    font: f32,
}

#[rustfmt::skip]
pub(super) fn show_level<A: Copy + Hash>(
    ui: &mut Ui<'_>,
    layout: MenuLayout,
    items: &[MenuItem<'_, A>],
) -> Option<A> {
    let metrics = ui.theme().metrics;
    let space = f32::from(metrics.spacing);
    let columns = Columns {
        marks: items.iter().any(|item| item.mark.is_some()),
        icons: items.iter().any(|item| item.icon.is_some()),
        slot: space * 4.,
        space,
        font: f32::from(metrics.font_size),
    };
    ui.local(Level::default, |level, ui| {
        let previous_hover = level.hover.take();
        let previous_pointer = std::mem::replace(&mut level.pointer, ui.tree.pointer_position());
        let mut selected = None;
        let (list, _) = column().gap(space * 0.25).show_id(ui, |ui| {
            for (i, item) in items.iter().enumerate() {
                match item.entry {
                    Entry::Separator => {
                        column().key(("separator", i)).named_semantics(SemanticRole::Separator, "").height(1.)
                            .width_full().background(Color::Border).show(ui, |_| {});
                    }
                    Entry::Command(id) | Entry::Submenu(id, ..) => {
                        let command = ui.keyed(id, |ui| {
                            show_item(ui, layout, item, &columns, level, previous_hover, previous_pointer)
                        });
                        selected = selected.or(command);
                    }
                }
            }
        });
        if layout.glass {
            super::popup::register_popup_rows(ui, list);
        }
        selected
    })
}

#[rustfmt::skip]
fn show_item<A: Copy + Hash>(
    ui: &mut Ui<'_>,
    layout: MenuLayout,
    item: &MenuItem<'_, A>,
    columns: &Columns,
    level: &mut Level,
    previous_hover: Option<NodeId>,
    previous_pointer: Option<Point>,
) -> Option<A> {
    let direction = layout.direction;
    let highlighted = !item.disabled && ui.first_child().is_some_and(|row| ui.is_focused(row));
    let theme = ui.theme();
    let legible_danger = highlighted
        && item.destructive
        && theme.contrast_ratio(Color::Danger, Color::Accent)
            >= theme.contrast_ratio(Color::OnAccent, Color::Accent).min(4.5);
    let color = if item.disabled {
        Color::Muted
    } else if highlighted && (!item.destructive || !legible_danger) {
        Color::OnAccent
    } else if item.destructive { Color::Danger } else { Color::Foreground };
    let is_submenu = matches!(item.entry, Entry::Submenu(..));
    let old_open = level.submenu;
    let builder = super::option_rows::popup_row(item.label, theme.metrics).track_menu_hover().direction(direction)
        .gap(columns.space * 2.).shrink(0.).hover_background(Color::ControlHover)
        .pressed_background(Color::ControlPressed).disabled(item.disabled);
    let builder = if layout.glass { builder.height(40.).padding_y(0.).radius(18.) } else { builder };
    let builder = if let Some(h) = layout.row_height { builder.min_height(h) } else { builder };
    let builder = if highlighted {
        builder.background(Color::Accent).hover_background(Color::Accent).pressed_background(Color::Accent)
    } else {
        builder
    };
    let builder = match item.mark {
        Some(Mark::Check(checked)) => builder.menu_check(checked.is_some()),
        Some(Mark::Radio(selected)) => builder.menu_radio(selected),
        None => builder.menu_item(),
    };
    let shortcut = item.shortcut.map(Shortcut::label);
    let builder = if let Some(label) = shortcut.as_deref() { builder.aria_shortcut(label) } else { builder };
    let builder = if let Some(tooltip) = item.tooltip { builder.tooltip(tooltip) } else { builder };
    let builder = if is_submenu {
        // The keyed row scope has exactly one content button; preserve its
        // expanded state across layout, input and rebuilds.
        let expanded = ui.first_child().is_some_and(|id| Some(id) == old_open);
        builder.submenu(expanded)
    } else {
        builder
    };
    let (anchor, response) = builder.show_children_id(ui, |ui| {
        if columns.marks {
            match item.mark {
                Some(Mark::Check(Some(check))) => {
                    glyph(ui, check, columns.slot, color);
                }
                Some(Mark::Radio(true)) => {
                    box_().size(columns.slot, columns.slot).shrink(0.).align(Align::Center)
                        .justify(crate::Justify::Center).with(ui, |ui| {
                            box_().size(columns.space, columns.space).radius(columns.space).background(color).show(ui);
                        });
                }
                _ => {
                    box_().size(columns.slot, columns.slot).shrink(0.).show(ui);
                }
            }
        }
        if columns.icons {
            if let Some(asset) = item.icon {
                glyph(ui, asset, columns.slot,
                    if item.disabled || highlighted { color } else { item.icon_color.unwrap_or(color) });
            } else {
                box_().size(columns.slot, columns.slot).shrink(0.).show(ui);
            }
        }
        text(item.label).grow(1.).ellipsis(true).font_size(columns.font).color(color).semantic_hidden().show(ui);
        if let Some(label) = shortcut.as_deref() {
            let ink = if highlighted { Color::OnAccent } else { Color::Muted };
            text(label).font_size(columns.font - 1.).color(ink).semantic_hidden().show(ui);
        }
        if let Entry::Submenu(_, _, arrow) = item.entry {
            glyph(ui, arrow(direction), columns.slot, color);
        }
    });

    if response.hovered() {
        if previous_hover != Some(anchor) && level.aimed_at_submenu(ui, anchor, previous_pointer) {
            level.hover = previous_hover;
        } else {
            level.hover = Some(anchor);
            if previous_hover != level.hover {
                level.submenu = is_submenu.then_some(anchor);
                ui.set_focus(anchor);
            }
        }
    }
    if response.clicked() && is_submenu {
        level.submenu = Some(anchor);
    }
    if level.submenu != old_open {
        ui.request_rebuild();
    }
    let children = match item.entry {
        Entry::Submenu(_, children, _) => children,
        Entry::Command(command) => return response.clicked().then_some(command),
        Entry::Separator => return None,
    };
    let mut open = level.submenu == Some(anchor) && !item.disabled && !children.is_empty();
    let triggered = open;
    let mut popup = Portal::below(item.label, SemanticRole::Menu, anchor, direction, Some(layout.width), 0.);
    popup.place.points = [AttachmentPoint::TopEnd, AttachmentPoint::TopStart];
    popup.keyboard = response.response.keyboard_activation;
    let chosen = popup.show_with_focus(ui, &mut open, response.clicked(), |ui| {
        let chosen = show_level(ui, layout, children);
        (chosen, chosen.is_some())
    }).flatten();
    if triggered && !open {
        level.submenu = None;
    }
    chosen
}

pub(super) fn command_shortcuts<A: Copy>(items: &[MenuItem<'_, A>]) -> Vec<(Shortcut, A)> {
    fn collect<A: Copy>(items: &[MenuItem<'_, A>], out: &mut Vec<(Shortcut, A)>) {
        for item in items.iter().filter(|item| !item.disabled) {
            match item.entry {
                Entry::Command(action) => {
                    out.extend(item.shortcut.map(|shortcut| (shortcut, action)))
                }
                Entry::Submenu(_, children, _) => collect(children, out),
                Entry::Separator => {}
            }
        }
    }
    let mut bindings = Vec::new();
    collect(items, &mut bindings);
    bindings
}

fn glyph(ui: &mut Ui<'_>, asset: BoundIcon, size: f32, color: Color) {
    box_().size(size, size).shrink(0.).with(ui, |ui| {
        asset.show(ui, size, color);
    });
}
