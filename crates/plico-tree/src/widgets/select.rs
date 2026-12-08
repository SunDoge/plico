//! A retained select with a committed value and independent provisional highlight.
//! MyGO ui/base.go and ui/widgets.go, e577a4d7 (MIT).

use std::{borrow::Cow, hash::Hash, time::Duration};

mod search;

use plico::{AttachmentPoint, LiquidGlass, Motion};
use plico_renderer::SemanticRole;

use crate::{
    Key, NodeId, Ui,
    style::{Align, Color, Justify, Length},
    widgets::{
        box_, button_base, column, icon,
        popup::{PanelGeometry, Placement, PopupAccess, Portal},
        row,
        select_input::{Direction, SelectInput, Trigger, TriggerSpec},
        text,
    },
};

/// A business-keyed option with a display label and an application value.
pub struct SelectOption<'a, T> {
    key: Key,
    value: T,
    label: &'a str,
    disabled: bool,
}

impl<'a, T> SelectOption<'a, T> {
    pub fn new(key: impl Hash, value: T, label: &'a str) -> Self {
        Self {
            key: Key::of(key),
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

#[derive(Default)]
struct State {
    open: bool,
    preview_token: Option<u64>,
    previewing: bool,
    active: Option<Key>,
    hovered: Option<Key>,
    viewport: [f32; 2],
    prefix: String,
    typed: Duration,
    search_had_focus: bool,
}

impl State {
    fn set_open(&mut self, open: bool, committed: Option<Key>) {
        self.open = open;
        self.search_had_focus = false;
        self.active = open.then_some(committed).flatten();
        self.hovered = None;
        self.prefix.clear();
    }

    fn input<T>(
        &mut self,
        input: SelectInput,
        committed: Option<Key>,
        options: &[SelectOption<'_, T>],
    ) -> Option<Key> {
        match input {
            SelectInput::Toggle => self.set_open(!self.open, committed),
            SelectInput::Close => self.set_open(false, committed),
            SelectInput::Commit if self.open => {
                let choose = self.active;
                self.set_open(false, committed);
                return choose;
            }
            SelectInput::Commit => self.set_open(true, committed),
            SelectInput::Move(_) if !self.open => self.set_open(true, committed),
            SelectInput::Move(direction) => {
                let index = self
                    .active
                    .and_then(|key| options.iter().position(|option| option.key == key));
                let enabled = |option: &&SelectOption<'_, T>| !option.disabled;
                let choice = match direction {
                    Direction::First => options.iter().find(enabled),
                    Direction::Last => options.iter().rev().find(enabled),
                    Direction::Next => options
                        .iter()
                        .skip(index.map_or(0, |index| index + 1))
                        .find(enabled),
                    Direction::Previous => options[..index.unwrap_or(options.len())]
                        .iter()
                        .rev()
                        .find(enabled),
                };
                if let Some(option) = choice {
                    self.active = Some(option.key);
                }
                self.prefix.clear();
            }
            SelectInput::Type(ch, now) => {
                if !self.open {
                    self.set_open(true, committed);
                }
                if now.saturating_sub(self.typed) >= Duration::from_millis(700) {
                    self.prefix.clear();
                }
                self.typed = now;
                self.prefix.extend(ch.to_lowercase());
                if let Some(option) = options.iter().find(|option| {
                    !option.disabled && option.label.to_lowercase().starts_with(&self.prefix)
                }) {
                    self.active = Some(option.key);
                }
            }
        }
        None
    }
}

/// A select whose popup state and keyboard highlight are retained by the control.
#[must_use = "call .show(ui) to render"]
pub struct Select<'a, T> {
    label: Cow<'a, str>,
    value: &'a mut T,
    options: &'a [SelectOption<'a, T>],
    placeholder: Cow<'a, str>,
    material: Option<LiquidGlass>,
    stretch_glass: bool,
    preview_token: Option<u64>,
    width: Option<f32>,
    checkmarks: bool,
    disabled: bool,
    motion: Motion,
    search: Option<&'a mut String>,
    key: Option<Key>,
}

impl<'a, T: PartialEq + Clone> Select<'a, T> {
    pub fn placeholder(mut self, label: impl Into<Cow<'a, str>>) -> Self {
        self.placeholder = label.into();
        self
    }

    pub fn material(mut self, material: LiquidGlass) -> Self {
        self.material = Some(material);
        self
    }

    /// Use a refractive list that stretches from the trigger.
    pub fn glass(mut self) -> Self {
        self.stretch_glass = true;
        self.material = Some(LiquidGlass::regular());
        self
    }

    /// Open once for each new token while leaving focus in its current control.
    /// Removing the token closes an untouched preview.
    pub fn preview(mut self, token: Option<u64>) -> Self {
        self.preview_token = token;
        self
    }

    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = Some(width.max(0.));
        }
        self
    }

    pub fn checkmarks(mut self, enabled: bool) -> Self {
        self.checkmarks = enabled;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Add an editable filter to the popup. The caller owns the committed query.
    pub fn searchable(mut self, query: &'a mut String) -> Self {
        self.search = Some(query);
        self
    }

    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        if let Some(key) = self.key {
            return ui.keyed(key, |ui| {
                ui.local(State::default, |state, ui| self.declare(ui, state))
            });
        }
        ui.local(State::default, |state, ui| self.declare(ui, state))
    }

    fn declare(mut self, ui: &mut Ui<'_>, state: &mut State) -> bool {
        let was_open = state.open && !state.previewing;
        let searchable = self.search.is_some();
        let selection = self
            .options
            .iter()
            .find(|option| option.value == *self.value);
        let value = selection.map_or(self.placeholder.as_ref(), |option| option.label);
        let committed = selection
            .filter(|option| !option.disabled)
            .map(|option| option.key)
            .or_else(|| {
                self.options
                    .iter()
                    .find(|option| !option.disabled)
                    .map(|option| option.key)
            });
        let disabled = self.disabled || committed.is_none();
        if disabled {
            state.set_open(false, committed);
        }
        if state.preview_token != self.preview_token {
            if state.previewing {
                state.set_open(false, committed);
            }
            state.previewing = self.preview_token.is_some() && !state.open && !disabled;
            if state.previewing {
                state.set_open(true, committed);
            }
            state.preview_token = self.preview_token;
        }
        if state.open
            && !searchable
            && !self
                .options
                .iter()
                .any(|option| Some(option.key) == state.active && !option.disabled)
        {
            state.active = committed;
        }

        let metrics = ui.theme().metrics;
        let space = f32::from(metrics.spacing);
        let intrinsic = self.width.is_none() && !self.stretch_glass;
        let width = self
            .width
            .or_else(|| self.stretch_glass.then_some(space * 35.));
        let mut visual = button_base(self.label.as_ref())
            .width(width.map_or(Length::Auto, Length::Px))
            .min_width(if intrinsic { space * 35. } else { 0. })
            .max_width(Length::Percent(100.))
            .padding_x(if self.checkmarks { 10. } else { space * 2.5 })
            .padding_y(if self.checkmarks { 6. } else { space * 1.5 })
            .gap(if self.checkmarks { 6. } else { space * 1.5 })
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .radius(f32::from(metrics.radius))
            .background(Color::Control)
            .hover_background(Color::ControlHover)
            .pressed_background(Color::ControlPressed)
            .border(1., Color::Border)
            .clip(true)
            .disabled(disabled);
        if let Some(material) = self.material {
            visual = visual.material(material);
        }
        let (anchor, input, _) = ui.container(
            TriggerSpec {
                button: visual,
                open: state.open && !state.previewing,
                value,
            },
            |ui| {
                text(value).grow(1.).ellipsis(true).show(ui);
                let size = if self.checkmarks { 16. } else { space * 2.5 };
                icon(&plico::icons::CHEVRON_DOWN)
                    .size(size, size)
                    .color(Color::Muted)
                    .show(ui);
            },
        );
        let mut chosen = None;
        let focus_inside_popup = searchable
            && ui.tree.popup_controls.get(&anchor).is_some_and(|&popup| {
                ui.tree
                    .focused
                    .is_some_and(|id| ui.tree.contains_node(popup, id))
            });
        if let Some(input) = input.filter(|input| {
            !disabled && !(matches!(input, SelectInput::Close) && focus_inside_popup)
        }) {
            if state.previewing {
                state.previewing = false;
                state.set_open(false, committed);
            }
            let before = (state.open, state.active);
            let committed = if searchable { None } else { committed };
            chosen = state.input(input, committed, self.options);
            if before != (state.open, state.active) {
                ui.request_rebuild();
            }
        }

        let old_focus = ui
            .tree
            .pod(anchor)
            .widget
            .as_deref()
            .and_then(|widget| widget.as_any().downcast_ref::<Trigger>())
            .and_then(Trigger::active);
        let direction = ui
            .env::<plico::Direction>()
            .copied()
            .unwrap_or(plico::Direction::Ltr);
        let mut open = state.open;
        let focus_search = open && !state.previewing && !was_open;
        let mut search_editor = None;
        let details = Portal {
            label: &self.label,
            place: Placement {
                anchor,
                target: None,
                points: [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                direction,
                width,
                height_limit: if searchable { 280. } else { f32::INFINITY },
                gap: if self.stretch_glass {
                    12.
                } else if self.checkmarks {
                    4.
                } else {
                    space
                },
                margin: 8.,
            },
            role: SemanticRole::ListBox,
            motion: self.motion,
            keyboard: None,
        }
        .show_configured(
            ui,
            &mut open,
            if state.previewing {
                PopupAccess::Preview
            } else {
                PopupAccess::PreserveFocus
            },
            self.material,
            PanelGeometry::stretch_glass(self.stretch_glass).fit_width(intrinsic),
            |ui| {
                let search = self
                    .search
                    .take()
                    .map(|query| search::show(ui, state, self.options, query, focus_search));
                search_editor = search.as_ref().map(|result| result.editor);
                let entries = search
                    .as_ref()
                    .map_or(Options::All(self.options), |result| {
                        Options::Filtered(&result.options)
                    });
                let (active_node, choice) = options_panel(
                    ui,
                    entries,
                    state,
                    self.value,
                    self.checkmarks,
                    space,
                    self.stretch_glass,
                );
                let choice = choice.or_else(|| search.as_ref().and_then(|result| result.choice));
                let dismissed = search.is_some_and(|result| result.dismissed);
                ((active_node, choice), dismissed || choice.is_some())
            },
        );

        state.open = open;
        let (node, picked) = details.unwrap_or_default();
        chosen = chosen.or(picked);
        let active = node.filter(|_| state.open && !state.previewing);
        if let Some(trigger) = ui
            .tree
            .pod_mut(anchor)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<Trigger>())
        {
            trigger.highlight(
                active,
                search_editor.filter(|_| state.open && !state.previewing),
            );
        }
        let viewport = ui.viewport_size();
        let viewport_changed = std::mem::replace(&mut state.viewport, viewport) != viewport;
        if let Some(active) = active
            && (Some(active) != old_focus || viewport_changed)
        {
            ui.reveal_in_scroll(active);
        }
        if let Some(option) =
            chosen.and_then(|key| self.options.iter().find(|item| item.key == key))
            && *self.value != option.value
        {
            *self.value = option.value.clone();
            ui.request_rebuild();
            true
        } else {
            false
        }
    }
}

enum Options<'a, T> {
    All(&'a [SelectOption<'a, T>]),
    Filtered(&'a [&'a SelectOption<'a, T>]),
}

impl<T> Options<'_, T> {
    fn len(&self) -> usize {
        match self {
            Self::All(items) => items.len(),
            Self::Filtered(items) => items.len(),
        }
    }

    fn get(&self, index: usize) -> &SelectOption<'_, T> {
        match self {
            Self::All(items) => &items[index],
            Self::Filtered(items) => items[index],
        }
    }
}

fn options_panel<T: PartialEq>(
    ui: &mut Ui<'_>,
    options: Options<'_, T>,
    state: &mut State,
    value: &T,
    checkmarks: bool,
    space: f32,
    glass: bool,
) -> (Option<NodeId>, Option<Key>) {
    let mut hovered = None;
    let mut active_node = None;
    let mut chosen = None;
    let mut commanded = None;
    let (list, _) = column().width_full().show_id(ui, |ui| {
        let radius = f32::from(ui.theme().metrics.radius);
        for index in 0..options.len() {
            let option = options.get(index);
            ui.keyed(option.key, |ui| {
                let active = state.active == Some(option.key);
                let color = if active {
                    Color::OnAccent
                } else {
                    Color::Foreground
                };
                let button = button_base(option.label)
                    .select_option(index, options.len())
                    .selected(active)
                    .disabled(option.disabled)
                    .width_full()
                    .padding_x(10.)
                    .padding_y(6.)
                    .radius(radius)
                    .background(if active {
                        Color::Accent
                    } else {
                        Color::Surface
                    });
                let button = if glass {
                    button.height(40.).padding_y(0.).radius(18.)
                } else {
                    button
                };
                let (id, response) = button.show_children_id(ui, |ui| {
                    row()
                        .gap(space * 2.)
                        .width_full()
                        .align(Align::Center)
                        .show(ui, |ui| {
                            if checkmarks {
                                if &option.value == value {
                                    icon(&plico::icons::CHECK)
                                        .size(16., 16.)
                                        .color(color)
                                        .show(ui);
                                } else {
                                    box_().width(16.).show(ui);
                                }
                            }
                            text(option.label)
                                .grow(1.)
                                .ellipsis(true)
                                .color(if option.disabled { Color::Muted } else { color })
                                .semantic_hidden()
                                .show(ui);
                        });
                });
                if active {
                    active_node = Some(id);
                }
                if response.response.hovered() && !option.disabled {
                    hovered = Some(option.key);
                }
                if ui.tree.option_focus == Some(id) {
                    ui.tree.option_focus = None;
                    if !option.disabled {
                        commanded = Some(option.key);
                    }
                }
                if response.response.clicked() {
                    chosen = Some(option.key);
                }
            });
        }
    });
    if glass {
        super::popup::register_popup_rows(ui, list);
    }
    let entered = (hovered != state.hovered).then_some(hovered).flatten();
    state.hovered = hovered;
    if let Some(key) = commanded
        .or(entered)
        .filter(|key| Some(*key) != state.active)
    {
        state.active = Some(key);
        ui.request_rebuild();
    }
    (active_node, chosen)
}

/// Declare a selection field. A value changes only when the user commits an option.
pub fn select<'a, T>(
    label: impl Into<Cow<'a, str>>,
    value: &'a mut T,
    options: &'a [SelectOption<'a, T>],
) -> Select<'a, T> {
    Select {
        label: label.into(),
        value,
        options,
        placeholder: Cow::Borrowed(""),
        material: None,
        stretch_glass: false,
        preview_token: None,
        width: None,
        checkmarks: false,
        disabled: false,
        motion: Motion::Quick,
        search: None,
        key: None,
    }
}
