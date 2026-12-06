//! Open custom layout widget example: `form()` / `field()` with single-pass
//! intrinsic label-column alignment (impossible in Plico v1's immediate API!).

use std::any::Any;
use std::borrow::Cow;
use std::sync::Arc;

use kurbo::Affine;
use plico_renderer::{
    Scene,
    style::TextAlign,
    text::{brush_for_color, layout_text_styled, single_line_text_metrics},
};

use crate::{
    style::{Color, resolve_color},
    ui::Ui,
    widget::{BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Point, Size, Widget, WidgetSpec},
};

/// Retained form container that aligns all [`FieldWidget`] labels to the widest
/// label in a SINGLE layout pass.
pub struct FormWidget {
    pub row_gap: f32,
    pub col_gap: f32,
    /// Computed maximum label width across all child fields (public for testing/inspection).
    pub computed_label_column_width: f32,
}

impl Widget for FormWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children = cx.children();
        // Pass 1: measure each child's intrinsic label width in one layout pass!
        let mut max_label_w: f32 = 0.;
        for &child in &children {
            let sz = cx.layout_child(child, BoxConstraints::loose(constraints.max));
            // Read measured label width from FieldWidget if present
            if let Some(field) = cx
                .tree
                .pod(child)
                .widget
                .as_deref()
                .and_then(|w| w.as_any().downcast_ref::<FieldWidget>())
            {
                max_label_w = max_label_w.max(field.intrinsic_label_width);
            } else {
                let _ = sz;
            }
        }
        self.computed_label_column_width = max_label_w;

        // Pass 2: assign unified label column width to every FieldWidget and stack rows
        let mut y: f32 = 0.;
        let mut max_w: f32 = 0.;
        for (i, &child) in children.iter().enumerate() {
            if let Some(field) = cx
                .tree
                .pod_mut(child)
                .widget
                .as_deref_mut()
                .and_then(|w| w.as_any_mut().downcast_mut::<FieldWidget>())
            {
                field.aligned_label_width = max_label_w;
                field.col_gap = self.col_gap;
            }
            if i > 0 {
                y += self.row_gap;
            }
            let sz = cx.layout_child(child, BoxConstraints::loose(constraints.max));
            cx.place_child(child, Point::new(0., y));
            y += sz.height;
            max_w = max_w.max(sz.width);
        }
        constraints.constrain(Size::new(max_w, y))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        cx.paint_children(scene);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

pub struct FieldWidget {
    pub label: String,
    font_size: f32,
    pub intrinsic_label_width: f32,
    pub aligned_label_width: f32,
    pub col_gap: f32,
    cached_arc: Arc<str>,
}

impl Widget for FieldWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        if self.cached_arc.as_ref() != self.label.as_str() {
            self.cached_arc = Arc::from(self.label.as_str());
        }
        let rgba = brush_for_color(resolve_color(cx.theme(), Color::Muted));
        let layout = layout_text_styled(
            cx.text(),
            self.cached_arc.clone(),
            self.font_size,
            500.,
            false,
            None,
            TextAlign::End,
            rgba,
            Arc::from([]),
            None,
            None,
        );
        self.intrinsic_label_width = layout.width().ceil();
        let label_col = self.aligned_label_width.max(self.intrinsic_label_width);
        let control_x = label_col + self.col_gap;
        let control_max_w = (constraints.max.width - control_x).max(0.);

        let children = cx.children();
        let mut ctrl_w: f32 = 0.;
        let mut ctrl_h: f32 = layout.height().ceil();
        if let Some(&child) = children.first() {
            let sz = cx.layout_child(
                child,
                BoxConstraints::loose(Size::new(control_max_w, constraints.max.height)),
            );
            cx.place_child(child, Point::new(control_x, 0.));
            ctrl_w = sz.width;
            ctrl_h = ctrl_h.max(sz.height);
        }
        constraints.constrain(Size::new(control_x + ctrl_w, ctrl_h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let arc = if self.cached_arc.as_ref() == self.label.as_str() {
            self.cached_arc.clone()
        } else {
            Arc::from(self.label.as_str())
        };
        let rgba = brush_for_color(resolve_color(cx.theme(), Color::Muted));
        let layout = layout_text_styled(
            cx.text(),
            arc,
            self.font_size,
            500.,
            false,
            None,
            TextAlign::Start,
            rgba,
            Arc::from([]),
            None,
            None,
        );
        let glyph_scene = cx.text().glyph_scene(&layout);
        let rect = cx.rect();
        let label_col = f64::from(self.aligned_label_width.max(self.intrinsic_label_width));
        // Right-align label within the shared label column (matching MyGO Form!)
        let x = rect.x0 + (label_col - f64::from(layout.width())).max(0.);
        let y_off = single_line_text_metrics(&layout, rect.height() as f32)
            .map_or(0., |m| f64::from(m.line_box[1]));
        scene.append_cached_scene(
            (*glyph_scene).clone(),
            Affine::translate((x, rect.y0 + y_off)),
        );
        cx.paint_children(scene);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Form {
    row_gap: f32,
    col_gap: f32,
}

impl Form {
    pub fn row_gap(mut self, gap: f32) -> Self {
        self.row_gap = gap;
        self
    }

    pub fn col_gap(mut self, gap: f32) -> Self {
        self.col_gap = gap;
        self
    }

    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        ui.container(self, children).2
    }
}

impl WidgetSpec for Form {
    type Widget = FormWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        (
            FormWidget {
                row_gap: self.row_gap,
                col_gap: self.col_gap,
                computed_label_column_width: 0.,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.row_gap != self.row_gap || widget.col_gap != self.col_gap {
            widget.row_gap = self.row_gap;
            widget.col_gap = self.col_gap;
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Field<'t> {
    label: Cow<'t, str>,
    font_size: Option<f32>,
}

impl<'t> Field<'t> {
    #[track_caller]
    pub fn show<R>(mut self, ui: &mut Ui<'_>, control: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        if self.font_size.is_none() {
            self.font_size = Some(f32::from(ui.theme().metrics.font_size));
        }
        ui.container(self, control).2
    }
}

impl WidgetSpec for Field<'_> {
    type Widget = FieldWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        let s = self.label.into_owned();
        let cached_arc = Arc::from(s.as_str());
        (
            FieldWidget {
                label: s,
                font_size: self.font_size.unwrap_or(14.),
                intrinsic_label_width: 0.,
                aligned_label_width: 0.,
                col_gap: 12.,
                cached_arc,
            },
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if widget.label.as_str() != self.label.as_ref() {
            widget.label.clear();
            widget.label.push_str(&self.label);
            dirty |= DirtyFlags::LAYOUT | DirtyFlags::PAINT;
        }
        (dirty, ())
    }
}

/// Declare a MyGO-style aligned form container (single-pass label column measurement).
#[inline]
pub fn form() -> Form {
    Form {
        row_gap: 10.,
        col_gap: 14.,
    }
}

/// Declare one labeled row inside a [`form()`].
#[inline]
pub fn field<'t>(label: impl Into<Cow<'t, str>>) -> Field<'t> {
    Field {
        label: label.into(),
        font_size: None,
    }
}
