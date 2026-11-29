//! SplitButton follows MyGO ui/splitbutton.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{
    ContextMenuItem, ContextMenuSelection, Key, Layout, ModalResponse, WidgetRole, prelude::*,
    ui::JoinedButtonFace,
};

/// The default action and a separate menu on the same button face.
pub struct SplitButton<'u, 'e, 's, S = &'s mut PopoverState> {
    layout: Layout<'u, 'e>,
    state: S,
    label: &'s str,
    menu_label: Option<&'s str>,
    action_disabled: bool,
    primary: bool,
    toolbar: bool,
    width: f32,
    theme: Theme,
    window_active: bool,
    direction: Direction,
}

/// A split button whose arrow opens a menu below it.
pub fn split_button<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: &'s str,
) -> SplitButton<'u, 'e, 's> {
    split_with_state(cx, label, state)
}

/// A split button using the desktop host's popup service for its arrow.
pub fn native_split_button<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    label: &'s str,
) -> SplitButton<'u, 'e, 's, ()> {
    split_with_state(cx, label, ())
}

fn split_with_state<'u, 'e, 's, S>(
    cx: &'u mut UiContext<'e>,
    label: &'s str,
    state: S,
) -> SplitButton<'u, 'e, 's, S> {
    let toolbar = cx.button_context == crate::ui::ButtonContext::Toolbar;
    let theme = cx.theme();
    let window_active = cx.window_active();
    let direction = cx.inherited.layout.direction;
    SplitButton {
        layout: row(cx)
            .align(Align::Stretch)
            .shrink(0.)
            .semantic_role(WidgetRole::Group)
            .semantic_label(label)
            .focus_group(FocusAxis::HorizontalRoving),
        state,
        label,
        menu_label: None,
        action_disabled: false,
        primary: false,
        toolbar,
        width: 240.,
        theme,
        window_active,
        direction,
    }
}

/// The accent-colored, main-action variant of a split button.
pub fn primary_split_button<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: &'s str,
) -> SplitButton<'u, 'e, 's> {
    split_button(cx, state, label).primary()
}

impl<S> ImplicitKey for SplitButton<'_, '_, '_, S> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

pub struct SplitButtonResponse<R> {
    pub action: Response,
    pub menu: ModalResponse<R>,
}

pub struct NativeSplitButtonResponse {
    pub action: Response,
    pub menu: Option<ContextMenuSelection>,
}

#[derive(Clone, Copy)]
struct MenuFace {
    joined: JoinedButtonFace,
    width: f32,
}

impl<'s, S> SplitButton<'_, '_, 's, S> {
    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn menu_label(mut self, label: &'s str) -> Self {
        self.menu_label = Some(label);
        self
    }

    /// Give the group a name independently of its two segments.
    pub fn aria_label(mut self, label: &str) -> Self {
        self.layout = self.layout.aria_label(label);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.layout = self.layout.disabled(disabled);
        self
    }

    pub fn action_disabled(mut self, disabled: bool) -> Self {
        self.action_disabled = disabled;
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.direction = direction;
        self.layout = self.layout.direction(direction);
        self
    }
}

impl SplitButton<'_, '_, '_, ()> {
    pub fn items(self, items: impl FnOnce() -> Vec<ContextMenuItem>) -> NativeSplitButtonResponse {
        self.native_items(None::<fn(&mut UiContext<'_>)>, items)
    }

    /// Supply custom action content while keeping its accessible label.
    pub fn items_with_action(
        self,
        action: impl FnOnce(&mut UiContext<'_>),
        items: impl FnOnce() -> Vec<ContextMenuItem>,
    ) -> NativeSplitButtonResponse {
        self.native_items(Some(action), items)
    }

    fn native_items(
        self,
        action: Option<impl FnOnce(&mut UiContext<'_>)>,
        items: impl FnOnce() -> Vec<ContextMenuItem>,
    ) -> NativeSplitButtonResponse {
        let (action, menu) = self.build(action, |cx, (), label, face| {
            menu_button(cx, label)
                .key("split-menu")
                .direction(face.joined.direction)
                .joined(face.joined)
                .items(items)
        });
        NativeSplitButtonResponse { action, menu }
    }
}

impl SplitButton<'_, '_, '_> {
    pub fn menu_width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Build an in-window command menu below the arrow.
    pub fn children<R>(
        self,
        content: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> SplitButtonResponse<R> {
        self.in_window(None::<fn(&mut UiContext<'_>)>, content)
    }

    /// Supply custom contents for the action while keeping its accessible label.
    pub fn children_with_action<R>(
        self,
        action: impl FnOnce(&mut UiContext<'_>),
        menu: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> SplitButtonResponse<R> {
        self.in_window(Some(action), menu)
    }

    fn in_window<R>(
        self,
        action: Option<impl FnOnce(&mut UiContext<'_>)>,
        content: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> SplitButtonResponse<R> {
        let (action, menu) = self.build(action, |cx, state, label, face| {
            menu(cx, state, label)
                .key("split-menu")
                .direction(face.joined.direction)
                .width(face.width)
                .joined_trigger(face.joined)
                .children(content)
        });
        SplitButtonResponse { action, menu }
    }
}

impl<S> SplitButton<'_, '_, '_, S> {
    fn build<R>(
        mut self,
        action: Option<impl FnOnce(&mut UiContext<'_>)>,
        build_menu: impl FnOnce(&mut UiContext<'_>, S, &str, MenuFace) -> R,
    ) -> (Response, R) {
        let theme = self.theme;
        let toolbar = self.toolbar;
        let visible = !toolbar || self.layout.previous_hovered_within();
        let accented = self.primary && visible && theme.emphasizes_primary(self.window_active);
        let joined = JoinedButtonFace {
            primary: self.primary,
            accented,
            toolbar,
            direction: self.direction,
        };
        self.layout = self.layout.radius(theme.metrics.radius as f32).clip(true);
        if visible {
            self.layout = self.layout.background(if accented {
                Color::Accent
            } else if toolbar {
                Color::ControlHover
            } else {
                Color::Control
            });
            if !toolbar && !accented {
                self.layout = self.layout.border(1., Color::Border);
            }
        }
        self.layout
            .children(|cx| {
                let button = button(cx)
                    .key("split-action")
                    .disabled(self.action_disabled)
                    .joined_face(joined);
                let action = if let Some(action) = action {
                    button.aria_label(self.label).children(action).response
                } else {
                    button.text(self.label).response()
                };
                let line = column(cx)
                    .key("split-divider")
                    .width(1.)
                    .shrink(0.)
                    .semantic_hidden(true);
                if visible {
                    line.background(if accented {
                        theme.blend(Color::Accent, Color::OnAccent, 0.35)
                    } else {
                        Color::Border
                    })
                    .end();
                } else {
                    line.end();
                }
                let default_menu_label = cx.tr("split-more-options", "More options");
                let menu = build_menu(
                    cx,
                    self.state,
                    self.menu_label.unwrap_or(default_menu_label.as_ref()),
                    MenuFace {
                        joined,
                        width: self.width,
                    },
                );
                (action, menu)
            })
            .inner
    }
}

impl<F, R> std::ops::Add<F> for SplitButton<'_, '_, '_>
where
    F: FnOnce(&mut UiContext<'_>) -> R,
{
    type Output = SplitButtonResponse<R>;
    fn add(self, content: F) -> Self::Output {
        self.children(content)
    }
}
