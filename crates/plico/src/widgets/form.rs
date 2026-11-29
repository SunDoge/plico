//! Field, Form and Fieldset from MyGO's ui/form.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use crate::{Display, Entity, WidgetRole, model::FieldBinding, prelude::*};

#[derive(Clone, Copy)]
pub(crate) struct FormColumns {
    width: f32,
    owner: Entity,
}

/// A label, its control and optional help or error. In a form, the label
/// aligns in the shared label column. Otherwise it sits above the control.
pub struct Field<'u, 'e, 't> {
    layout: crate::Layout<'u, 'e>,
    label: &'t str,
    description: Option<&'t str>,
    error: Option<&'t str>,
    invalid: bool,
    aligned: bool,
}

/// The content's first focusable control or semantic control group receives
/// the field's label and descriptions. A named control retains its own name.
pub fn field<'u, 'e, 't>(cx: &'u mut UiContext<'e>, label: &'t str) -> Field<'u, 'e, 't> {
    let spacing = f32::from(cx.theme().metrics.spacing);
    let aligned = cx.form_columns.is_some();
    let layout = if aligned {
        row(cx).align(Align::Baseline).gap(spacing * 3.)
    } else {
        column(cx).gap(spacing * 1.5)
    };
    Field {
        layout: layout
            .width_percent(100.)
            .shrink(0.)
            .semantic_role(WidgetRole::Group),
        label,
        description: None,
        error: None,
        invalid: false,
        aligned,
    }
}

impl<'t> Field<'_, '_, 't> {
    pub fn description(mut self, description: &'t str) -> Self {
        self.description = (!description.is_empty()).then_some(description);
        self
    }

    pub fn error(mut self, error: &'t str) -> Self {
        self.error = (!error.is_empty()).then_some(error);
        self
    }

    /// Mark the control invalid without displaying an additional message.
    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn children<R>(self, control: impl FnOnce(&mut UiContext) -> R) -> InnerResponse<R> {
        let Self {
            layout,
            label,
            description,
            error,
            invalid,
            aligned,
        } = self;
        layout.children(|cx| {
            let field = cx.parent;
            let old_control = cx.state(|| None::<Entity>);
            let metrics = cx.theme().metrics;
            let gap = f32::from(metrics.spacing) * 1.5;
            let caption = if let Some(columns) = cx.form_columns {
                let box_layout = row(cx)
                    .justify(Justify::End)
                    .align(Align::Baseline)
                    .shrink(0.);
                if columns.width > 0. {
                    box_layout.width(columns.width)
                } else {
                    box_layout
                }
                .children(|cx| text(cx, label).no_wrap().shrink(0.).finish_entity())
                .inner
            } else {
                text(cx, label).weight(500).finish_entity()
            };
            let body = column(cx).gap(gap);
            let body = if aligned {
                body.grow(1.).min_width(0.)
            } else {
                body
            };
            let (result, target, hint, error_node) = body
                .children(|cx| {
                    let start = cx.engine.declaration_count();
                    let previous_field = cx.validation_field.replace(field);
                    let result = control(cx);
                    cx.validation_field = previous_field;
                    let target = cx.first_accessible_control(start);
                    show_validation_errors(cx, field, start, metrics.font_size.saturating_sub(1));
                    let hint = description.map(|hint| {
                        text(cx, hint)
                            .color(Color::Muted)
                            .font_size(metrics.font_size.saturating_sub(1))
                            .finish_entity()
                    });
                    let error_node = error.map(|error| {
                        text(cx, error)
                            .color(Color::Danger)
                            .font_size(metrics.font_size.saturating_sub(1))
                            .finish_entity()
                    });
                    (result, target, hint, error_node)
                })
                .inner;

            if let Some(previous) = old_control
                .get()
                .filter(|previous| Some(*previous) != target)
            {
                cx.engine.set_field_binding(previous, None);
            }
            old_control.set(target);
            let form = cx.form_columns.map(|columns| columns.owner);
            let disabled = target
                .and_then(|target| cx.engine.node(target))
                .is_some_and(|node| node.style.disabled);
            cx.engine.set_field_binding(
                caption,
                (target.is_some() || form.is_some()).then_some(FieldBinding::Caption {
                    control: target,
                    disabled,
                    form,
                }),
            );
            let names_itself =
                target.is_some_and(|target| cx.engine.declared_accessible_name(target).is_some());
            if let Some(target) = target {
                cx.engine.set_field_binding(
                    target,
                    Some(FieldBinding::Control {
                        name_from: (!names_itself && !label.is_empty()).then_some(caption),
                        error: error_node,
                        hint,
                        invalid: invalid || error_node.is_some(),
                    }),
                );
            }
            cx.engine
                .nodes
                .get_mut(field)
                .unwrap()
                .set_semantic_label(if names_itself { label } else { "" });
            result
        })
    }
}

fn show_validation_errors(cx: &mut UiContext<'_>, field: Entity, start: usize, font_size: u16) {
    if cx.engine.validation_errors.is_empty() {
        return;
    }
    let errors: Vec<_> = cx
        .engine
        .declarations_since(start)
        .filter_map(|editor| {
            let error = cx.engine.validation_errors.get(&editor)?;
            (error.field == Some(field)).then_some((editor, error))
        })
        .filter(|(editor, _)| {
            std::iter::successors(Some(*editor), |&entity| cx.engine.parent(entity))
                .take_while(|&entity| entity != cx.parent)
                .all(|entity| {
                    cx.engine
                        .node(entity)
                        .is_some_and(|node| node.style.layout.display != Display::None)
                })
        })
        .map(|(editor, error)| (editor, error.message.clone()))
        .collect();
    for (editor, message) in errors {
        let description = cx.keyed(editor.raw(), |cx| {
            text(cx, message)
                .color(Color::Danger)
                .font_size(font_size)
                .finish_entity()
        });
        cx.error_message(editor, description);
    }
}

impl crate::ImplicitKey for Field<'_, '_, '_> {
    fn key_of(&self) -> crate::Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: crate::Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl<F, R> std::ops::Add<F> for Field<'_, '_, '_>
where
    F: FnOnce(&mut UiContext) -> R,
{
    type Output = InnerResponse<R>;
    fn add(self, build: F) -> Self::Output {
        self.children(build)
    }
}

/// Align field labels to the logical end of an intrinsic-width column. Fieldsets use the
/// same column as their enclosing form. Nested forms measure their own.
pub fn form(cx: &mut UiContext, content: impl FnOnce(&mut UiContext)) {
    let metrics = cx.theme().metrics;
    column(cx)
        .gap(metrics.space(3))
        .width_percent(100.)
        .children(|cx| {
            let width = cx.state(|| 0_f32);
            let owner = cx.parent;
            let previous = cx.form_columns.replace(FormColumns {
                width: width.get(),
                owner,
            });
            let start = cx.engine.declaration_count();
            content(cx);
            cx.form_columns = previous;
            let measured = cx
                .engine
                .declarations_since(start)
                .filter(|&entity| {
                    matches!(
                        cx.engine.nodes.get(entity).and_then(|node| node.field_binding.as_deref()),
                        Some(FieldBinding::Caption { form: Some(form), .. }) if *form == owner
                    )
                })
                .filter(|&entity| {
                    std::iter::successors(Some(entity), |&id| cx.engine.parent(id)).all(|id| {
                        cx.engine
                            .node(id)
                            .is_some_and(|node| node.style.layout.display != Display::None)
                    })
                })
                .filter_map(|entity| cx.engine.layout_size(entity).map(|[width, _]| width))
                .fold(0_f32, f32::max);
            if measured != width.get() {
                width.set(measured);
                cx.engine.bump_declaration_context();
                cx.request_rebuild();
            }
        });
}

/// A form section whose controls share a legend and enabled state.
pub struct Fieldset<'u, 'e, 't> {
    layout: crate::Layout<'u, 'e>,
    legend: &'t str,
}

pub fn fieldset_group<'u, 'e, 't>(
    cx: &'u mut UiContext<'e>,
    legend: &'t str,
) -> Fieldset<'u, 'e, 't> {
    let spacing = cx.theme().metrics.space(3);
    let separated = cx.engine.nodes.get(cx.parent).unwrap().declared_children > 0;
    Fieldset {
        layout: column(cx)
            .gap(spacing)
            .shrink(0.)
            .margin_top(if separated { spacing } else { 0 })
            .semantic_role(WidgetRole::Group)
            .aria_label(legend),
        legend,
    }
}

impl Fieldset<'_, '_, '_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.layout = self.layout.disabled(disabled);
        self
    }

    pub fn children<R>(self, content: impl FnOnce(&mut UiContext) -> R) -> InnerResponse<R> {
        self.layout.children(|cx| {
            text(cx, self.legend).weight(600);
            content(cx)
        })
    }
}

impl crate::ImplicitKey for Fieldset<'_, '_, '_> {
    fn key_of(&self) -> crate::Key {
        self.layout.key_of()
    }
    fn set_key(mut self, key: crate::Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

impl<F, R> std::ops::Add<F> for Fieldset<'_, '_, '_>
where
    F: FnOnce(&mut UiContext) -> R,
{
    type Output = InnerResponse<R>;
    fn add(self, content: F) -> Self::Output {
        self.children(content)
    }
}

pub fn fieldset(cx: &mut UiContext, legend: &str, content: impl FnOnce(&mut UiContext)) {
    fieldset_group(cx, legend).children(content);
}
