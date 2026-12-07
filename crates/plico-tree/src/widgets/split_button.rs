//! A shared-face action and menu button, following MyGO's ui/splitbutton.go.

use std::borrow::Cow;

use plico::{AttachmentPoint, Direction, MenuKeyboardFocus, Motion, icons};
use plico_renderer::{SemanticPopup, SemanticRole};

use super::{
    button::{Button, ChoiceNavigation},
    popup::{Placement, Portal, menu_items},
};
use crate::{
    Align, Color, Justify, Ui,
    widgets::{box_, button_base, icon, row, text},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitAction {
    Primary,
    Menu(usize),
}

/// A primary action and its related commands, with one stop in the tab order.
#[must_use = "call .show(ui, items) to render"]
pub struct SplitButton<'a> {
    label: Cow<'a, str>,
    menu_label: Cow<'a, str>,
    open: &'a mut bool,
    primary: bool,
    disabled: bool,
    action_disabled: bool,
}

pub fn split_button<'a>(label: impl Into<Cow<'a, str>>, open: &'a mut bool) -> SplitButton<'a> {
    SplitButton {
        label: label.into(),
        menu_label: "More options".into(),
        open,
        primary: false,
        disabled: false,
        action_disabled: false,
    }
}

impl<'a> SplitButton<'a> {
    pub fn menu_label(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.menu_label = label.into();
        self
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn action_disabled(mut self, disabled: bool) -> Self {
        self.action_disabled = disabled;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>, items: &[&str]) -> Option<SplitAction> {
        ui.local(
            || false,
            |menu_tab_stop, ui| self.declare(ui, menu_tab_stop, items),
        )
    }

    #[rustfmt::skip]
    fn declare(
        self,
        ui: &mut Ui<'_>,
        menu_tab_stop: &mut bool,
        items: &[&str],
    ) -> Option<SplitAction> {
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let (radius, space, height, font_size) = {
            let m = ui.theme().metrics;
            (
                f32::from(m.radius),
                f32::from(m.spacing),
                f32::from(m.control_height),
                f32::from(m.font_size),
            )
        };
        let (face, ink, hover, pressed, border) = if self.primary {
            (
                Color::Accent,
                Color::OnAccent,
                Color::AccentHover,
                Color::AccentPressed,
                0.,
            )
        } else {
            (
                Color::Control,
                Color::Foreground,
                Color::ControlHover,
                Color::ControlPressed,
                1.,
            )
        };
        let action_disabled = self.disabled || self.action_disabled;
        let menu_disabled = self.disabled || items.is_empty();
        let menu_is_stop = !menu_disabled && (*menu_tab_stop || action_disabled);
        let segment = |label, tab_stop, disabled| -> Button<'_> {
            button_base(label).split_segment(tab_stop).disabled(disabled).min_height(height - 2. * border)
                .align(Align::Center).justify(Justify::Center).focus_ring_offset(-3.).hover_background(hover)
                .pressed_background(pressed).shrink(0.)
        };
        let (action, anchor, arrow) = row().group(self.label.as_ref()).direction(direction).align(Align::Stretch)
            .shrink(0.).clip(true).radius(radius).background(face).border(border, Color::Border).show(ui, |ui| {
                let (action_id, action) =
                    segment(self.label.as_ref(), !menu_is_stop, action_disabled).padding_x(space * 3.)
                        .show_children_id(ui, |ui| {
                        text(self.label.as_ref()).font_size(font_size).color(ink).semantic_hidden().show(ui);
                    });
                box_().width(1.).shrink(0.).background(Color::Border).show(ui);
                let (anchor, arrow) =
                    segment(self.menu_label.as_ref(), menu_is_stop, menu_disabled).padding_x(space * 2.)
                        .popup(SemanticPopup::Menu, *self.open && !menu_disabled).show_children_id(ui, |ui| {
                        icon(&icons::CHEVRON_DOWN).size(12., 12.).color(ink).show(ui);
                    });
                ((action_id, action.response), anchor, arrow.response)
            }).inner;
        let (action_id, main) = action;
        let navigation = main.choice_navigation.or(arrow.choice_navigation);
        let open_from_main = navigation == Some(ChoiceNavigation::Down) && !menu_disabled;
        let focus_menu = match navigation {
            Some(ChoiceNavigation::Left) => Some(direction == Direction::Rtl),
            Some(ChoiceNavigation::Right) => Some(direction != Direction::Rtl),
            _ => None,
        }.filter(|&to_menu| {
            if to_menu { !menu_disabled } else { !action_disabled }
        });
        if let Some(to_menu) = focus_menu {
            ui.set_focus(if to_menu { anchor } else { action_id });
        }
        let next_tab_stop = focus_menu.unwrap_or(arrow.focused || open_from_main || (!main.focused && *menu_tab_stop));
        if *menu_tab_stop != next_tab_stop {
            *menu_tab_stop = next_tab_stop;
            ui.request_rebuild();
        }
        let previous = *self.open;
        if main.clicked() || menu_disabled {
            *self.open = false;
        } else if open_from_main {
            *self.open = true;
        } else if arrow.clicked() {
            *self.open = !*self.open;
        }
        if *self.open != previous {
            ui.request_rebuild();
        }
        let chosen = Portal {
            label: &self.menu_label,
            place: Placement {
                anchor,
                target: None,
                points: [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                direction,
                width: Some(180.),
                height_limit: f32::INFINITY,
                gap: 8.,
                margin: 12.,
            },
            role: SemanticRole::Menu,
            motion: Motion::Quick,
            keyboard: arrow.keyboard_activation.or(open_from_main.then_some(MenuKeyboardFocus::First)),
        }.show(ui, self.open, |ui| {
            let selected = menu_items(ui, items);
            (selected, selected.is_some())
        }).flatten();
        chosen.map(SplitAction::Menu).or(main.clicked().then_some(SplitAction::Primary))
    }
}
