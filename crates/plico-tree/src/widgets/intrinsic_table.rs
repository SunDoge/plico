//! Authored tables with shared intrinsic column widths and real semantic rows.

use std::hash::Hash;

use kurbo::Affine;
use plico_renderer::{Scene, SemanticNode, SemanticRole};

use crate::{
    AccessCx, BoxConstraints, Color, DirtyFlags, Edges, Key, LayoutCx, NodeId, PaintCx, Point,
    Size, Ui, Widget, WidgetSpec, impl_box_style_methods, style::BoxStyle,
};

use super::{FlexWidget, column};

/// Declare a table whose column widths are shared across all rows.
pub fn intrinsic_table(columns: usize, max_column_width: f32) -> IntrinsicTable {
    IntrinsicTable {
        style: BoxStyle::default(),
        columns,
        max_column_width: max_column_width.max(0.),
        retain_widths: false,
    }
}

/// A non-virtualized table for authored documents.
#[must_use = "call .show(ui, |table| { ... }) to render"]
pub struct IntrinsicTable {
    style: BoxStyle,
    columns: usize,
    max_column_width: f32,
    retain_widths: bool,
}

impl IntrinsicTable {
    impl_box_style_methods!(style);

    /// Retain the widest observed value until the document finishes updating.
    pub fn retain_column_widths(mut self, retain: bool) -> Self {
        self.retain_widths = retain;
        self
    }

    pub fn show(
        self,
        ui: &mut Ui<'_>,
        children: impl FnOnce(&mut IntrinsicTableRows<'_, '_>),
    ) -> NodeId {
        let columns = self.columns;
        let (id, _, count) = ui.container(self, |ui| {
            let mut rows = IntrinsicTableRows {
                ui,
                count: 0,
                columns,
            };
            children(&mut rows);
            rows.count
        });
        let widget = ui
            .tree
            .pod_mut(id)
            .widget
            .as_deref_mut()
            .and_then(|widget| widget.as_any_mut().downcast_mut::<TableWidget>())
            .expect("mounted table");
        widget.row_count = count;
        id
    }
}

/// Declares rows in document order. Supply a stable source key for each row.
pub struct IntrinsicTableRows<'a, 'ui> {
    ui: &'a mut Ui<'ui>,
    count: usize,
    columns: usize,
}

impl IntrinsicTableRows<'_, '_> {
    pub fn row(
        &mut self,
        key: impl Hash,
        header: bool,
        cells: impl FnOnce(&mut IntrinsicTableCells<'_, '_>),
    ) {
        let index = self.count;
        self.count += 1;
        let row = TableRow {
            key: Key::of(key),
            index,
        };
        self.ui.container(row, |ui| {
            cells(&mut IntrinsicTableCells {
                ui,
                row: index,
                column: 0,
                header,
                columns: self.columns,
            });
        });
    }
}

/// Declares the cells of one table row.
pub struct IntrinsicTableCells<'a, 'ui> {
    ui: &'a mut Ui<'ui>,
    row: usize,
    column: usize,
    header: bool,
    columns: usize,
}

impl IntrinsicTableCells<'_, '_> {
    pub fn cell(
        &mut self,
        label: &str,
        padding: Edges<f32>,
        background: Color,
        children: impl FnOnce(&mut Ui<'_>),
    ) {
        if self.column >= self.columns {
            return;
        }
        let spec = CellSpec {
            label,
            row: self.row,
            column: self.column,
            header: self.header,
            style: BoxStyle {
                padding,
                background: Some(background),
                ..BoxStyle::default()
            },
        };
        self.column += 1;
        self.ui.container(spec, children);
    }
}

pub struct TableWidget {
    style: BoxStyle,
    columns: usize,
    row_count: usize,
    cap: f32,
    retain_widths: bool,
    widths: Vec<f32>,
}

impl WidgetSpec for IntrinsicTable {
    type Widget = TableWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, ()) {
        (
            TableWidget {
                style: self.style,
                columns: self.columns,
                row_count: 0,
                cap: self.max_column_width,
                retain_widths: self.retain_widths,
                widths: Vec::new(),
            },
            (),
        )
    }

    fn update(self, widget: &mut TableWidget) -> (DirtyFlags, ()) {
        if widget.columns != self.columns || widget.cap != self.max_column_width {
            widget.widths.clear();
        }
        let changed = widget.style != self.style
            || widget.columns != self.columns
            || widget.cap != self.max_column_width
            || widget.retain_widths != self.retain_widths;
        widget.style = self.style;
        widget.columns = self.columns;
        widget.cap = self.max_column_width;
        widget.retain_widths = self.retain_widths;
        (
            if changed {
                DirtyFlags::LAYOUT | DirtyFlags::PAINT | DirtyFlags::ACCESS
            } else {
                DirtyFlags::empty()
            },
            (),
        )
    }
}

impl Widget for TableWidget {
    fn taffy_style(&self) -> taffy::Style {
        self.style
            .to_taffy_flex(crate::style::FlexDirection::Column)
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let style = &self.style;
        let rows = cx
            .children()
            .into_iter()
            .map(|row| (row, cx.tree.children_of(row)))
            .collect::<Vec<_>>();
        let widths = &mut self.widths;
        widths.resize(self.columns, 0.);
        if !self.retain_widths {
            widths.fill(0.);
        }
        let intrinsic = BoxConstraints::loose(Size::new(self.cap, f32::INFINITY));
        for (_, cells) in &rows {
            for (cell, width) in cells.iter().zip(&mut *widths) {
                *width = width.max(cx.measure_child(*cell, intrinsic).width);
            }
        }

        let gap = style.gap;
        let insets = style.padding;
        let border = style.border_width;
        let start_x = border + insets.left;
        let mut y = border + insets.top;
        let content_width =
            widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
        for (index, (row, cells)) in rows.into_iter().enumerate() {
            if index > 0 {
                y += gap;
            }
            let mut height = 0_f32;
            for (&cell, &width) in cells.iter().zip(&*widths) {
                height = height.max(
                    cx.measure_child(
                        cell,
                        BoxConstraints {
                            min: Size::new(width, 0.),
                            max: Size::new(width, f32::INFINITY),
                        },
                    )
                    .height,
                );
            }
            cx.layout_child(row, BoxConstraints::tight(Size::new(content_width, height)));
            cx.place_child(row, Point::new(start_x, y));

            let mut x = 0.;
            for (cell, &width) in cells.into_iter().zip(&*widths) {
                cx.layout_child(cell, BoxConstraints::tight(Size::new(width, height)));
                cx.place_child(cell, Point::new(x, 0.));
                x += width + gap;
            }
            y += height;
        }
        style.resolve_size(
            constraints,
            start_x + content_width + insets.right + border,
            y + insets.bottom + border,
        )
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_box(scene, &self.style);
        let shape = plico_renderer::corner_shape::corner_shape(
            cx.rect(),
            plico_renderer::style::CornerRadii::uniform(self.style.radius),
            self.style.corner_smoothing,
        );
        scene.push_clip_layer(Affine::IDENTITY, &shape);
        cx.paint_children(scene);
        scene.pop_layer();
    }

    fn clips_children(&self) -> bool {
        true
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Table;
        node.states.row_count = Some(self.row_count);
        node.states.column_count = Some(self.columns);
    }

    crate::impl_widget_any!();
}

struct TableRow {
    key: Key,
    index: usize,
}

impl WidgetSpec for TableRow {
    type Widget = Self;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        Some(self.key)
    }

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let changed = widget.index != self.index;
        widget.index = self.index;
        (
            if changed {
                DirtyFlags::ACCESS
            } else {
                DirtyFlags::empty()
            },
            (),
        )
    }
}

impl Widget for TableRow {
    fn layout(&mut self, _: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        // The table lays out the row and its cells with the same column widths.
        constraints.min
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = SemanticRole::Row;
        node.states.row_index = Some(self.index);
    }

    crate::impl_widget_any!();
}

struct CellSpec<'a> {
    label: &'a str,
    row: usize,
    column: usize,
    header: bool,
    style: BoxStyle,
}

struct TableCell {
    flex: FlexWidget,
    label: String,
    row: usize,
    column: usize,
    header: bool,
}

impl WidgetSpec for CellSpec<'_> {
    type Widget = TableCell;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        Some(Key::of(self.column))
    }

    fn mount(self) -> (TableCell, ()) {
        let (flex, _) = column().with_box_style(self.style).mount();
        (
            TableCell {
                flex,
                label: self.label.into(),
                row: self.row,
                column: self.column,
                header: self.header,
            },
            (),
        )
    }

    fn update(self, widget: &mut TableCell) -> (DirtyFlags, ()) {
        let (mut dirty, _) = column().with_box_style(self.style).update(&mut widget.flex);
        if widget.label != self.label || widget.row != self.row || widget.header != self.header {
            self.label.clone_into(&mut widget.label);
            widget.row = self.row;
            widget.header = self.header;
            dirty |= DirtyFlags::ACCESS;
        }
        (dirty, ())
    }
}

impl Widget for TableCell {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        self.flex.layout(cx, constraints)
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        self.flex.paint(cx, scene);
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.role = if self.header {
            SemanticRole::ColumnHeader
        } else {
            SemanticRole::Cell
        };
        node.label = Some(self.label.clone());
        node.states.row_index = Some(self.row);
        node.states.column_index = Some(self.column);
    }

    crate::impl_widget_any!();
}
