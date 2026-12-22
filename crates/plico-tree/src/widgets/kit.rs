//! Standard high-level widget kit composed purely from `plico-tree` owned builders.
//!
//! Every control here uses only the core primitives (`column`, `row`, `grid`, `box_`,
//! `text`, `button`, `button_base`, `modal`, `divider`, etc.) — zero extra `Widget`
//! kinds and minimal monomorphization.

use std::rc::Rc;

use crate::{
    Component, component_view,
    style::{Align, Color, Elevation, Justify},
    ui::Ui,
    widgets::{box_, button, button_base, column, grid, icon, row, text},
};
use plico::{Localizer, Tone, Track, icons};

/// Bordered card panel with optional title and description.
#[rustfmt::skip]
pub fn panel<'a, R: 'a>(
    title: Option<&'a str>,
    description: Option<&'a str>,
    body: impl FnOnce(&mut Ui<'_>) -> R + 'a,
) -> impl Component<Response = R> + 'a {
    component_view(move |ui| {
        column().width_full().padding(16.).gap(12.).radius(f32::from(ui.theme().metrics.panel_radius())).background(Color::Panel).border(1., Color::Border)
            .show(ui, |ui| {
                if let Some(title) = title {
                    text(title).font_size(f32::from(ui.theme().metrics.font_size) + 2.).weight(600).show(ui);
                }
                if let Some(desc) = description {
                    text(desc).color(Color::Muted).show(ui);
                }
                body(ui)
            }).inner
    })
}

/// Compact metric card. Mount it with `stat(...).show(ui)`.
#[rustfmt::skip]
pub fn stat<'a>(label: &'a str, value: &'a str, note: Option<&'a str>) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        column().padding(16.).gap(6.).radius(f32::from(ui.theme().metrics.panel_radius())).background(Color::Panel).border(1., Color::Border).show(ui, |ui| {
            text(label).font_size(f32::from(ui.theme().metrics.label_size)).weight(600).color(Color::Muted).show(ui);
            text(value).font_size(f32::from(ui.theme().metrics.title_size)).weight(700).show(ui);
            if let Some(note) = note {
                text(note).font_size(f32::from(ui.theme().metrics.label_size)).color(Color::Muted).show(ui);
            }
        });
    })
}

/// A tag with an optional removal action.
#[must_use = "call .show(ui) to render"]
pub struct Tag<'a> {
    label: &'a str,
    remove_button: Option<fn(&mut Ui<'_>, &str) -> bool>,
}

pub fn tag(label: &str) -> Tag<'_> {
    Tag {
        label,
        remove_button: None,
    }
}

impl Tag<'_> {
    #[rustfmt::skip]
    pub fn removable(mut self) -> Self {
        self.remove_button = Some(|ui, label| {
            let locale = ui.env::<Rc<dyn Localizer>>().cloned();
            let remove = locale.as_deref().unwrap_or_else(|| plico::english()).remove_token(label);
            button("").aria_label(remove).icon(&icons::X).icon_size(14.).text_color(Color::Muted).ghost()
                .size(28., 28.).padding(4.).show(ui).clicked()
        });
        self
    }

    /// Returns true for a removal request.
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let radius = f32::from(ui.theme().metrics.radius);
        let padding = if self.remove_button.is_some() { 0. } else { 3. };
        row().padding_x(8.).padding_y(padding).gap(6.).radius(radius).align(Align::Center).background(Color::Control)
            .border(1., Color::Border).show(ui, |ui| {
                text(self.label).font_size(12.).weight(500).show(ui);
                self.remove_button.is_some_and(|show| show(ui, self.label))
            }).inner
    }
}

/// Selectable pill chip; returns true when the user activates it.
/// Visual reference: CUI src/cui_controls.c, 6e6b3532 (MIT, licenses/CUI-MIT.txt).
#[rustfmt::skip]
pub fn chip(label: &str, selected: bool) -> impl Component<Response = bool> + '_ {
    component_view(move |ui| {
        let metrics = ui.theme().metrics;
        let height = f32::from(metrics.control_small());
        let size = f32::from(metrics.icon_small());
        button_base(label).selected(selected).toggle_state(selected).align(Align::Center).capsule(height).min_width(0.)
            .gap(6.).padding_x(f32::from(metrics.space(3)))
            .background(if selected { Color::Selection } else { Color::Panel })
            .hover_background(if selected { Color::Selection } else { Color::ControlHover })
            .pressed_background(if selected { Color::Selection } else { Color::ControlPressed }).border(1.,
                if selected { Color::Focus } else { Color::Border }).show_children(ui, |ui| {
                    if selected {
                        icon(&icons::CHECK).size(size, size).color(Color::Accent).show(ui);
                    }
                    text(label).font_size(f32::from(metrics.label_size)).weight(if selected { 600 } else { 500 })
                        .color(if selected { Color::Accent } else { Color::Foreground }).semantic_hidden().show(ui);
                }).clicked()
    })
}

/// Centered empty-state content. Returns true for the optional action.
#[rustfmt::skip]
pub fn empty_state<'a>(title: &'a str, description: &'a str, action: Option<&'a str>) -> impl Component<Response = bool> + 'a {
    component_view(move |ui| {
        let title_size = f32::from(ui.theme().metrics.font_size) + 4.;
        column().width_full().padding(28.).gap(12.).align(Align::Center).justify(Justify::Center).show(ui, |ui| {
            text(title).font_size(title_size).weight(650).show(ui);
            text(description).color(Color::Muted).show(ui);
            action.is_some_and(|label| button(label).primary().show(ui).clicked())
        }).inner
    })
}

/// Hierarchical tree item row with optional disclosure toggle and nested children.
#[rustfmt::skip]
pub fn tree_item(
    ui: &mut Ui<'_>,
    label: &str,
    selected: bool,
    open: Option<&mut bool>,
    depth: usize,
    children: impl FnOnce(&mut Ui<'_>),
) -> bool {
    ui.scope(|ui| {
        let mut clicked = false;
        let indent = depth as f32 * 16.;
        let (has_children, is_open) = match &open {
            Some(flag) => (true, **flag),
            None => (false, false),
        };
        column().width_full().gap(2.).show(ui, |ui| {
            let prefix = if has_children {
                if is_open { "▾ " } else { "▸ " }
            } else {
                "  "
            };
            if button_base(label).selected(selected).width_full().padding_left(8. + indent).padding_right(8.)
                .padding_y(5.).radius(6.).background(if selected { Color::Selection } else { Color::Panel })
                .hover_background(Color::ControlHover).align(Align::Center).show_children(ui, |ui| {
                    text(prefix).font_size(12.).color(Color::Muted).show(ui);
                    text(label).font_size(13.).weight(if selected { 600 } else { 400 })
                        .color(if selected { Color::Accent } else { Color::Foreground }).show(ui);
                }).clicked()
            {
                clicked = true;
                if let Some(flag) = open {
                    *flag = !*flag;
                }
            }
            if has_children && is_open {
                children(ui);
            }
        });
        clicked
    })
}

/// Column descriptor for [`table_header`] and [`table_row`].
#[derive(Clone, Copy, Debug)]
pub struct TableColumn<'a> {
    pub label: &'a str,
    pub weight: f32,
}

impl<'a> TableColumn<'a> {
    pub const fn new(label: &'a str, weight: f32) -> Self {
        Self { label, weight }
    }
}

/// Aligned table header row.
#[rustfmt::skip]
pub fn table_header(ui: &mut Ui<'_>, columns: &[TableColumn<'_>]) {
    ui.scope(|ui| {
        let tracks = columns.iter().map(|c| Track::Fr(c.weight));
        grid().width_full().grid_columns(tracks).gap(12.).padding_x(12.).padding_y(8.)
            .background(Color::Control).show(ui, |ui| {
                for (i, col) in columns.iter().enumerate() {
                    text(col.label).key(i).font_size(12.).weight(650).color(Color::Muted).show(ui);
                }
            });
    });
}

/// Aligned table body row; returns `true` when clicked.
#[rustfmt::skip]
pub fn table_row(
    ui: &mut Ui<'_>,
    key: impl std::hash::Hash,
    selected: bool,
    columns: &[TableColumn<'_>],
    cells: &[&str],
) -> bool {
    ui.keyed(key, |ui| {
        let tracks = columns.iter().map(|c| Track::Fr(c.weight));
        let label = cells.first().copied().unwrap_or("");
        button_base(label).selected(selected).width_full().padding(0.)
            .background(if selected { Color::Selection } else { Color::Panel })
            .hover_background(Color::ControlHover).show_children(ui, |ui| {
                grid().width_full().grid_columns(tracks).gap(12.).padding_x(12.).padding_y(8.).show(ui, |ui| {
                    for (i, &cell) in cells.iter().enumerate() {
                        text(cell).key(i).font_size(13.).show(ui);
                    }
                });
            }).clicked()
    })
}

/// Floating toast notification pill.
#[rustfmt::skip]
pub fn toast(ui: &mut Ui<'_>, tone: Tone, message: &str) {
    let accent = tone.color();
    ui.scope(|ui| {
        row().padding_x(14.).padding_y(10.).gap(8.).radius(10.).background(Color::Panel).border(1., accent)
            .elevation(Elevation::FLOATING).align(Align::Center).show(ui, |ui| {
                box_().width(8.).height(8.).radius(4.).corner_smoothing(0.).background(accent).show(ui);
                text(message).font_size(13.).weight(500).show(ui);
            });
    });
}

/// Rounded loading placeholder, with an optional shimmer driven by the UI clock.
pub fn skeleton(ui: &mut Ui<'_>, width: f32, height: f32, animated: bool) {
    let animated = animated && !ui.display_preferences().reduce_motion;
    let color = ui.theme().resolve(Color::Border);
    let values = [
        ((color >> 16) & 255) as f32 / 255.,
        ((color >> 8) & 255) as f32 / 255.,
        (color & 255) as f32 / 255.,
        f32::from(animated),
    ];
    super::shader(&plico::ShaderAsset::SKELETON)
        .size(width, height)
        .radius(4.)
        .clip(true)
        .animated(animated)
        .values(&values)
        .show(ui)
        .expect("valid skeleton shimmer WGSL");
}
