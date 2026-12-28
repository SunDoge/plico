//! Vertically virtualized grid with keyboard navigation and type-to-select,
//! following MyGO ui/gridview.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.

use crate::widget::prelude::*;
use plico::{KeyEvent, widgets::PrefixSearch};

use super::collection_surface::{CollectionNavigation, CollectionSurface};
use super::{EachSource, button_base, each, grid};

enum Navigation {
    Step(isize),
    Home,
    End,
    Type(char, Duration),
}

#[derive(Default)]
struct GridNavState {
    columns: usize,
    pending: Vec<Navigation>,
    search: PrefixSearch,
}

impl CollectionNavigation for GridNavState {
    fn key_down(&mut self, event: &KeyEvent, now: Duration) -> bool {
        if self.columns == 0 {
            return false;
        }
        let command = match event.key.as_str() {
            "ArrowRight" => Navigation::Step(1),
            "ArrowLeft" => Navigation::Step(-1),
            "ArrowDown" => Navigation::Step(self.columns as isize),
            "ArrowUp" => Navigation::Step(-(self.columns as isize)),
            "Home" => Navigation::Home,
            "End" => Navigation::End,
            _ => match PrefixSearch::character(&event.key) {
                Some(ch) => Navigation::Type(ch, now),
                None => return false,
            },
        };
        self.pending.push(command);
        true
    }
}

impl GridNavState {
    // Resolve keyboard input in declaration order while the borrowed source is
    // available. Ordinary frames only need labels for the visible window.
    fn navigate(
        &mut self,
        count: usize,
        columns: usize,
        mut cursor: Option<usize>,
        label: impl Fn(usize) -> String,
    ) -> Option<usize> {
        self.columns = if count == 0 { 0 } else { columns };
        if count == 0 {
            self.pending.clear();
            return None;
        }
        for command in self.pending.drain(..) {
            cursor = match command {
                Navigation::Step(n) => {
                    Some(cursor.map_or(0, |i| i.saturating_add_signed(n).min(count - 1)))
                }
                Navigation::Home => Some(0),
                Navigation::End => Some(count - 1),
                Navigation::Type(ch, at) => self
                    .search
                    .find(ch, at, cursor, count, |i| Some(label(i)))
                    .or(cursor),
            };
        }
        cursor
    }
}

/// A selectable, type-searchable grid over the same sources as [each].
#[must_use = "call .show(ui, |ui, item| { ... }) to render"]
pub struct VirtualGridView<'a, S, K, L> {
    items: S,
    key: K,
    label: L,
    min_width: f32,
    cell_height: f32,
    width: Length,
    height: f32,
    aria_label: String,
    selected: Option<&'a mut Option<usize>>,
}

/// Labels support accessibility and prefix search. Compute them on demand,
/// including during keyboard navigation to offscreen items.
pub fn virtual_grid_view<
    'a,
    S: EachSource,
    I: Hash,
    K: Fn(S::Item) -> I,
    L: Fn(S::Item) -> String,
>(
    items: S,
    key: K,
    label: L,
) -> VirtualGridView<'a, S, K, L> {
    VirtualGridView {
        items,
        key,
        label,
        min_width: 96.,
        cell_height: 48.,
        width: FULL,
        height: 240.,
        aria_label: "Grid".into(),
        selected: None,
    }
}

impl<'a, S: EachSource, K, L> VirtualGridView<'a, S, K, L> {
    plico::builder_setters! {
        width(width: impl Into<Length>) => width = width.into();
        aria_label(label: impl Into<String>) => aria_label = label.into();
        select(selected: &'a mut Option<usize>) => selected = Some(selected);
    }

    pub fn height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.height = height;
        self
    }

    pub fn cell_size(mut self, min_width: f32, height: f32) -> Self {
        assert!(min_width.is_finite() && min_width > 0. && height.is_finite() && height > 0.);
        self.min_width = min_width;
        self.cell_height = height;
        self
    }

    #[rustfmt::skip]
    pub fn show<I: Hash>(self, ui: &mut Ui<'_>, mut cell: impl FnMut(&mut Ui<'_>, S::Item))
    where
        K: Fn(S::Item) -> I,
        L: Fn(S::Item) -> String,
        S::Item: Copy,
    {
        const GAP: f32 = 8.;
        let style = BoxStyle::default().size(self.width, self.height);
        let (owner, nav) = ui.widget(CollectionSurface::<GridNavState>::new(
            SemanticRole::List,
            self.aria_label,
            style,
        ));
        let width = ui.rect_of(owner).map_or(ui.viewport_width(), |r| r.width() as f32);
        let columns = (((width + GAP) / (self.min_width + GAP)) as usize).max(1);
        let count = self.items.count();
        let cursor = self.selected.as_deref().copied().flatten().filter(|&i| i < count);
        let next = nav.borrow_mut().navigate(count, columns, cursor, |i| (self.label)(self.items.item(i)));
        let selected = self.selected.as_ref().and(next);
        let mut update = selected;
        ui.with_parent(owner, |ui| {
            each(0..count.div_ceil(columns)).item_height(self.cell_height + GAP).overscan(2).height(self.height)
                .reveal(selected.map(|i| i / columns)).show(ui, |ui, row| {
                grid().size(FULL, self.cell_height).equal_columns(columns).gap(GAP).show(ui, |ui| {
                    let start = row * columns;
                    for i in start..start.saturating_add(columns).min(count) {
                        let item = self.items.item(i);
                        let active = selected == Some(i);
                        let response = button_base((self.label)(item)).key((self.key)(item))
                            .choice(SemanticRole::ListItem).selected(active).size(FULL, self.cell_height)
                            .radius(8.).align(Align::Center).padding_x(8.)
                            .background(if active { Color::Selection } else { Color::Panel })
                            .hover_background(if active { Color::Selection } else { Color::ControlHover })
                            .border(1., if active { Color::Accent } else { Color::Border })
                            .show_children(ui, |ui| cell(ui, item));
                        if response.clicked() {
                            update = Some(i);
                        }
                    }
                });
            });
        });
        if let Some(selection) = self.selected {
            ui.set_if_changed(selection, update);
        }
    }
}
