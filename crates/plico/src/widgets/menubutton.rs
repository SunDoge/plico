//! Menu trigger backed by the desktop host's popup service.
use crate::{Button, ContextMenuItem, ContextMenuSelection, Key, prelude::*};

pub struct MenuButton<'u, 'e, 't> {
    button: Button<'u, 'e, 't>,
    label: &'t str,
    arrow_only: bool,
    ink: Color,
}

/// A button opening a desktop menu below its leading edge.
pub fn menu_button<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    label: &'t str,
) -> MenuButton<'u, 'e, 't> {
    MenuButton {
        button: button(cx),
        label,
        arrow_only: false,
        ink: Color::Muted,
    }
}

impl ImplicitKey for MenuButton<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.button.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.button = self.button.set_key(key);
        self
    }
}

impl MenuButton<'_, '_, '_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.button = self.button.direction(direction);
        self
    }

    pub(crate) fn joined(mut self, primary: bool, toolbar: bool) -> Self {
        self.button = self.button.joined_menu_arrow(primary, toolbar);
        self.arrow_only = true;
        self.ink = if primary {
            Color::OnAccent
        } else {
            Color::Muted
        };
        self
    }

    /// Build the menu on activation and return a host-chosen command once.
    pub fn items(
        self,
        items: impl FnOnce() -> Vec<ContextMenuItem>,
    ) -> Option<ContextMenuSelection> {
        self.button.native_menu(
            self.label,
            |cx| {
                if !self.arrow_only {
                    text(cx, self.label).min_width(0.).ellipsis(true);
                }
                let size = f32::from(cx.theme().metrics.control_icon());
                svg(cx, &crate::icons::CHEVRON_DOWN)
                    .size(size, size)
                    .color(self.ink);
            },
            items,
        )
    }
}
