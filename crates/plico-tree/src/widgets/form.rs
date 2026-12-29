//! Forms with an intrinsically sized label column and labeled control groups.

use crate::widget::prelude::*;

use plico_renderer::TextContext;

use super::control_label::{ControlLabel, Fit};
use crate::{widget::Point, widgets::text};

/// Retained form container that aligns all [`FieldWidget`] labels to the widest
/// label in a SINGLE layout pass.
#[derive(Default)]
pub struct FormWidget {
    pub row_gap: f32,
    pub col_gap: f32,
    /// Computed maximum label width across all child fields (public for testing/inspection).
    pub computed_label_column_width: f32,
}

impl Widget for FormWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let children = cx.children();
        // Measure the label column separately so fields lay out their controls only once.
        let mut max_label_w: f32 = 0.;
        for &child in &children {
            if let Some(field) = cx.tree.pod_mut(child).widget_mut::<FieldWidget>() {
                let label = field.label_layout(cx.text, cx.theme);
                max_label_w = max_label_w.max(label.width().ceil());
            }
        }
        self.computed_label_column_width = max_label_w;

        // Pass 2: assign unified label column width to every FieldWidget and stack rows
        let mut y: f32 = 0.;
        let mut max_w: f32 = 0.;
        for (i, &child) in children.iter().enumerate() {
            let changed = cx
                .tree
                .pod_mut(child)
                .widget_mut::<FieldWidget>()
                .is_some_and(|field| {
                    if field.aligned_label_width == max_label_w && field.col_gap == self.col_gap {
                        return false;
                    }
                    field.aligned_label_width = max_label_w;
                    field.col_gap = self.col_gap;
                    true
                });
            if changed {
                cx.tree.mark_dirty(child, DirtyFlags::LAYOUT_PAINT);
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
}

#[derive(plico::Defaults)]
#[required(label, description, font_size)]
pub struct FieldWidget {
    pub label: String,
    description: String,
    font_size: f32,
    pub intrinsic_label_width: f32,
    pub aligned_label_width: f32,
    #[initial(12.)]
    pub col_gap: f32,
    paragraph: ControlLabel,
    first_line_height: f32,
    control: Option<NodeId>,
}

impl FieldWidget {
    fn label_layout(
        &self,
        text: &mut TextContext,
        theme: &Theme,
    ) -> plico_renderer::text::ShapedParagraph {
        let rgba = theme.resolve_rgba(Color::Muted).to_be_bytes();
        self.paragraph
            .resolve(text, &self.label, self.font_size, 500, rgba, Fit::Natural)
    }
}

impl Widget for FieldWidget {
    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let layout = self.label_layout(cx.text, cx.theme);
        self.intrinsic_label_width = layout.width().ceil();
        let label_col = self.aligned_label_width.max(self.intrinsic_label_width);
        let control_x = label_col + self.col_gap;
        let control_max_w = (constraints.max.width - control_x).max(0.);

        let children = cx.children();
        let label_h = layout.height().ceil();
        let mut ctrl_w: f32 = 0.;
        let mut ctrl_h = 0.;
        for (index, child) in children.into_iter().enumerate() {
            if index != 0 {
                ctrl_h += f32::from(cx.theme().metrics.spacing) * 1.5;
            }
            let sz = cx.layout_child(
                child,
                BoxConstraints::loose(Size::new(
                    control_max_w,
                    (constraints.max.height - ctrl_h).max(0.),
                )),
            );
            cx.place_child(child, Point::new(control_x, ctrl_h));
            ctrl_w = ctrl_w.max(sz.width);
            ctrl_h += sz.height;
            if index == 0 {
                self.first_line_height = sz.height.max(label_h);
            }
        }
        if ctrl_h == 0. {
            self.first_line_height = label_h;
        }
        ctrl_h = ctrl_h.max(label_h);
        constraints.constrain(Size::new(control_x + ctrl_w, ctrl_h))
    }

    fn paint(&self, cx: &mut PaintCx<'_>, scene: &mut Scene) {
        let theme = *cx.theme();
        let layout = self.label_layout(cx.text(), &theme);
        let rect = cx.rect();
        let label_col = f64::from(self.aligned_label_width.max(self.intrinsic_label_width));
        // Right-align label within the shared label column (matching MyGO Form!)
        let x = rect.x0 + (label_col - f64::from(layout.width())).max(0.);
        let y_off = layout.center_offset(self.first_line_height);
        layout.draw(cx.text(), scene, Affine::translate((x, rect.y0 + y_off)));
        cx.paint_children(scene);
    }

    fn interactive(&self) -> bool {
        self.control.is_some()
    }

    fn on_event(&mut self, cx: &mut EventCx<'_>, event: &UiEvent) -> EventResult {
        if let (Some(control), UiEvent::Pointer(event)) = (self.control, event)
            && event.phase == PointerPhase::Down
            && event.button == Some(PointerButton::Primary)
            && event.position.x
                <= cx.rect().x0
                    + f64::from(self.aligned_label_width.max(self.intrinsic_label_width))
        {
            cx.focus_node(control);
            return EventResult::HANDLED;
        }
        EventResult::IGNORED
    }

    fn accessibility(&self, _: &AccessCx<'_>, node: &mut SemanticNode) {
        node.set_role_and_label(SemanticRole::Group, &self.label);
        node.controls.extend(self.control.map(NodeId::raw));
        if !self.description.is_empty() {
            node.relations
                .get_or_insert_with(Default::default)
                .description = Some(self.description.clone());
        }
    }
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Form {
    row_gap: f32,
    col_gap: f32,
}

impl Form {
    plico::builder_setters! {
        row_gap(gap: f32);
        col_gap(gap: f32);
    }

    child_component!(C::Response);

    pub fn show<R>(self, ui: &mut Ui<'_>, children: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        ui.container(self, children).2
    }
}

impl WidgetSpec for Form {
    retain_fields!(FormWidget {
        LAYOUT_PAINT => row_gap, col_gap;
    });
}

#[must_use = "call .show(ui, |ui| { ... }) to render"]
pub struct Field<'t> {
    label: Cow<'t, str>,
    description: Cow<'t, str>,
    font_size: Option<f32>,
}

impl<'t> Field<'t> {
    pub fn description(mut self, description: impl Into<Cow<'t, str>>) -> Self {
        self.description = description.into();
        self
    }

    child_component!(C::Response);

    #[rustfmt::skip]
    pub fn show<R>(mut self, ui: &mut Ui<'_>, control: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        if self.font_size.is_none() {
            self.font_size = Some(f32::from(ui.theme().metrics.font_size));
        }
        let field = FieldLabel {
            name: self.label.as_ref().to_owned(),
            description: self.description.as_ref().to_owned(),
        };
        let description = self.description.clone();
        let (id, (), result) = ui.container(self, |ui| {
            let result = ui.provide(field, control);
            if !description.is_empty() {
                text(description).color(Color::Muted).font_size(f32::from(ui.theme().metrics.font_size) - 1.).show(ui);
            }
            result
        });
        let mut controls = Vec::new();
        ui.tree.collect_focusable(id, &mut controls);
        if let Some(widget) = ui.tree.pod_mut(id).widget_mut::<FieldWidget>() {
            let control = controls.first().copied();
            if widget.control != control {
                widget.control = control;
                ui.tree.mark_dirty(id, DirtyFlags::ACCESS);
            }
        }
        result
    }
}

impl WidgetSpec for Field<'_> {
    type Widget = FieldWidget;
    type Response = ();

    fn mount(self) -> (Self::Widget, Self::Response) {
        let s = self.label.into_owned();
        (
            FieldWidget::with_defaults(
                s,
                self.description.into_owned(),
                self.font_size.unwrap_or(14.),
            ),
            (),
        )
    }

    fn update(self, widget: &mut Self::Widget) -> (DirtyFlags, Self::Response) {
        let mut dirty = DirtyFlags::empty();
        if dirty.update_text(&mut widget.label, self.label, DirtyFlags::ALL) {
            widget.paragraph = ControlLabel::default();
        }
        dirty.update_text(
            &mut widget.description,
            self.description,
            DirtyFlags::ACCESS,
        );
        let size = self.font_size.unwrap_or(14.);
        dirty.update(&mut widget.font_size, size, DirtyFlags::LAYOUT_PAINT);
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
        description: Cow::Borrowed(""),
        font_size: None,
    }
}

/// Name inherited by an otherwise unlabeled text control.
#[derive(Clone)]
pub(super) struct FieldLabel {
    pub(super) name: String,
    pub(super) description: String,
}

/// A named group of related fields.
#[must_use = "call .show(ui, ...) to render"]
pub struct Fieldset<'a> {
    legend: &'a str,
}

pub fn fieldset(legend: &str) -> Fieldset<'_> {
    Fieldset { legend }
}

impl Fieldset<'_> {
    child_component!(C::Response);

    #[rustfmt::skip]
    pub fn show<R>(self, ui: &mut Ui<'_>, body: impl FnOnce(&mut Ui<'_>) -> R) -> R {
        let spacing = f32::from(ui.theme().metrics.spacing) * 3.;
        crate::widgets::column().width_full().gap(spacing).shrink(0.).group(self.legend).show(ui, |ui| {
            text(self.legend).weight(600).semantic_hidden().show(ui);
            body(ui)
        }).inner
    }
}

/// A non-editable label and value in an inspector.
#[must_use = "call .show(ui) to render"]
pub struct PropertyField<'a> {
    label: Cow<'a, str>,
    value: Cow<'a, str>,
}

pub fn property_field<'a>(
    label: impl Into<Cow<'a, str>>,
    value: impl Into<Cow<'a, str>>,
) -> PropertyField<'a> {
    PropertyField {
        label: label.into(),
        value: value.into(),
    }
}

impl PropertyField<'_> {
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) {
        crate::widgets::row().width_full().gap(12.).align(Align::Center).justify(Justify::SpaceBetween).show(ui, |ui| {
            text(self.label).font_size(12.).color(Color::Muted).show(ui);
            text(self.value).font_size(12.).weight(600).show(ui);
        });
    }
}

leaf_component!(PropertyField<'_> => ());
