//! Vertically virtualized grid with keyboard navigation and type-to-select,
//! following MyGO ui/gridview.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.

use std::hash::Hash;

use plico::{KeyEvent, Track, widgets::PrefixSearch};
use plico_renderer::SemanticRole;

use crate::{
    Align, Color, Length, Ui,
    style::BoxStyle,
    widgets::{button_base, grid, scroll},
};

use super::collection_surface::{CollectionNavigation, CollectionSurface};
use super::virtual_list::{fixed_row_spacer, fixed_row_window};

#[derive(Default)]
struct GridNavState {
    count: usize,
    columns: usize,
    cursor: Option<usize>,
    labels: Vec<String>,
    pending_select: Option<usize>,
    search: PrefixSearch,
}

impl GridNavState {
    fn handle_key(&mut self, key: &str, now: std::time::Duration) -> Option<usize> {
        if self.count == 0 {
            return None;
        }
        let cols = self.columns.max(1);
        let last = self.count - 1;
        let next = match key {
            "ArrowRight" => self.cursor.map_or(0, |i| (i + 1).min(last)),
            "ArrowLeft" => self.cursor.map_or(0, |i| i.saturating_sub(1)),
            "ArrowDown" => self.cursor.map_or(0, |i| (i + cols).min(last)),
            "ArrowUp" => self.cursor.map_or(0, |i| i.saturating_sub(cols)),
            "Home" => 0,
            "End" => last,
            typed => {
                self.search
                    .find(typed, now, self.cursor, self.labels.len(), |i, prefix| {
                        self.labels[i].to_ascii_lowercase().starts_with(prefix)
                    })?
            }
        };
        self.cursor = Some(next);
        self.pending_select = Some(next);
        Some(next)
    }
}

impl CollectionNavigation for GridNavState {
    fn key_down(&mut self, event: &KeyEvent, now: std::time::Duration) -> bool {
        self.handle_key(&event.key, now).is_some()
    }
}

/// Owned vertically virtualized grid builder with keyboard navigation and type-to-select.
#[must_use = "call .cells_labeled(...) to render"]
pub struct VirtualGridView<'s> {
    count: usize,
    min_width: f32,
    cell_height: f32,
    width: Length,
    viewport_height: f32,
    gap: f32,
    aria_label: String,
    selected: Option<&'s mut Option<usize>>,
}

/// Declare a vertically virtualized grid with minimum cell width and fixed cell height.
pub fn virtual_grid_view(
    count: usize,
    min_width: f32,
    cell_height: f32,
) -> VirtualGridView<'static> {
    assert!(min_width.is_finite() && min_width > 0.);
    assert!(cell_height.is_finite() && cell_height > 0.);
    VirtualGridView {
        count,
        min_width,
        cell_height,
        width: Length::Percent(100.),
        viewport_height: 240.,
        gap: 8.,
        aria_label: "Grid".into(),
        selected: None,
    }
}

impl VirtualGridView<'static> {
    pub fn select<'s>(self, selected: &'s mut Option<usize>) -> VirtualGridView<'s> {
        VirtualGridView {
            count: self.count,
            min_width: self.min_width,
            cell_height: self.cell_height,
            width: self.width,
            viewport_height: self.viewport_height,
            gap: self.gap,
            aria_label: self.aria_label,
            selected: Some(selected),
        }
    }
}

impl VirtualGridView<'_> {
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.viewport_height = height;
        self
    }

    pub fn aria_label(mut self, label: impl Into<String>) -> Self {
        self.aria_label = label.into();
        self
    }

    pub fn cells_labeled<K: Hash>(
        mut self,
        ui: &mut Ui<'_>,
        key_fn: impl Fn(usize) -> K,
        label_fn: impl Fn(usize) -> String,
        mut cell_fn: impl FnMut(&mut Ui<'_>, usize),
    ) {
        let gap = self.gap;
        let style = BoxStyle {
            width: self.width,
            height: Length::Px(self.viewport_height),
            ..BoxStyle::default()
        };
        let (owner, nav_state) = ui.widget(CollectionSurface::<GridNavState>::new(
            SemanticRole::List,
            self.aria_label,
            style,
        ));

        let viewport_w = ui
            .rect_of(owner)
            .map_or(ui.viewport_width(), |r| r.width() as f32)
            .max(self.min_width);
        let columns = (((viewport_w + gap) / (self.min_width + gap)).floor() as usize).max(1);
        let row_count = self.count.div_ceil(columns);
        let row_stride = self.cell_height + gap;

        {
            let mut s = nav_state.borrow_mut();
            if let Some(pending) = s.pending_select.take()
                && let Some(sel) = self.selected.as_deref_mut()
            {
                *sel = Some(pending);
                ui.request_rebuild();
            }
            s.count = self.count;
            s.columns = columns;
            s.cursor = self.selected.as_deref().copied().flatten();
            s.labels.clear();
            for i in 0..self.count {
                s.labels.push(label_fn(i));
            }
        }

        let current_selected = self.selected.as_deref().copied().flatten();
        let reveal_row = current_selected.map(|i| i / columns);
        let mut clicked_index = None;

        ui.with_parent(owner, |ui| {
            const OVERSCAN: usize = 2;
            let window_rows = (self.viewport_height / row_stride).ceil() as usize;
            scroll()
                .reveal_item(reveal_row, row_stride)
                .width_full()
                .height(self.viewport_height)
                .show_virtual(ui, row_stride, None, |ui, first_visible, _| {
                    let window = fixed_row_window(first_visible, window_rows, row_count, OVERSCAN);
                    fixed_row_spacer(ui, window.start, row_stride);
                    for r in window.clone() {
                        grid()
                            .key(("row", r))
                            .width_full()
                            .height(self.cell_height)
                            .grid_columns(std::iter::repeat_n(Track::Fr(1.), columns))
                            .gap(gap)
                            .padding_bottom(gap)
                            .show(ui, |ui| {
                                for c in 0..columns {
                                    let index = r * columns + c;
                                    if index >= self.count {
                                        break;
                                    }
                                    let is_selected = current_selected == Some(index);
                                    let label = label_fn(index);
                                    let resp = button_base(label)
                                        .key(key_fn(index))
                                        .choice(SemanticRole::ListItem)
                                        .selected(is_selected)
                                        .width_full()
                                        .height(self.cell_height)
                                        .radius(8.)
                                        .align(Align::Center)
                                        .padding_x(8.)
                                        .background(if is_selected {
                                            Color::Selection
                                        } else {
                                            Color::Panel
                                        })
                                        .hover_background(if is_selected {
                                            Color::Selection
                                        } else {
                                            Color::ControlHover
                                        })
                                        .border(
                                            1.,
                                            if is_selected {
                                                Color::Accent
                                            } else {
                                                Color::Border
                                            },
                                        )
                                        .show_children(ui, |ui| {
                                            cell_fn(ui, index);
                                        });
                                    if resp.clicked() {
                                        clicked_index = Some(index);
                                    }
                                }
                            });
                    }
                    fixed_row_spacer(ui, row_count - window.end, row_stride);
                });
        });

        if let Some(index) = clicked_index
            && let Some(sel) = self.selected
        {
            *sel = Some(index);
            nav_state.borrow_mut().cursor = Some(index);
            ui.request_rebuild();
        }
    }
}
