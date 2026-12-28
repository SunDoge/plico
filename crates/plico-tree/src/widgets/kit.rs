//! Standard high-level widget kit composed purely from `plico-tree` owned builders.
//!
//! Every control here uses only the core primitives (`column`, `row`, `grid`, `box_`,
//! `text`, `button`, `button_base`, `modal`, `divider`, etc.) — zero extra `Widget`
//! kinds and minimal monomorphization.

use crate::{
    BuilderExt, Component, Response, component_view,
    style::{Align, Color, Elevation},
    ui::Ui,
    widgets::{Flex, box_, button, button_base, column, control_row, grid, icon, text},
};
use plico::{Tone, Track, icons};

#[rustfmt::skip]
fn panel_frame(ui: &Ui<'_>) -> Flex {
    column().padding(16.).radius(f32::from(ui.theme().metrics.panel_radius()))
        .background(Color::Panel).border(1., Color::Border)
}

/// Bordered card panel with optional title and description.
#[derive(Default)]
#[must_use = "call .show(ui, ...) or .child(...) to render"]
pub struct Panel<'a> {
    title: Option<&'a str>,
    description: Option<&'a str>,
}

pub fn panel<'a>() -> Panel<'a> {
    Panel::default()
}

impl<'a> Panel<'a> {
    plico::builder_setters! {
        title(label: &'a str) => title = Some(label);
        description(detail: &'a str) => description = Some(detail);
    }

    child_component!(C::Response);

    #[rustfmt::skip]
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        panel_frame(ui).width_full().gap(12.).show(ui, |ui| {
            if let Some(title) = self.title {
                text(title).font_size(f32::from(ui.theme().metrics.font_size) + 2.).weight(600).show(ui);
            }
            if let Some(desc) = self.description {
                text(desc).color(Color::Muted).show(ui);
            }
            body(ui)
        }).inner
    }
}

/// Compact metric card. Mount it with `stat(...).show(ui)`.
#[rustfmt::skip]
pub fn stat<'a>(label: &'a str, value: &'a str, note: Option<&'a str>) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        panel_frame(ui).gap(6.).show(ui, |ui| {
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
            let locale = ui.inherited_localizer();
            let remove = locale.as_deref().unwrap_or_else(|| plico::english()).remove_token(label);
            button("").aria_label(remove).icon(&icons::X).icon_size(14.).text_color(Color::Muted).ghost()
                .square(28.).padding(4.).show(ui).clicked()
        });
        self
    }

    /// Returns true for a removal request.
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let radius = f32::from(ui.theme().metrics.radius);
        let padding = if self.remove_button.is_some() { 0. } else { 3. };
        control_row(6.).padding([padding, 8.]).radius(radius).background(Color::Control)
            .border(1., Color::Border).show(ui, |ui| {
                text(self.label).font_size(12.).weight(500).show(ui);
                self.remove_button.is_some_and(|show| show(ui, self.label))
            }).inner
    }
}

leaf_component!(Tag<'_> => bool);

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
                        icon(&icons::CHECK).square(size).color(Color::Accent).show(ui);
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
        column().width_full().padding(28.).gap(12.).center().show(ui, |ui| {
            text(title).font_size(title_size).weight(650).show(ui);
            text(description).color(Color::Muted).show(ui);
            action.is_some_and(|label| button(label).primary().show(ui).clicked())
        }).inner
    })
}

fn disclosure_prefix(ui: &mut Ui<'_>, open: Option<bool>) {
    let icon = match open {
        Some(true) => "▾ ",
        Some(false) => "▸ ",
        None => "  ",
    };
    text(icon).font_size(12.).color(Color::Muted).show(ui);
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
        let expanded = open.as_deref().copied();
        column().width_full().gap(2.).show(ui, |ui| {
            let response = button_base(label).selected(selected).width_full().padding([5., 8.])
                .padding_left(8. + depth as f32 * 16.).radius(6.)
                .background(if selected { Color::Selection } else { Color::Panel })
                .hover_background(Color::ControlHover).align(Align::Center).show_children(ui, |ui| {
                    disclosure_prefix(ui, expanded);
                    text(label).font_size(13.).weight(if selected { 600 } else { 400 })
                        .color(if selected { Color::Accent } else { Color::Foreground }).show(ui);
                }).response;
            if let Some(flag) = open {
                response.toggle_on_click(ui, flag);
            }
            if expanded == Some(true) {
                children(ui);
            }
            response.clicked()
        }).inner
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

fn table_grid(columns: &[TableColumn<'_>], padding: f32) -> super::Grid {
    grid()
        .width_full()
        .grid_columns(columns.iter().map(|c| Track::Fr(c.weight)))
        .gap(12.)
        .padding([padding, 12.])
}

/// Aligned table header row.
#[rustfmt::skip]
pub fn table_header<'a>(columns: &'a [TableColumn<'a>]) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        table_grid(columns,8.).background(Color::Control).show(ui, |ui| {
            for (i, col) in columns.iter().enumerate() {
                text(col.label).key(i).font_size(12.).weight(650).color(Color::Muted).show(ui);
            }
        });
    })
}

/// Shared body row for tables and hierarchical outlines.
pub struct TableRow<'a> {
    button: super::Button<'a>,
    columns: &'a [TableColumn<'a>],
    cells: &'a [&'a str],
    selected: bool,
    outline: Option<(usize, Option<&'a mut bool>)>,
}

pub fn table_row<'a>(
    key: impl std::hash::Hash,
    columns: &'a [TableColumn<'a>],
    cells: &'a [&'a str],
) -> TableRow<'a> {
    TableRow {
        button: button_base(cells.first().copied().unwrap_or("")).key(key),
        columns,
        cells,
        selected: false,
        outline: None,
    }
}

impl<'a> TableRow<'a> {
    plico::builder_setters! {
        selected(selected:bool);
        /// Indent the label. Pass an expansion flag for branches, None for leaves.
        outline(depth:usize, open:Option<&'a mut bool>) => outline = Some((depth,open));
    }
}

impl Component for TableRow<'_> {
    type Response = Response;
    #[rustfmt::skip]
    fn show(self, ui: &mut Ui<'_>) -> Response {
        let selected = self.selected;
        let outlined = self.outline.is_some();
        let response = self.button.selected(selected).width_full().padding(0.)
            .background(if selected { Color::Selection } else { Color::Panel })
            .hover_background(Color::ControlHover).show_children(ui, |ui| {
                table_grid(self.columns, if outlined { 7. } else { 8. }).show(ui, |ui| {
                    for (i, &cell) in self.cells.iter().enumerate() {
                        let label = text(cell).font_size(13.);
                        if i == 0
                            && let Some((depth, open)) = &self.outline
                        {
                            control_row(4.).key(i).padding_left(*depth as f32 * 16.).show(ui, |ui| {
                                disclosure_prefix(ui, open.as_deref().copied());
                                label.weight(if selected { 600 } else { 400 }).show(ui);
                            });
                        } else {
                            label.key(i).when(outlined, |t| t.color(Color::Muted)).show(ui);
                        }
                    }
                });
            }).response;
        if let Some((_, Some(open))) = self.outline {
            response.toggle_on_click(ui, open);
        }
        response
    }
}

/// Floating toast notification pill.
#[rustfmt::skip]
pub fn toast(ui: &mut Ui<'_>, tone: Tone, message: &str) {
    let accent = tone.color();
    ui.scope(|ui| {
        control_row(8.).padding([10., 14.]).radius(10.).background(Color::Panel).border(1., accent)
            .elevation(Elevation::FLOATING).show(ui, |ui| {
                box_().square(8.).radius(4.).corner_smoothing(0.).background(accent).show(ui);
                text(message).font_size(13.).weight(500).show(ui);
            });
    });
}

/// Rounded loading placeholder, with an optional shimmer driven by the UI clock.
#[rustfmt::skip]
pub fn skeleton(ui: &mut Ui<'_>, width: f32, height: f32, animated: bool) {
    let animated = animated && !ui.reduced_motion();
    let color = ui.theme().resolve(Color::Border);
    let values = [
        ((color >> 16) & 255) as f32 / 255.,
        ((color >> 8) & 255) as f32 / 255.,
        (color & 255) as f32 / 255.,
        f32::from(animated),
    ];
    super::shader(&plico::ShaderAsset::SKELETON).size(width, height).radius(4.).clip(true).animated(animated)
        .values(&values).show(ui).expect("valid skeleton shimmer WGSL");
}
