//! Immediate command menus and controlled selection on the shared portal layer.
use crate::{Key, WidgetRole, prelude::*};
use std::borrow::Cow;

/// Menu commands and select options compose the same base row. Only semantic
/// role, chosen face and MyGO's horizontal inset differ.
fn popup_entry<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    key: Key,
    label: impl Into<Cow<'t, str>>,
    selected: Option<bool>,
) -> (crate::ButtonBase<'u, 'e, 't>, bool, bool) {
    let m = cx.theme().metrics;
    let identity = crate::model::Identity {
        parent: cx.parent,
        key,
        scope: cx.scope,
    };
    let highlighted = cx.engine.focus_within(identity) || cx.engine.popup_highlighted(identity);
    let mut parent = cx.parent;
    let mut glass = false;
    let mut grouped = false;
    let mut rtl = false;
    while let Some(node) = cx.engine.nodes.get(parent) {
        grouped |= node.style.layout.drawn_menu_group;
        rtl |= node.style.layout.direction == Direction::Rtl;
        if node.kind == crate::Kind::Overlay {
            glass = node.style.liquid_popup;
            break;
        }
        if parent == cx.engine.root {
            break;
        }
        parent = node.identity.parent;
    }
    let control = button_base(cx, label)
        .key(key)
        .direction(if rtl { Direction::Rtl } else { Direction::Ltr })
        .semantic_role(if selected.is_some() {
            WidgetRole::Option
        } else {
            WidgetRole::MenuItem
        })
        .padding_x(m.spacing as f32 * if selected.is_some() { 2.5 } else { 2. })
        .gap(m.space(2))
        .align(Align::Center)
        .radius(m.radius as f32)
        .hover_background(Color::Accent)
        .pressed_background(Color::Accent);
    let control = if glass || selected.is_none() {
        let control = control
            .min_height(f32::from(m.control_height))
            .padding_y(m.control_padding_y());
        if grouped {
            control.grow(1.).shrink(1.).min_width(0.)
        } else {
            control.width_percent(100.)
        }
    } else {
        control.padding_y(f32::from(m.spacing) * 1.5)
    };
    let highlight = Color::ControlHover;
    let control = if glass {
        let item = control
            .height(40.)
            .min_height(40.)
            .padding_x(14.)
            .padding_y(0.)
            .gap(10)
            .radius(16.)
            .corner_smoothing(0.)
            .font_size(15)
            .weight(if selected == Some(true) { 600 } else { 500 })
            .hover_background(highlight)
            .pressed_background(highlight);
        if highlighted {
            item.background(highlight)
        } else {
            item
        }
    } else if highlighted {
        control.background(Color::Accent)
    } else if selected == Some(true) {
        control.background(Color::Control)
    } else {
        control
    };
    let control = if let Some(on) = selected {
        control.selected(on)
    } else {
        control
    };
    (control, highlighted, glass)
}

pub fn menu<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: impl Into<Cow<'s, str>>,
) -> crate::Popover<'u, 'e, 's> {
    cx.popover(state, label)
        .role(WidgetRole::Menu)
        .max_height(320.)
}
/// Activating a command also requests closure of its containing popover.
pub struct MenuItem<'u, 'e, 's> {
    cx: Option<&'u mut UiContext<'e>>,
    label: Cow<'s, str>,
    key: Key,
    disabled: bool,
    icon: Option<&'s crate::SvgAsset>,
    icon_color: Option<Color>,
    destructive: bool,
    checked: Option<bool>,
    radio: bool,
    keep_open: bool,
    subtitle: Cow<'s, str>,
    trailing: Cow<'s, str>,
    shortcut: Option<Shortcut>,
    tooltip: Cow<'s, str>,
}

/// The current presentation of a menu item's custom label.
#[derive(Clone, Copy, Debug)]
pub struct MenuItemContent {
    pub highlighted: bool,
    pub disabled: bool,
    pub color: Color,
    pub muted: Color,
}
pub fn menu_item<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    label: impl Into<Cow<'s, str>>,
) -> MenuItem<'u, 'e, 's> {
    let key = cx.engine.auto_key(cx.parent);
    MenuItem {
        cx: Some(cx),
        label: label.into(),
        key,
        disabled: false,
        icon: None,
        icon_color: None,
        destructive: false,
        checked: None,
        radio: false,
        keep_open: false,
        subtitle: Cow::Borrowed(""),
        trailing: Cow::Borrowed(""),
        shortcut: None,
        tooltip: Cow::Borrowed(""),
    }
}
impl<'s> crate::ImplicitKey for MenuItem<'_, '_, 's> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}
impl<'s> MenuItem<'_, '_, 's> {
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Show a radio choice with the supplied checked state.
    pub fn radio(mut self, selected: bool) -> Self {
        self.checked = Some(selected);
        self.radio = true;
        self
    }

    /// Report activation while keeping the menu open.
    pub fn keep_open(mut self) -> Self {
        self.keep_open = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn destructive(mut self, enabled: bool) -> Self {
        self.destructive = enabled;
        self
    }
    pub fn icon(mut self, icon: &'s crate::SvgAsset) -> Self {
        self.icon = Some(icon);
        self
    }
    /// Tint the command icon at rest. Highlighted and disabled icons follow the row ink.
    pub fn icon_color(mut self, color: Color) -> Self {
        self.icon_color = Some(color);
        self
    }

    /// Put a secondary line below the command label.
    pub fn subtitle(mut self, text: impl Into<Cow<'s, str>>) -> Self {
        self.subtitle = text.into();
        self
    }

    /// Show a value in the trailing column, before the shortcut.
    pub fn trailing(mut self, text: impl Into<Cow<'s, str>>) -> Self {
        self.trailing = text.into();
        self
    }

    /// Show a shortcut beside the command. Register the key in the view's
    /// keyboard handler so it can also run while the menu is closed.
    pub fn shortcut(mut self, shortcut: Shortcut) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    /// Show help on hover and include it in the accessible description.
    pub fn tooltip(mut self, text: impl Into<Cow<'s, str>>) -> Self {
        self.tooltip = text.into();
        self
    }

    /// Replace the label block while retaining the command's name, icon,
    /// marks, trailing value, and shortcut.
    pub fn content<R>(
        mut self,
        build: impl FnOnce(&mut UiContext<'_>, MenuItemContent) -> R,
    ) -> crate::InnerResponse<R> {
        let result = self.styled(Some(build));
        crate::InnerResponse {
            response: result.response,
            inner: result.inner.expect("custom menu content is declared"),
        }
    }

    fn identity(&self, cx: &UiContext<'_>) -> crate::model::Identity {
        crate::model::Identity {
            parent: cx.parent,
            key: self.key,
            scope: cx.scope,
        }
    }

    fn annotate(
        &self,
        cx: &mut UiContext<'_>,
        identity: crate::model::Identity,
        shortcut: Option<String>,
    ) {
        let Some(entity) = cx.engine.find_identity(identity) else {
            return;
        };
        let mut description = String::new();
        for text in [&self.subtitle, &self.trailing, &self.tooltip] {
            if !text.is_empty() {
                if !description.is_empty() {
                    description.push('\n');
                }
                description.push_str(text);
            }
        }
        cx.engine.set_accessibility_metadata(
            entity,
            crate::AccessibilityMetadata {
                description: (!description.is_empty()).then_some(description),
                keyboard_shortcut: shortcut,
                ..Default::default()
            },
        );
        let next_tooltip = (!self.tooltip.is_empty()).then_some(self.tooltip.as_ref());
        if cx.engine.tooltips.get(&entity).map(String::as_str) != next_tooltip {
            if let Some(text) = next_tooltip {
                cx.engine.tooltips.insert(entity, text.to_owned());
            } else {
                cx.engine.tooltips.remove(&entity);
            }
            cx.engine.nodes.get_mut(entity).unwrap().pending_changes |= crate::Changes::SEMANTICS;
        }
    }

    /// Declare a menu row with an application-supplied face.
    pub fn face<R>(
        mut self,
        build: impl FnOnce(crate::ButtonBase<'_, '_, '_>, bool) -> crate::InnerResponse<R>,
    ) -> crate::InnerResponse<R> {
        let cx = self.cx.take().expect("one declaration");
        let identity = self.identity(cx);
        let highlighted = cx.engine.focus_within(identity) || cx.engine.popup_highlighted(identity);
        let row = button_base(cx, self.label.as_ref())
            .key(self.key)
            .semantic_role(self.role())
            .checked(self.checked.unwrap_or(false))
            .disabled(self.disabled);
        let result = build(row, highlighted);
        self.annotate(cx, identity, self.shortcut.map(Shortcut::label));
        if result.response.clicked() && !self.keep_open {
            cx.close_menu();
        }
        result
    }

    fn role(&self) -> WidgetRole {
        match self.checked {
            Some(_) if self.radio => WidgetRole::MenuItemRadio,
            Some(_) => WidgetRole::MenuItemCheckBox,
            None => WidgetRole::MenuItem,
        }
    }

    pub fn response(mut self) -> Response {
        self.finish()
    }
    pub fn clicked(self) -> bool {
        self.response().clicked()
    }
    fn finish(&mut self) -> Response {
        self.styled(None::<fn(&mut UiContext<'_>, MenuItemContent)>)
            .response
    }

    fn styled<R>(
        &mut self,
        build: Option<impl FnOnce(&mut UiContext<'_>, MenuItemContent) -> R>,
    ) -> crate::InnerResponse<Option<R>> {
        let cx = self.cx.take().expect("one declaration");
        let identity = self.identity(cx);
        let disabled = self.disabled || cx.inherited.disabled;
        let metrics = cx.theme().metrics;
        let shortcut = self.shortcut.map(Shortcut::label);
        let (control, highlighted, glass) = popup_entry(cx, self.key, self.label.as_ref(), None);
        let control = if let Some(on) = self.checked {
            control.semantic_role(self.role()).checked(on)
        } else {
            control
        };
        // Let a secondary line increase the row's intrinsic height, including
        // in a glass panel where ordinary single-line items have a fixed height.
        let control = if self.subtitle.is_empty() || !glass {
            control
        } else {
            control.height(crate::AUTO).padding_y(4.)
        };
        let control = if disabled && highlighted && !glass {
            control.background(Color::ControlHover)
        } else {
            control
        };
        let result = control.disabled(disabled).children(|cx| {
            let highlighted = highlighted || cx.hovered();
            let accent = !glass && highlighted && !disabled;
            let theme = cx.theme();
            let color = if disabled {
                Color::Muted
            } else if self.destructive
                && (!accent
                    || theme.contrast_ratio(Color::Danger, Color::Accent)
                        >= 4.5_f64.min(theme.contrast_ratio(Color::OnAccent, Color::Accent)))
            {
                Color::Danger
            } else if accent {
                Color::OnAccent
            } else {
                Color::Foreground
            };
            let muted = if accent {
                Color::OnAccent
            } else {
                Color::Muted
            };
            if let Some(on) = self.checked {
                let size = metrics.space(4);
                row(cx)
                    .width(size)
                    .height(size)
                    .shrink(0.)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .opacity(if on { 1. } else { 0. })
                    .children(|cx| {
                        if self.radio {
                            let dot = f32::from(size) * 0.25;
                            column(cx)
                                .width(dot)
                                .height(dot)
                                .radius(dot * 0.5)
                                .background(color)
                                .end();
                        } else {
                            crate::widgets::icon(cx, &crate::icons::CHECK).color(color);
                        }
                    });
            } else if cx.menu_columns.marks {
                super::MenuColumns::spacer(cx, f32::from(metrics.space(4)));
            }
            if let Some(icon) = self.icon {
                column(cx)
                    .key(super::menu_columns::COMMAND_ICON)
                    .width(16.)
                    .height(16.)
                    .shrink(0.)
                    .semantic_hidden(true)
                    .children(|cx| {
                        let tint = self
                            .icon_color
                            .filter(|_| !disabled && !highlighted)
                            .unwrap_or(color);
                        crate::widgets::icon(cx, icon).size(16., 16.).color(tint);
                    });
            } else if cx.menu_columns.icons {
                super::MenuColumns::spacer(cx, 16.);
            }
            let content = if build.is_none() && self.subtitle.is_empty() {
                text(cx, self.label.as_ref())
                    .color(color)
                    .grow(1.)
                    .min_width(0.)
                    .ellipsis(true);
                None
            } else {
                column(cx)
                    .grow(1.)
                    .shrink(1.)
                    .min_width(0.)
                    .foreground(color)
                    .semantic_hidden(true)
                    .children(|cx| {
                        if let Some(build) = build {
                            return Some(build(
                                cx,
                                MenuItemContent {
                                    highlighted,
                                    disabled,
                                    color,
                                    muted,
                                },
                            ));
                        }
                        text(cx, self.label.as_ref())
                            .color(color)
                            .min_width(0.)
                            .ellipsis(true);
                        if !self.subtitle.is_empty() {
                            text(cx, self.subtitle.as_ref())
                                .color(muted)
                                .font_size(metrics.font_size.saturating_sub(1))
                                .min_width(0.)
                                .ellipsis(true);
                        }
                        None
                    })
                    .inner
            };
            for label in [Some(self.trailing.as_ref()), shortcut.as_deref()]
                .into_iter()
                .flatten()
                .filter(|label| !label.is_empty())
            {
                let rtl = cx.inherited.layout.direction == Direction::Rtl;
                let field = text(cx, label)
                    .color(muted)
                    .shrink(0.)
                    .ellipsis(true)
                    .semantic_hidden();
                if rtl {
                    field.margin_right(metrics.space(4));
                } else {
                    field.margin_left(metrics.space(4));
                }
            }
            content
        });
        self.annotate(cx, identity, shortcut);
        if result.response.clicked() && !self.keep_open {
            cx.close_menu();
        }
        result
    }
}
impl Drop for MenuItem<'_, '_, '_> {
    fn drop(&mut self) {
        if self.cx.is_some() {
            self.finish();
        }
    }
}

/// Business-keyed option. Labels can borrow application data without allocation.
pub struct SelectOption<'a, T> {
    pub(super) key: Key,
    value: T,
    pub(super) label: &'a str,
    disabled: bool,
}
impl<'a, T> SelectOption<'a, T> {
    pub fn new(key: impl Into<Key>, value: T, label: &'a str) -> Self {
        Self {
            key: key.into(),
            value,
            label,
            disabled: false,
        }
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}
/// MyGO combobox.matching keeps equal-rank entries in source order.
pub(super) fn visit_matches<'a, T>(
    options: &'a [SelectOption<'_, T>],
    query: &str,
    mut visit: impl FnMut(&'a SelectOption<'a, T>),
) -> bool {
    let query = query.trim();
    if query.is_empty() {
        options.iter().for_each(visit);
        return !options.is_empty();
    }
    let query = query.to_lowercase();
    let mut contains = Vec::new();
    let mut found = false;
    for option in options {
        let label = option.label;
        let position = if label.is_ascii() {
            label
                .as_bytes()
                .windows(query.len())
                .position(|part| part.eq_ignore_ascii_case(query.as_bytes()))
        } else {
            label.to_lowercase().find(&query)
        };
        match position {
            Some(0) => {
                visit(option);
                found = true;
            }
            Some(_) => {
                contains.push(option);
                found = true;
            }
            None => {}
        }
    }
    contains.into_iter().for_each(visit);
    found
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectResponse {
    changed: bool,
}
impl SelectResponse {
    pub const fn changed(self) -> bool {
        self.changed
    }
}
/// Controlled value and option borrows last only until the declaration is consumed.
pub struct Select<'u, 'e, 's, T: Clone + PartialEq> {
    cx: Option<&'u mut UiContext<'e>>,
    state: &'s mut PopoverState,
    label: &'s str,
    selected: &'s mut T,
    options: &'s [SelectOption<'s, T>],
    key: Key,
    width: Option<f32>,
    max_height: Option<f32>,
    disabled: bool,
    motion: Motion,
    material: Option<crate::LiquidGlass>,
    placeholder: Option<&'s str>,
    search: Option<&'s crate::TextBuffer>,
}
pub fn select<'u, 'e, 's, T: Clone + PartialEq>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: &'s str,
    selected: &'s mut T,
    options: &'s [SelectOption<'s, T>],
) -> Select<'u, 'e, 's, T> {
    let key = cx.engine.auto_key(cx.parent);
    Select {
        cx: Some(cx),
        state,
        label,
        selected,
        options,
        key,
        width: None,
        max_height: None,
        disabled: false,
        motion: Motion::Quick,
        placeholder: None,
        search: None,
        material: None,
    }
}
impl<T: Clone + PartialEq> crate::ImplicitKey for Select<'_, '_, '_, T> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}
impl<'s, T: Clone + PartialEq> Select<'_, '_, 's, T> {
    /// Text shown while the controlled value has no matching option.
    pub fn placeholder(mut self, text: &'s str) -> Self {
        self.placeholder = Some(text);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn max_height(mut self, height: f32) -> Self {
        self.max_height = Some(height);
        self
    }
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }
    /// Add a filter field inside the listbox. The caller retains the query.
    /// Case-insensitive prefix matches appear before other substring matches.
    /// Within each group, options keep their source order and business keys.
    pub fn searchable(mut self, query: &'s crate::TextBuffer) -> Self {
        self.search = Some(query);
        self
    }
    pub fn material(mut self, glass: crate::LiquidGlass) -> Self {
        self.material = Some(glass);
        self
    }
    pub fn response(mut self) -> SelectResponse {
        self.finish()
    }
    pub fn changed(self) -> bool {
        self.response().changed()
    }
    fn finish(&mut self) -> SelectResponse {
        let cx = self.cx.take().expect("one declaration");
        let state = &mut *self.state;
        let selected = &mut *self.selected;
        let (label, options, key, width, disabled, motion) = (
            self.label,
            self.options,
            self.key,
            self.width,
            self.disabled,
            self.motion,
        );
        // Preserve an unknown value, rather than silently selecting the first item.
        let shown = options
            .iter()
            .find(|option| option.value == *selected)
            .map_or(self.placeholder.unwrap_or(label), |option| option.label);
        let search = self.search;
        let standard = self.material.is_none() && search.is_none();
        let max_height = self.max_height.or((!standard).then_some(280.));
        let mut changed = false;
        let popup = cx.popover(state, label);
        let popup = if let Some(glass) = self.material {
            popup.material(glass)
        } else {
            popup
        };
        let popup = if let Some(width) = width {
            popup.width(width)
        } else if standard {
            popup.fit_content()
        } else {
            popup
        };
        let popup = if let Some(height) = max_height {
            popup.max_height(height)
        } else {
            popup
        };
        popup
            .display_text(shown)
            .key(key)
            .disabled(disabled || options.is_empty())
            .motion(motion)
            .role(WidgetRole::ListBox)
            .children(|cx| {
                let mut submit = search.is_some_and(|query| {
                    let label = cx.tr("select-search", "Search options");
                    let placeholder = cx.tr("select-search-placeholder", "Search…");
                    text_input(cx, label, query)
                        .placeholder(placeholder)
                        .width_percent(100.)
                        .autofocus(true)
                        .navigation(true)
                        .response()
                        .submitted()
                });
                let query = search.and_then(|buffer| buffer.text()).unwrap_or_default();
                let mut ancestor = cx.parent;
                let mut animate_rows = false;
                while let Some(node) = cx.engine.nodes.get(ancestor) {
                    if node.kind == crate::Kind::Overlay {
                        animate_rows = node.style.popup_motion;
                        break;
                    }
                    if ancestor == cx.engine.root {
                        break;
                    }
                    ancestor = node.identity.parent;
                }
                let found = visit_matches(options, &query, |option| {
                    let on = option.value == *selected;
                    let (control, highlighted, glass) =
                        popup_entry(cx, option.key, option.label, Some(on));
                    let response = control
                        .disabled(option.disabled)
                        .opacity(if option.disabled {
                            if glass { 0.4 } else { 0.45 }
                        } else {
                            1.
                        })
                        .motion(if animate_rows { Motion::None } else { motion })
                        .children(|cx| {
                            let color = if !glass && highlighted {
                                Color::OnAccent
                            } else {
                                Color::Foreground
                            };
                            text(cx, option.label).color(color).grow(1.).ellipsis(true);
                        })
                        .response;
                    if response.clicked() || (!option.disabled && std::mem::take(&mut submit)) {
                        changed |= !on;
                        *selected = option.value.clone();
                        cx.close_popover();
                    }
                });
                if !found {
                    let label = cx.tr("select-no-results", "No matching options");
                    text(cx, label).color(Color::Muted);
                }
            });
        SelectResponse { changed }
    }
}

impl<T: Clone + PartialEq> Drop for Select<'_, '_, '_, T> {
    fn drop(&mut self) {
        if self.cx.is_some() {
            self.finish();
        }
    }
}

/// A select with application-owned open state and custom trigger, panel and rows.
/// It uses the same listbox, focus and keyboard behavior as the themed select.
pub struct SelectBase<'u, 'e, 's, T> {
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    key: Key,
    label: &'s str,
    selected: &'s mut T,
    options: &'s [SelectOption<'s, T>],
    trigger: crate::Style,
    panel: crate::Style,
    gap: f32,
    highlight: Option<&'s mut Option<Key>>,
}

pub fn select_base<'u, 'e, 's, T>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: &'s str,
    selected: &'s mut T,
    options: &'s [SelectOption<'s, T>],
) -> SelectBase<'u, 'e, 's, T> {
    let key = cx.engine.auto_key(cx.parent);
    SelectBase {
        cx,
        state,
        key,
        label,
        selected,
        options,
        trigger: crate::Style::default(),
        panel: crate::Style {
            scroll_y: true,
            ..Default::default()
        },
        gap: 0.,
        highlight: None,
    }
}

impl<T> crate::ImplicitKey for SelectBase<'_, '_, '_, T> {
    fn key_of(&self) -> Key {
        self.key
    }
    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}

impl<'s, T: Clone + PartialEq> SelectBase<'_, '_, 's, T> {
    pub fn trigger_style(mut self, style: crate::Style) -> Self {
        self.trigger = style;
        self
    }

    pub fn panel_style(mut self, style: crate::Style) -> Self {
        self.panel = style;
        self
    }

    /// Distance from the trigger to the popup, including when it opens above.
    pub fn anchor_gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Consume one request to highlight an enabled option by its business key.
    /// A request made while closed is applied when the popup next opens.
    pub fn highlight(mut self, request: &'s mut Option<Key>) -> Self {
        self.highlight = Some(request);
        self
    }

    /// Draw the trigger from the selected value and provide a face for each option.
    /// The row builder already carries the option's identity and accessible state.
    pub fn children(
        self,
        trigger: impl FnOnce(&mut UiContext<'_>, &T),
        mut option_face: impl FnMut(crate::ButtonBase<'_, '_, '_>, &T, bool) -> crate::InnerResponse<()>,
    ) -> SelectResponse {
        let Self {
            cx,
            state,
            key,
            label,
            selected,
            options,
            trigger: mut trigger_style,
            panel,
            gap,
            highlight,
        } = self;
        let anchor = cx.popover_anchor(key);
        trigger_style.disabled |= cx.inherited.disabled;
        if trigger_style.disabled {
            state.close();
        }
        trigger_style.anchor_id = Some(anchor.0);
        trigger_style.role = Some(WidgetRole::ComboBox);
        trigger_style.expanded = Some(state.is_open());
        let shown = options
            .iter()
            .find(|option| option.value == *selected)
            .map_or("", |option| option.label);
        let (_, clicked) = cx.element(key, crate::Kind::ButtonBase, trigger_style, shown, |cx| {
            cx.engine
                .nodes
                .get_mut(cx.parent)
                .unwrap()
                .set_semantic_label(label);
            trigger(cx, selected);
        });
        if clicked {
            if state.is_open() {
                state.close();
            } else {
                state.open();
            }
            cx.request_rebuild();
        }
        let mut changed = false;
        let response = cx
            .modal(state)
            .key(key)
            .title(label)
            .panel_role(WidgetRole::ListBox)
            .bare_anchored(anchor, false)
            .anchor_gap(gap)
            .panel_style(panel)
            .children(|cx| {
                let requested = highlight.and_then(Option::take).filter(|key| {
                    options
                        .iter()
                        .any(|option| option.key == *key && !option.disabled)
                });
                let active = requested
                    .or_else(|| cx.engine.popup_highlighted_child(cx.parent))
                    .or_else(|| {
                        let chosen = options.iter().find(|option| option.value == *selected)?;
                        if chosen.disabled {
                            options
                                .iter()
                                .find(|option| !option.disabled)
                                .map(|option| option.key)
                        } else {
                            Some(chosen.key)
                        }
                    });
                for option in options {
                    let identity = crate::model::Identity {
                        parent: cx.parent,
                        key: option.key,
                        scope: cx.scope,
                    };
                    let highlighted = active == Some(option.key);
                    let on = *selected == option.value;
                    let row = button_base(cx, option.label)
                        .key(option.key)
                        .semantic_role(WidgetRole::Option)
                        .selected(on)
                        .tab_stop(false)
                        .disabled(option.disabled);
                    let response = option_face(row, &option.value, highlighted).response;
                    if requested == Some(option.key)
                        && let Some(entity) = cx.engine.find_identity(identity)
                    {
                        cx.engine.request_focus(entity);
                    }
                    if response.clicked() {
                        changed |= !on;
                        *selected = option.value.clone();
                        cx.close_popover();
                        cx.request_rebuild();
                    }
                }
            });
        if response.dismissed() {
            cx.request_rebuild();
        }
        SelectResponse { changed }
    }
}

/// A horizontal group of commands. Up and Down visit it as a single stop.
pub fn menu_group<'u, 'e>(cx: &'u mut UiContext<'e>, label: &str) -> crate::Layout<'u, 'e> {
    row(cx).drawn_menu_group().semantic_label(label)
}

/// An application-styled drawn menu or a nested submenu.
pub struct MenuBase<'u, 'e, 's> {
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: Cow<'s, str>,
    key: Key,
    trigger: crate::Style,
    panel: crate::Style,
    nested: bool,
}

pub fn menu_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: impl Into<Cow<'s, str>>,
) -> MenuBase<'u, 'e, 's> {
    let key = cx.engine.auto_key(cx.parent);
    MenuBase {
        cx,
        state,
        label: label.into(),
        key,
        trigger: crate::Style::default(),
        panel: crate::Style {
            scroll_y: true,
            ..Default::default()
        },
        nested: false,
    }
}

/// A submenu whose trigger is an item in the enclosing drawn menu.
pub fn submenu_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    state: &'s mut PopoverState,
    label: impl Into<Cow<'s, str>>,
) -> MenuBase<'u, 'e, 's> {
    MenuBase {
        nested: true,
        ..menu_base(cx, state, label)
    }
}

impl crate::ImplicitKey for MenuBase<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.key
    }

    fn set_key(mut self, key: Key) -> Self {
        self.key = key;
        self
    }
}

impl MenuBase<'_, '_, '_> {
    pub fn trigger_style(mut self, style: crate::Style) -> Self {
        self.trigger = style;
        self
    }

    pub fn panel_style(mut self, style: crate::Style) -> Self {
        self.panel = style;
        self
    }

    pub fn children<R>(
        self,
        trigger_face: impl FnOnce(&mut UiContext<'_>, bool),
        build: impl FnOnce(&mut UiContext<'_>) -> R,
    ) -> crate::ModalResponse<R> {
        let Self {
            cx,
            state,
            label,
            key,
            trigger: mut style,
            mut panel,
            nested,
        } = self;
        if cx.inherited.layout.direction == crate::Direction::Rtl {
            style.layout.direction = crate::Direction::Rtl;
            panel.layout.direction = crate::Direction::Rtl;
        }
        style.pointer_keeps_focus = false;
        style.disabled |= cx.inherited.disabled;
        let identity = crate::model::Identity {
            parent: cx.parent,
            key,
            scope: cx.scope,
        };
        if style.disabled || nested && cx.engine.find_identity(identity).is_none() {
            state.close();
        }
        let anchor = cx.popover_anchor(key);
        style.anchor_id = Some(anchor.0);
        style.role = Some(if nested {
            WidgetRole::MenuItem
        } else {
            WidgetRole::MenuButton
        });
        style.expanded = Some(state.is_open());
        style.layout.menu_on_press = true;
        let (_, clicked) = cx.element(key, crate::Kind::ButtonBase, style, label.as_ref(), |cx| {
            trigger_face(cx, state.is_open());
        });
        if clicked {
            if !nested && state.is_open() {
                state.close();
            } else {
                state.open();
            }
            cx.request_rebuild();
        }
        let popup = cx
            .modal(state)
            .key(key)
            .title(label)
            .panel_role(WidgetRole::Menu)
            .bare_anchored(anchor, false)
            .panel_style(panel);
        let popup = if nested {
            popup.attach_after_anchor()
        } else {
            popup
        };
        let response = popup.children(build);
        if response.dismissed() {
            cx.request_rebuild();
        }
        response
    }
}

/// Open state and the last pointer attachment for an application-styled context menu.
#[derive(Default, Clone, Debug)]
pub struct ContextMenuState {
    popup: PopoverState,
    point: Option<[f32; 2]>,
}

impl ContextMenuState {
    pub fn is_open(&self) -> bool {
        self.popup.is_open()
    }

    /// Open beneath the target, as when opened with the context-menu key.
    pub fn open(&mut self) {
        self.point = None;
        self.popup.open();
    }

    pub fn close(&mut self) {
        self.popup.close();
    }
}

/// Draw a menu for an element registered with `context_menu_anchor`.
/// Call after declaring the target so its input and position can be resolved.
pub fn context_menu_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    anchor: crate::PopoverAnchor,
    state: &'s mut ContextMenuState,
    label: impl Into<Cow<'s, str>>,
) -> crate::ModalBase<'u, 'e, 's> {
    // A dormant menu does not need an anchor unless the input targets it.
    if state.is_open() || cx.engine.pending_secondary_click_for_anchor(anchor.0) {
        if let Some(target) = cx.engine.declared_popup_anchor(anchor.0)
            && cx
                .engine
                .node(target)
                .is_some_and(|node| !node.style.disabled)
        {
            if cx.engine.secondary_clicked(target) {
                let keyboard = cx
                    .engine
                    .menu_keyboard_focus
                    .take()
                    .is_some_and(|(owner, _)| owner == target);
                state.open();
                if !keyboard {
                    state.point = cx
                        .engine
                        .presentation_bounds(target)
                        .zip(cx.pointer_position())
                        .map(|([left, top, _, _], (x, y))| {
                            [(x - f64::from(left)) as f32, (y - f64::from(top)) as f32]
                        });
                }
            }
        } else {
            state.close();
        }
    }
    cx.modal(&mut state.popup)
        .title(label)
        .panel_role(WidgetRole::Menu)
        .bare_anchored(anchor, false)
        .context_position(state.point)
        .panel_style(crate::Style {
            scroll_y: true,
            ..Default::default()
        })
}

#[cfg(test)]
mod context_menu_profile;
