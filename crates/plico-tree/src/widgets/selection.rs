//! Tabs and segmented controls share MyGO's roving focus and selection behavior.
//! Reference: ui/base.go, ui/tabs.go and ui/toggle.go, e577a4d7 (MIT; licenses/MyGo-MIT.txt).

use plico_renderer::SemanticRole;

use crate::{
    Ui,
    style::{Align, Color, Elevation, Justify},
    widgets::{button::ChoiceNavigation, button_base, row, text},
};

#[derive(Clone, Copy)]
enum Appearance {
    Underline,
    Pill,
    Segment,
}

impl Appearance {
    fn roles(self) -> (SemanticRole, SemanticRole) {
        match self {
            Self::Segment => (SemanticRole::RadioGroup, SemanticRole::RadioButton),
            Self::Underline | Self::Pill => (SemanticRole::TabList, SemanticRole::Tab),
        }
    }
}

/// Owned selector for a horizontal tab list or segmented control.
#[must_use = "call .show(ui) to render"]
pub struct Selection<'a> {
    value: &'a mut usize,
    labels: &'a [&'a str],
    disabled: &'a [usize],
    aria_label: &'a str,
    appearance: Appearance,
    equal: bool,
}

impl<'a> Selection<'a> {
    /// Label this group for assistive technology.
    pub fn aria_label(mut self, label: &'a str) -> Self {
        self.aria_label = label;
        self
    }

    /// Indices skipped by pointer and keyboard navigation.
    pub fn disabled_indices(mut self, disabled: &'a [usize]) -> Self {
        self.disabled = disabled;
        self
    }

    /// Give tabs a continuous pill track and a raised selected item.
    pub fn pill(mut self) -> Self {
        if matches!(self.appearance, Appearance::Underline) {
            self.appearance = Appearance::Pill;
        }
        self
    }

    /// Share the available width equally, truncating long labels.
    pub fn fill_equally(mut self) -> Self {
        self.equal = true;
        self
    }

    /// Render the group and report a committed change.
    #[track_caller]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        ui.scope(|ui| self.declare(ui))
    }

    fn declare(self, ui: &mut Ui<'_>) -> bool {
        let count = self.labels.len();
        if count == 0 {
            return false;
        }
        let enabled = |index| !self.disabled.contains(&index);
        let previous = *self.value;
        let selected = previous.min(count - 1);
        let selected = (selected..count)
            .chain(0..selected)
            .find(|&index| enabled(index));
        let (group_role, item_role) = self.appearance.roles();
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let radius = f32::from(metrics.radius);
        let mut track = row()
            .named_semantics(group_role, self.aria_label)
            .align(Align::Stretch)
            .shrink(0.);
        if self.equal {
            track = track.width_full();
        }
        track = match self.appearance {
            Appearance::Underline => track.gap(spacing),
            Appearance::Pill => track.padding(3.).radius(999.).background(Color::Panel),
            Appearance::Segment => track
                .gap(spacing * 0.5)
                .padding(spacing * 0.5)
                .radius(radius)
                .border(1., Color::Border)
                .background(Color::Surface),
        };

        let rtl = ui.env::<plico::Direction>() == Some(&plico::Direction::Rtl);
        let mut intent = None;
        let mut clicked = None;
        let mut ids = Vec::with_capacity(count);
        track.show(ui, |ui| {
            for slot in 0..count {
                let index = if rtl { count - 1 - slot } else { slot };
                let label = self.labels[index];
                let active = selected == Some(index);
                let mut item = button_base(label)
                    .key(index)
                    .choice(item_role, matches!(self.appearance, Appearance::Underline))
                    .selected(active)
                    .disabled(!enabled(index))
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .radius(radius);
                if self.equal {
                    item = item.width(0.).min_width(0.).grow(1.).clip(true);
                } else {
                    item = item.shrink(0.);
                }
                item = match self.appearance {
                    Appearance::Underline => item.padding_y(spacing * 2.).padding_x(spacing * 3.),
                    Appearance::Pill => {
                        let item = item.padding_y(5.).padding_x(14.).radius(999.);
                        if active {
                            item.background(Color::Surface)
                                .elevation(selection_shadow(0.15))
                        } else {
                            item.hover_background(Color::ControlHover)
                        }
                    }
                    Appearance::Segment => {
                        let item = item.padding_y(spacing * 1.5).padding_x(spacing * 3.);
                        if active {
                            item.background(Color::ControlPressed)
                                .elevation(selection_shadow(0.12))
                        } else {
                            item.hover_background(Color::ControlHover)
                        }
                    }
                };
                let (id, event) = item.show_children_id(ui, |ui| {
                    let label = text(label).ellipsis(true).semantic_hidden();
                    if matches!(self.appearance, Appearance::Underline) {
                        label
                            .weight(if active { 600 } else { 400 })
                            .color(if active {
                                Color::Foreground
                            } else {
                                Color::Muted
                            })
                            .show(ui);
                    } else {
                        label.show(ui);
                    }
                });
                ids.push(id);
                if let Some(direction) = event.response.choice_navigation {
                    intent = Some((index, direction));
                }
                if event.clicked() {
                    clicked = Some(index);
                }
            }
        });

        let moved = intent.and_then(|(index, direction)| {
            let (start, reverse) = match direction {
                ChoiceNavigation::First => (0, false),
                ChoiceNavigation::Last => (count - 1, true),
                ChoiceNavigation::Left if !rtl => ((index + count - 1) % count, true),
                ChoiceNavigation::Right if rtl => ((index + count - 1) % count, true),
                ChoiceNavigation::Up => ((index + count - 1) % count, true),
                _ => ((index + 1) % count, false),
            };
            (0..count)
                .map(|offset| {
                    if reverse {
                        (start + count - offset) % count
                    } else {
                        (start + offset) % count
                    }
                })
                .find(|&index| enabled(index))
        });
        let chosen = moved.or(clicked);
        if let Some(index) = chosen {
            let slot = if rtl { count - 1 - index } else { index };
            ui.set_focus(ids[slot]);
        }
        let next = chosen.or(selected).unwrap_or(previous.min(count - 1));
        *self.value = next;
        if next != previous {
            ui.request_rebuild();
        }
        next != previous
    }
}

fn selection_shadow(opacity: f32) -> Elevation {
    Elevation {
        contact: Some(plico::BoxShadow {
            offset_x: 0.,
            offset_y: 1.,
            blur: 2.,
            spread: 0.,
            opacity,
            color: Color::Literal(0),
        }),
        ambient: None,
    }
}

pub fn tabs<'a>(value: &'a mut usize, labels: &'a [&'a str]) -> Selection<'a> {
    Selection {
        value,
        labels,
        appearance: Appearance::Underline,
        aria_label: "",
        disabled: &[],
        equal: false,
    }
}

pub fn segmented<'a>(value: &'a mut usize, labels: &'a [&'a str]) -> Selection<'a> {
    Selection {
        appearance: Appearance::Segment,
        ..tabs(value, labels)
    }
}
