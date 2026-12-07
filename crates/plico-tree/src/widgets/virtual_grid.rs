//! Vertically virtualized grid with keyboard navigation and type-to-select,
//! following MyGO ui/gridview.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.

use std::{cell::RefCell, hash::Hash, rc::Rc};

use plico::{Track, widgets::PrefixSearch};
use plico_renderer::{KeyPhase, Scene, SemanticNode, SemanticRole, UiEvent};

use crate::{
    AccessCx, Align, BoxConstraints, Color, DirtyFlags, EventCx, EventResult, LayoutCx, Length,
    PaintCx, Size, Ui, Widget, WidgetSpec,
    style::{BoxStyle, FlexDirection},
    widgets::{box_, button_base, grid, scroll},
};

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

struct VirtualGridListWidget {
    label: String,
    state: Rc<RefCell<GridNavState>>,
    style: BoxStyle,
    taffy_layout: super::flex::TaffyLayout,
}

impl Widget for VirtualGridListWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style.to_taffy_flex(FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let root_style = self.style.to_taffy_flex(FlexDirection::Column);
        self.taffy_layout.run(root_style, cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        cx.paint_children(scene);
    }

    fn focusable(&self) -> bool {
        true
    }

    fn interactive(&self) -> bool {
        true
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        let UiEvent::Key(key) = event else {
            return EventResult::IGNORED;
        };
        if key.phase != KeyPhase::Down {
            return EventResult::IGNORED;
        }
        if self
            .state
            .borrow_mut()
            .handle_key(&key.key, cx.now())
            .is_some()
        {
            return EventResult::REBUILD;
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::List;
        node.label = Some(self.label.clone());
    }

    crate::impl_widget_any!();
}

struct VirtualGridListSpec {
    label: String,
    style: BoxStyle,
}

impl WidgetSpec for VirtualGridListSpec {
    type Widget = VirtualGridListWidget;
    type Response = Rc<RefCell<GridNavState>>;

    fn mount(self) -> (Self::Widget, Self::Response) {
        let state = Rc::new(RefCell::new(GridNavState::default()));
        (
            VirtualGridListWidget {
                label: self.label,
                state: Rc::clone(&state),
                style: self.style,
                taffy_layout: super::flex::TaffyLayout::default(),
            },
            state,
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label != self.label {
            widget.label = self.label;
            dirty |= DirtyFlags::ACCESS;
        }
        if widget.style != self.style {
            widget.style = self.style;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, Rc::clone(&widget.state))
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

    #[track_caller]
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
        let (owner, nav_state) = ui.widget(VirtualGridListSpec {
            label: self.aria_label,
            style,
        });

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
                .show_virtual(ui, row_stride, |ui, first_visible| {
                    let first_row = first_visible.saturating_sub(OVERSCAN).min(row_count);
                    let end_row = first_row
                        .saturating_add(window_rows.saturating_add(OVERSCAN * 2))
                        .min(row_count);
                    if first_row > 0 {
                        box_()
                            .width_full()
                            .height(first_row as f32 * row_stride)
                            .show(ui);
                    }
                    for r in first_row..end_row {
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
                                        .choice(SemanticRole::ListItem, false)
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
                    if end_row < row_count {
                        box_()
                            .width_full()
                            .height((row_count - end_row) as f32 * row_stride)
                            .show(ui);
                    }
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
