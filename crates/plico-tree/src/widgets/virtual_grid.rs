//! Vertically virtualized grid with keyboard navigation and type-to-select,
//! following MyGO ui/gridview.go at 492277acc (MIT, licenses/MyGo-MIT.txt).

mod layout;

use crate::widget::prelude::*;
use plico::{KeyEvent, widgets::PrefixSearch};

use super::collection_surface::{CollectionNavigation, CollectionSurface};
use super::{EachSource, button_base};
use layout::{GridLayout, GridViewport};

enum Navigation {
    Step(isize),
    Home,
    End,
    Type(char, Duration),
}

#[derive(Default)]
struct GridNavState {
    layout: GridLayout,
    last_selection: Option<usize>,
    pending: Vec<Navigation>,
    search: PrefixSearch,
}

impl CollectionNavigation for GridNavState {
    fn key_down(&mut self, event: &KeyEvent, now: Duration) -> bool {
        if self.layout.columns == 0 {
            return false;
        }
        let right = if self.layout.rtl { -1 } else { 1 };
        let command = match event.key.as_str() {
            "ArrowRight" => Navigation::Step(right),
            "ArrowLeft" => Navigation::Step(-right),
            "ArrowDown" => Navigation::Step(self.layout.columns as isize),
            "ArrowUp" => Navigation::Step(-(self.layout.columns as isize)),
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
        mut cursor: Option<usize>,
        label: impl Fn(usize) -> String,
    ) -> Option<usize> {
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

/// A selectable, type-searchable grid over the same sources as [super::each].
#[must_use = "call .show(ui, |ui, item| { ... }) to render"]
pub struct VirtualGridView<'a, S, K, L> {
    items: S,
    key: K,
    label: L,
    viewport: GridViewport,
    aria_label: String,
    selected: Option<&'a mut Option<usize>>,
}

/// Supply a unique, stable key per item. A mounted item keeps its children,
/// local state, and focus when a resize or reorder moves it across rows.
/// Selection is an index into the current source. Changing it reveals the
/// item once, leaving the user free to scroll away.
///
/// Labels support accessibility and prefix search. They are read on demand,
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
        viewport: GridViewport {
            min_width: 96.,
            cell_height: 48.,
            width: FULL,
            height: 240.,
        },
        aria_label: "Grid".into(),
        selected: None,
    }
}

impl<'a, S: EachSource, K, L> VirtualGridView<'a, S, K, L> {
    plico::builder_setters! {
        width(width: impl Into<Length>) => viewport.width = width.into();
        aria_label(label: impl Into<String>) => aria_label = label.into();
        select(selected: &'a mut Option<usize>) => selected = Some(selected);
    }

    pub fn height(mut self, height: f32) -> Self {
        assert!(height.is_finite() && height > 0.);
        self.viewport.height = height;
        self
    }

    pub fn cell_size(mut self, min_width: f32, height: f32) -> Self {
        assert!(min_width.is_finite() && min_width > 0. && height.is_finite() && height > 0.);
        self.viewport.min_width = min_width;
        self.viewport.cell_height = height;
        self
    }

    #[rustfmt::skip]
    pub fn show<I: Hash>(self, ui: &mut Ui<'_>, mut cell: impl FnMut(&mut Ui<'_>, S::Item))
    where
        K: Fn(S::Item) -> I,
        L: Fn(S::Item) -> String,
        S::Item: Copy,
    {
        let style = BoxStyle::default().size(self.viewport.width, self.viewport.height);
        let (owner, nav) = ui.widget(CollectionSurface::<GridNavState>::new(
            SemanticRole::List,
            self.aria_label,
            style,
        ));
        let count = self.items.count();
        let cursor = self.selected.as_deref().copied().flatten().filter(|&i| i < count);
        let update = ui.with_parent(owner, |ui| {
            let mut state = nav.borrow_mut();
            let moved = !state.pending.is_empty();
            let next = state.navigate(count, cursor, |i| (self.label)(self.items.item(i)));
            let selected = self.selected.as_ref().and(next);
            let reveal = selected.filter(|_| moved || selected != state.last_selection);
            state.last_selection = selected;
            drop(state);

            let mut update = selected;
            self.viewport.show(ui, nav, count, reveal, &mut |ui, i| {
                let item = self.items.item(i);
                let active = selected == Some(i);
                let response = button_base((self.label)(item)).key((self.key)(item)).choice(SemanticRole::ListItem)
                    .selected(active).size(FULL, self.viewport.cell_height).radius(8.).align(Align::Center)
                    .padding_x(8.).background(if active { Color::Selection } else { Color::Panel })
                    .hover_background(if active { Color::Selection } else { Color::ControlHover })
                    .border(1., if active { Color::Accent } else { Color::Border })
                    .show_children(ui, |ui| cell(ui, item));
                if response.clicked() {
                    update = Some(i);
                }
            });
            update
        });
        if let Some(selection) = self.selected {
            ui.set_if_changed(selection, update);
        }
    }
}
