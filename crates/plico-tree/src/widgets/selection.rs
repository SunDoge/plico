//! Tabs and segmented controls share MyGO's roving focus and selection behavior.
//! Reference: ui/base.go, ui/tabs.go and ui/toggle.go, e577a4d7 (MIT; licenses/MyGo-MIT.txt).

use plico::Direction;
use plico_renderer::SemanticRole;

use crate::{
    DirtyFlags, Ui,
    style::{Align, Color, Elevation, Justify},
    widgets::{Button, Flex, box_, button::ChoiceNavigation, button_base, column, row, text},
};

mod glass_tabs;
pub(super) mod underline;

#[derive(Clone, Copy)]
enum Appearance {
    Underline,
    Pill,
    Segment,
    Radio { horizontal: bool },
}

impl Appearance {
    fn roles(self) -> (SemanticRole, SemanticRole) {
        match self {
            Self::Segment | Self::Radio { .. } => {
                (SemanticRole::RadioGroup, SemanticRole::RadioButton)
            }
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
    glass_width: Option<f32>,
    custom_underline: bool,
}

impl<'a> Selection<'a> {
    plico::builder_setters! {
        /// Label this group for assistive technology.
        aria_label(label: &'a str);
        /// Indices skipped by pointer and keyboard navigation.
        disabled_indices(disabled: &'a [usize]) => disabled = disabled;
    }

    /// Give tabs a continuous pill track and a raised selected item.
    pub fn pill(mut self) -> Self {
        if matches!(self.appearance, Appearance::Underline) {
            self.appearance = Appearance::Pill;
        }
        self
    }

    pub(super) fn glass_pill(mut self, tab_width: f32) -> Self {
        self.glass_width = Some(tab_width.max(32.));
        self
    }

    /// Place a radio group in a row. Other selectors already use rows.
    pub fn horizontal(mut self) -> Self {
        if matches!(self.appearance, Appearance::Radio { .. }) {
            self.appearance = Appearance::Radio { horizontal: true };
        }
        self
    }

    /// Keep the shared, paint-only sliding indicator with custom tab content.
    pub fn with_underline(mut self) -> Self {
        self.custom_underline = true;
        self
    }

    /// Share the available width equally, truncating long labels.
    pub fn fill_equally(mut self) -> Self {
        self.equal = true;
        self
    }

    /// Render the themed group and report a committed change.
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let theme = *ui.theme();
        let metrics = theme.metrics;
        let spacing = f32::from(metrics.spacing);
        let appearance = self.appearance;
        let direction = ui.env::<Direction>().copied().unwrap_or(Direction::Ltr);
        let track = match appearance {
            Appearance::Underline => row().gap(spacing),
            Appearance::Pill => row().padding(3.).radius(999.).background(Color::Panel),
            Appearance::Segment => segment_track(theme),
            Appearance::Radio { horizontal: true } => row().gap(spacing * 2.),
            Appearance::Radio { horizontal: false } => column().gap(spacing * 2.),
        };
        let track = if self.glass_width.is_some() {
            let contrast = if ui.theme().surface & 255 < 128 {
                0.08
            } else {
                0.05
            };
            row()
                .height(48.)
                .padding(4.)
                .gap(4.)
                .radius(24.)
                .background(ui.theme().with_alpha(Color::Foreground, contrast))
        } else {
            track
        };
        let track = if self.equal {
            track.width_full()
        } else {
            track
        };
        let glass_width = self.glass_width;
        let underline = glass_width.is_none() && matches!(appearance, Appearance::Underline);
        ui.scope(|ui| {
            self.declare(
                ui,
                track,
                &mut |item, active| {
                    if let Some(width) = glass_width {
                        item.width(width)
                            .height(40.)
                            .radius(20.)
                            .track_horizontal_drag()
                    } else {
                        themed_item(item, appearance, active, theme, direction)
                    }
                },
                &mut |ui, label, active| {
                    if glass_width.is_some() {
                        text(label)
                            .font_size(14.)
                            .weight(600)
                            .ellipsis(true)
                            .semantic_hidden()
                            .color(if active {
                                Color::Foreground
                            } else {
                                Color::Muted
                            })
                            .show(ui);
                    } else {
                        themed_label(ui, label, appearance, active, spacing);
                    }
                },
                underline,
            )
        })
    }

    /// Supply the track, item style, and item content while keeping standard
    /// selection, disabled handling, accessibility, and keyboard navigation.
    /// An equal distribution uses the width set by the custom track.
    pub fn show_custom(
        self,
        ui: &mut Ui<'_>,
        track: Flex,
        mut item: impl FnMut(Button<'a>, bool) -> Button<'a>,
        mut content: impl FnMut(&mut Ui<'_>, &'a str, bool),
    ) -> bool {
        let underline = self.custom_underline;
        ui.scope(|ui| self.declare(ui, track, &mut item, &mut content, underline))
    }

    fn declare(
        self,
        ui: &mut Ui<'_>,
        track: Flex,
        style_item: &mut dyn FnMut(Button<'a>, bool) -> Button<'a>,
        content: &mut dyn FnMut(&mut Ui<'_>, &'a str, bool),
        underline: bool,
    ) -> bool {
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
        let track = track
            .named_semantics(group_role, self.aria_label)
            .align(Align::Stretch)
            .shrink(0.);
        let rtl = ui.env::<Direction>() == Some(&Direction::Rtl);
        let reverse_display =
            rtl && !matches!(self.appearance, Appearance::Radio { horizontal: false });
        let display_index = |index| {
            if reverse_display {
                count - 1 - index
            } else {
                index
            }
        };
        let mut intent = None;
        let mut clicked = None;
        let mut ids = Vec::with_capacity(count);
        let (track_id, track) = track.show_id(ui, |ui| {
            let lens = self.glass_width.map(|width| {
                glass_tabs::Lens::sample(ui, width, count, selected.map(display_index))
            });
            if let Some(lens) = &lens {
                lens.background(ui);
            }
            for slot in 0..count {
                let index = display_index(slot);
                let label = self.labels[index];
                let active = selected == Some(index);
                let item = button_base(label).center();
                let mut item = style_item(item, active)
                    .key(index)
                    .choice(item_role)
                    .selected(active)
                    .disabled(!enabled(index));
                if self.equal {
                    item = item.width(0.).min_width(0.).grow(1.).clip(true);
                } else {
                    item = item.shrink(0.);
                }
                let (id, event) = item.show_children_id(ui, |ui| content(ui, label, active));
                ids.push(id);
                if let Some(direction) = event.response.choice_navigation {
                    intent = Some((index, direction));
                }
                if event.clicked() {
                    clicked = Some(index);
                }
            }
            if let Some(lens) = &lens {
                lens.overlay(ui);
            }
            let release = lens.and_then(|lens| lens.released);
            let indicator = &mut ui
                .current_widget_mut::<super::flex::FlexWidget>()
                .expect("selection track is a Flex")
                .underline;
            let paint_changed = if underline {
                let target = selected.map(|index| ids[display_index(index)]);
                indicator
                    .get_or_insert_with(Default::default)
                    .set_target(target)
            } else {
                indicator.take().is_some()
            };
            (paint_changed, release)
        });
        if track.inner.0 {
            ui.tree.mark_dirty(track_id, DirtyFlags::PAINT);
        }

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
        let dropped = track.inner.1.and_then(|target| {
            (0..count)
                .filter(|&index| enabled(index))
                .min_by_key(|&index| display_index(index).abs_diff(target))
        });
        let chosen = moved.or(dropped).or(clicked);
        if let Some(index) = chosen {
            ui.set_focus(ids[display_index(index)]);
        }
        let next = chosen.or(selected).unwrap_or(previous.min(count - 1));
        *self.value = next;
        if next != previous {
            ui.request_rebuild();
        }
        next != previous
    }
}

/// The standard segmented surface for custom, value-keyed groups.
pub fn segment_track(theme: plico::Theme) -> Flex {
    let metrics = theme.metrics;
    let inset = f32::from(metrics.spacing) * 0.5;
    row()
        .gap(inset)
        .padding(inset)
        .radius(f32::from(metrics.radius))
        .background(if metrics.desktop_chrome && theme.is_dark() {
            Color::Panel
        } else {
            Color::Selection
        })
}

/// Style a button inside a segment track without changing its semantic role.
pub fn segment_button(item: Button<'_>, active: bool, theme: plico::Theme) -> Button<'_> {
    let metrics = theme.metrics;
    let spacing = f32::from(metrics.spacing);
    let inset = spacing * 0.5;
    let item = item
        .selected(active)
        .center()
        .radius((f32::from(metrics.radius) - inset).max(0.))
        .min_height(metrics.control_interior(inset))
        .padding_y(metrics.nested_control_inset(spacing, inset))
        .padding_x(spacing * if metrics.desktop_chrome { 1.5 } else { 3. })
        .pressed_background(Color::ControlPressed);
    if active {
        let face = if metrics.desktop_chrome && theme.is_dark() {
            theme.blend(Color::Panel, Color::Foreground, 0.26)
        } else {
            Color::Panel
        };
        item.background(face).elevation(selection_shadow(0.12))
    } else {
        item.hover_background(Color::ControlHover)
    }
}

fn themed_item(
    item: Button<'_>,
    appearance: Appearance,
    active: bool,
    theme: plico::Theme,
    direction: Direction,
) -> Button<'_> {
    let metrics = theme.metrics;
    let spacing = f32::from(metrics.spacing);
    let inset = match appearance {
        Appearance::Pill => 3.,
        _ => 0.,
    };
    let item = item
        .radius((f32::from(metrics.radius) - inset).max(0.))
        .min_height(metrics.control_interior(inset));
    let padding = |preferred| metrics.nested_control_inset(preferred, inset);
    match appearance {
        Appearance::Radio { .. } => item
            .direction(direction)
            .justify(Justify::Start)
            .gap(spacing * 2.)
            .padding_x(spacing)
            .padding_y(padding(spacing))
            .hover_background(Color::ControlHover),
        Appearance::Underline => item
            .padding_y(padding(spacing * 2.))
            .padding_x(spacing * 3.),
        Appearance::Pill => {
            let item = item.padding_y(padding(5.)).padding_x(14.).radius(999.);
            if active {
                item.background(Color::Surface)
                    .elevation(selection_shadow(0.15))
            } else {
                item.hover_background(Color::ControlHover)
            }
        }
        Appearance::Segment => segment_button(item, active, theme),
    }
}

#[rustfmt::skip]
fn themed_label(ui: &mut Ui<'_>, label: &str, appearance: Appearance, active: bool, spacing: f32) {
    if matches!(appearance, Appearance::Radio { .. }) {
        let diameter = spacing * 4.;
        let dot = box_().circle(diameter).center();
        let dot = if active {
            dot.background(Color::Accent)
        } else {
            dot.background(Color::Surface).border(1., Color::Border)
        };
        dot.with(ui, |ui| {
            if active {
                let mark = spacing * 1.5;
                box_().circle(mark).background(Color::OnAccent).show(ui);
            }
        });
    }
    let label = text(label).line_height(f32::from(ui.theme().metrics.font_size) + 3.).ellipsis(true).semantic_hidden();
    if matches!(appearance, Appearance::Underline) {
        label.weight(500).color(if active { Color::Foreground } else { Color::Muted }).show(ui);
    } else {
        label.show(ui);
    }
}

pub(super) fn selection_shadow(opacity: f32) -> Elevation {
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
        glass_width: None,
        custom_underline: false,
    }
}

pub fn segmented<'a>(value: &'a mut usize, labels: &'a [&'a str]) -> Selection<'a> {
    Selection {
        appearance: Appearance::Segment,
        ..tabs(value, labels)
    }
}

/// A radio group with a single Tab stop and arrow-key selection.
pub fn radio_group<'a>(value: &'a mut usize, labels: &'a [&'a str]) -> Selection<'a> {
    Selection {
        appearance: Appearance::Radio { horizontal: false },
        ..tabs(value, labels)
    }
}
