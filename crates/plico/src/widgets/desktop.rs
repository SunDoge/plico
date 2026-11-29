//! Common desktop paradigms as reusable widgets, following MyGO's control
//! semantics: tab strips, toasts, toolbars and pointer-drag surfaces.
//!
//! These are ordinary functions over shared state, per the Plico convention:
//! the application owns the values, the widget reads and writes them each
//! frame and reports what changed.
use super::{button_base, column, row, text};
use crate::{Align, Color, GridLine, UiContext};

/// A tab strip with the default desktop appearance.
///
/// Arrow keys, Home and End select and focus a tab. The strip is a single
/// sequential Tab stop, starting at the selected tab.
pub fn tabs(cx: &mut UiContext, selected: &mut usize, labels: &[&str]) -> bool {
    let theme = cx.theme();
    let metrics = theme.metrics;
    let spacing = f32::from(metrics.spacing);
    let underline = if cx.window_active() {
        Color::Accent
    } else {
        theme.inactive_accent.map_or(Color::Muted, Color::Literal)
    };
    tabs_base(cx, selected, labels.len())
        .list(|layout| layout.gap(metrics.space(1)).width_percent(100.))
        .children(|cx, tabs| {
            for (index, label) in labels.iter().enumerate() {
                let on = index == tabs.selected();
                tabs.tab(cx, index, label)
                    .style(|tab| {
                        tab.padding_x(metrics.space(3))
                            .padding_y(metrics.space(2))
                            .position(crate::Position::Relative)
                            .radius(metrics.radius as f32)
                    })
                    .children(|cx| {
                        let emphasized = on || cx.hovered();
                        crate::widgets::grid(cx).children(|cx| {
                            for (weight, visible) in [(400, !on), (600, on)] {
                                text(cx, *label)
                                    .grid_row(GridLine::Line(1), GridLine::Line(2))
                                    .grid_column(GridLine::Line(1), GridLine::Line(2))
                                    .justify_self(Align::Center)
                                    .no_wrap()
                                    .weight(weight)
                                    .color(if emphasized {
                                        Color::Foreground
                                    } else {
                                        Color::Muted
                                    })
                                    .opacity(f32::from(visible))
                                    .semantic_hidden();
                            }
                        });
                        column(cx)
                            .position(crate::Position::Absolute)
                            .inset_left(spacing * 1.5)
                            .inset_right(spacing * 1.5)
                            .inset_bottom(0.)
                            .height(spacing * 0.5)
                            .radius(spacing * 0.25)
                            .background(underline)
                            .opacity(f32::from(on))
                            .transition(metrics.interaction_ms)
                            .semantic_hidden(true)
                            .end();
                    });
            }
        })
}

/// An unstyled tab list with the same selection, keyboard and accessibility
/// behavior as [`tabs`]. The caller supplies the face of each tab.
///
/// Reference: MyGO `74c3f26d8725e839a611e7ce0ef38388a906db20`,
/// `ui/base.go::coreTabsBase`, MIT; see `licenses/MyGo-MIT.txt`.
pub fn tabs_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    selected: &'s mut usize,
    count: usize,
) -> TabList<'u, 'e, 's> {
    TabList {
        layout: row(cx)
            .shrink(0.)
            .semantic_role(crate::WidgetRole::TabList)
            .selection_follows_focus(true),
        selected,
        count,
    }
}

#[must_use = "call children to declare the tab list"]
pub struct TabList<'u, 'e, 's> {
    layout: crate::Layout<'u, 'e>,
    selected: &'s mut usize,
    count: usize,
}

impl<'u, 'e> TabList<'u, 'e, '_> {
    /// Configure the layout of the tabs.
    pub fn list(
        mut self,
        configure: impl FnOnce(crate::Layout<'u, 'e>) -> crate::Layout<'u, 'e>,
    ) -> Self {
        self.layout = configure(self.layout);
        self
    }

    /// Declare the list and report a selection change during declaration.
    /// An out-of-range input index is clamped before evaluating the children.
    pub fn children(self, build: impl FnOnce(&mut UiContext<'_>, &mut Tabs<'_>)) -> bool {
        let before = *self.selected;
        if self.count != 0 {
            *self.selected = before.min(self.count - 1);
        }
        let mut tabs = Tabs {
            selected: self.selected,
            count: self.count,
        };
        self.layout
            .children(|cx| {
                let initial = tabs.selected();
                build(cx, &mut tabs);
                if tabs.selected() != initial {
                    cx.request_rebuild();
                }
                tabs.selected() != initial
            })
            .inner
    }
}

impl crate::ImplicitKey for TabList<'_, '_, '_> {
    fn key_of(&self) -> crate::Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: crate::Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

/// Builds tabs and exposes the current selection inside a [`TabList`].
pub struct Tabs<'s> {
    selected: &'s mut usize,
    count: usize,
}

impl Tabs<'_> {
    pub fn selected(&self) -> usize {
        *self.selected
    }

    /// Choose a tab programmatically, for example after dragging a selection
    /// indicator. The list settles the selected styles before presentation.
    pub fn select(&mut self, index: usize) {
        if index < self.count {
            *self.selected = index;
        }
    }

    pub(super) fn select_from_pointer(&mut self, cx: &mut UiContext<'_>, index: usize) {
        if index < self.count
            && let Some(tab) = cx.engine.find(cx.parent, index)
            && cx.engine.node(tab).is_some_and(|node| {
                node.style.role == Some(crate::WidgetRole::Tab) && !node.style.disabled
            })
        {
            self.select(index);
            cx.engine.request_pointer_focus(tab);
        }
    }

    /// Build a tab at a valid index. The label names the tab for assistive technology.
    pub fn tab<'a, 'u, 'e, 't>(
        &'a mut self,
        cx: &'u mut UiContext<'e>,
        index: usize,
        label: &'t str,
    ) -> Tab<'a, 'u, 'e, 't> {
        assert!(index < self.count, "tab index is outside the tab list");
        let button = button_base(cx, label)
            .key(index)
            .shrink(0.)
            .semantic_role(crate::WidgetRole::Tab);
        Tab {
            button,
            index,
            selected: self.selected,
        }
    }
}

/// An unstyled tab with an application-defined face.
#[must_use = "call children to declare the tab"]
pub struct Tab<'s, 'u, 'e, 't> {
    button: crate::ButtonBase<'u, 'e, 't>,
    index: usize,
    selected: &'s mut usize,
}

impl<'u, 'e, 't> Tab<'_, 'u, 'e, 't> {
    pub fn style(
        mut self,
        configure: impl FnOnce(crate::ButtonBase<'u, 'e, 't>) -> crate::ButtonBase<'u, 'e, 't>,
    ) -> Self {
        self.button = configure(self.button);
        self
    }

    /// Exclude this tab from pointer and keyboard selection.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    pub fn children<R>(
        self,
        build: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> crate::InnerResponse<R> {
        let response = self
            .button
            .selected(self.index == *self.selected)
            .children(build);
        if response.response.clicked() {
            *self.selected = self.index;
        }
        response
    }
}

/// A toolbar row: a horizontal strip of controls spaced by the theme
/// (MyGO toolbar's common shape). Put a [`toolbar_spacer`] between the
/// leading and trailing groups to push the trailing one to the far end.
/// Commands at the end that do not fit move into the More menu. Wrapping
/// toolbars instead keep their commands in the row layout.
///
/// ```text
/// toolbar(cx) + |cx| {
///     if button(cx).icon(&icons::SAVE).aria_label("Save").clicked() { .. }
///     toolbar_spacer(cx);
///     text(cx, "v1.2");
/// };
/// ```
pub fn toolbar<'u, 'e>(cx: &'u mut UiContext<'e>) -> crate::Layout<'u, 'e> {
    let metrics = cx.theme().metrics;
    row(cx)
        .button_context(crate::ui::ButtonContext::Toolbar)
        .semantic_role(crate::WidgetRole::Toolbar)
        .focus_group(crate::FocusAxis::HorizontalWrapRoving)
        .gap(metrics.space(1))
        .padding(metrics.space(1))
        .align(Align::Center)
        .min_width(0.)
        .width_percent(100.)
}

/// A horizontal stretch inside a [`toolbar`] pushing later content to the
/// far end.
pub fn toolbar_spacer(cx: &mut UiContext) {
    column(cx).width(0.).min_width(0.).grow(1.).end();
}

/// A pointer-drag surface (MyGO Draggable): while the primary button is
/// down on it, every frame reports the movement since the previous frame
/// through `on_drag` as `(dx, dy)` in logical pixels. Returns whether a
/// drag is active this frame, so callers can keep the frame running while
/// it lasts. The drag anchor never enters checkpoints: an in-flight drag
/// releases on a restore.
#[track_caller]
pub fn drag_area(cx: &mut UiContext, on_drag: &mut dyn FnMut(f64, f64)) -> bool {
    drag_area_content(cx, "Drag surface", |_| {}, on_drag)
}

/// A [`drag_area`] with caller-provided visual content and an accessible name.
/// Use this for visible handles so the draggable hit target and its decoration
/// remain one control instead of overlapping interactive nodes.
#[track_caller]
pub fn drag_area_content(
    cx: &mut UiContext,
    accessible_name: &str,
    content: impl FnOnce(&mut UiContext<'_>),
    on_drag: &mut dyn FnMut(f64, f64),
) -> bool {
    let mut dragging = false;
    button_base(cx, accessible_name)
        .track_pointer_drag()
        .width_percent(100.)
        .height_percent(100.)
        .children(|cx| {
            content(cx);
            let drag = cx.state(DragState::default);
            // Inside the button's scope the pressed query reports this node.
            if cx.pressed()
                && let Some((x, y)) = cx.pointer_position()
            {
                let (dx, dy) = {
                    let state = drag.read();
                    match state.point {
                        Some((px, py)) => (x - px, y - py),
                        None => (0., 0.),
                    }
                };
                drag.update(|state| state.point = Some((x, y)));
                if dx != 0. || dy != 0. {
                    on_drag(dx, dy);
                    dragging = true;
                }
            } else {
                // Release (or no pointer): forget the anchor so the next
                // press starts from its own position.
                drag.update(|state| state.point = None);
            }
        });
    dragging
}

/// Transient drag anchor; never serialized.
#[derive(Clone, Default, PartialEq)]
struct DragState {
    point: Option<(f64, f64)>,
}
