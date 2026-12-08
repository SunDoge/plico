use std::{cell::RefCell, rc::Rc};

use nsh_core::{
    element::{
        AccessibilityRole, Accessible, AnyElement, Element, FontWeight, Interactive, IntoElement,
        ParentElement, Styled, text, view,
    },
    geometry::px,
};
use plico::{Align, Color, Justify};
use plico_tree::{
    NodeId, Presentation, Tree,
    style::{BoxStyle, FlexDirection},
    widgets::{ButtonVariant, ButtonWidget, FlexWidget, TextWidget},
};
use snafu::Snafu;

use crate::style;

type Route = Rc<dyn Fn(NodeId)>;

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("NSH does not implement widget {widget} ({node:?})"))]
    UnsupportedWidget { node: NodeId, widget: &'static str },
    #[snafu(display("NSH does not implement {property} ({node:?})"))]
    UnsupportedStyle {
        node: NodeId,
        property: &'static str,
    },
}

/// Retained node activation queue and NSH element projection.
///
/// Clones share the event queue. Native callbacks capture only the node handle.
#[derive(Clone, Default)]
pub struct Adapter {
    events: Rc<RefCell<Vec<NodeId>>>,
}

impl Adapter {
    /// Project the mounted tree. Call `dispatch` before the next declaration.
    pub fn project(&self, tree: &Tree) -> Result<AnyElement, Error> {
        let adapter = self.clone();
        self.project_with(tree, Rc::new(move |id| adapter.send_click(id)))
    }

    pub(crate) fn project_with(&self, tree: &Tree, route: Route) -> Result<AnyElement, Error> {
        let root = tree.root();
        Ok(view()
            .flex_col()
            .children(project_children(tree, root, &route)?)
            .key(root.raw().to_string())
            .into_element())
    }

    /// Queue a native button activation.
    pub fn send_click(&self, id: NodeId) {
        self.events.borrow_mut().push(id);
    }

    pub fn pending_events(&self) -> usize {
        self.events.borrow().len()
    }

    /// Deliver queued activations to still-mounted enabled buttons.
    pub fn dispatch(&self, tree: &mut Tree) -> usize {
        std::mem::take(&mut *self.events.borrow_mut())
            .into_iter()
            .filter(|&id| {
                tree.mounted_widget(id)
                    .is_some_and(|widget| widget.as_any().is::<ButtonWidget>())
                    && tree.activate(id)
            })
            .count()
    }
}

fn project_children(tree: &Tree, parent: NodeId, route: &Route) -> Result<Vec<AnyElement>, Error> {
    let mut children = Vec::new();
    append_children(tree, parent, route, &mut children)?;
    Ok(children)
}

fn append_children(
    tree: &Tree,
    parent: NodeId,
    route: &Route,
    out: &mut Vec<AnyElement>,
) -> Result<(), Error> {
    for id in tree.mounted_children(parent) {
        if tree.is_projection_scope(id) {
            append_children(tree, id, route, out)?;
        } else {
            out.push(project_node(tree, id, route)?);
        }
    }
    Ok(())
}

fn validate_style(style: &BoxStyle, node: NodeId) -> Result<(), Error> {
    let unsupported = if style.elevation.is_some() {
        Some("elevation")
    } else if style.material.is_some() {
        Some("glass materials")
    } else if style.justify == Some(Justify::Stretch) {
        Some("Justify::Stretch")
    } else {
        None
    };
    match unsupported {
        Some(property) => Err(Error::UnsupportedStyle { node, property }),
        None => Ok(()),
    }
}

fn project_node(tree: &Tree, id: NodeId, route: &Route) -> Result<AnyElement, Error> {
    let widget = tree.mounted_widget(id).expect("mounted child");
    let theme = *tree.theme();
    let key = || id.raw().to_string();
    if widget.presentation() != Presentation::default() {
        return Err(Error::UnsupportedStyle {
            node: id,
            property: "transforms",
        });
    }
    let mounted = widget.as_any();
    if let Some(flex) = mounted.downcast_ref::<FlexWidget>() {
        validate_style(flex.box_style(), id)?;
        let element = style::apply(view(), flex.box_style(), theme);
        let element = match flex.direction() {
            FlexDirection::Column => element.flex_col(),
            FlexDirection::Row => element.flex_row(),
            FlexDirection::ColumnReverse => element.flex_col_reverse(),
            FlexDirection::RowReverse => element.flex_row_reverse(),
        };
        return Ok(element
            .children(project_children(tree, id, route)?)
            .key(key())
            .into_element());
    }
    if let Some(label) = mounted.downcast_ref::<TextWidget>() {
        if label.has_rich_content() {
            return Err(Error::UnsupportedStyle {
                node: id,
                property: "styled or linked text",
            });
        }
        let mut element = text(label.content.clone())
            .text_size(px(label.font_size))
            .font_weight(FontWeight(label.weight))
            .text_color(style::color(theme, label.color))
            .flex_grow(label.grow)
            .opacity(label.opacity);
        if let Some(family) = label.font_family_name() {
            element = element.font_family(family.to_owned());
        }
        if label.is_ellipsized() {
            element = element.truncate();
        }
        return Ok(element.key(key()).into_element());
    }
    if let Some(button) = mounted.downcast_ref::<ButtonWidget>() {
        validate_style(&button.style, id)?;
        if button.icon_source.is_some() {
            return Err(Error::UnsupportedStyle {
                node: id,
                property: "button icons",
            });
        }
        let mut box_style = button.style;
        box_style.align.get_or_insert(Align::Center);
        box_style.justify.get_or_insert(Justify::Center);
        match button.variant {
            ButtonVariant::Primary => {
                box_style.background.get_or_insert(Color::Accent);
            }
            ButtonVariant::Standard => {
                box_style.background.get_or_insert(Color::Control);
            }
            _ => {}
        }
        let mut element = style::apply(view(), &box_style, theme)
            .flex_row()
            .accessible(true)
            .role(AccessibilityRole::Button)
            .label(button.aria_label.as_ref().unwrap_or(&button.label).clone());
        if button.variant == ButtonVariant::CustomBase {
            element = element.children(project_children(tree, id, route)?);
        } else {
            let label = text(button.label.clone())
                .text_size(px(button.font_size))
                .font_weight(FontWeight(button.weight))
                .text_color(style::color(theme, button.foreground()))
                .truncate();
            element = element.child(label);
        }
        if !box_style.disabled {
            let route = route.clone();
            element = element.on_press(move || route(id));
        }
        return Ok(element.key(key()).into_element());
    }
    Err(Error::UnsupportedWidget {
        node: id,
        widget: widget.inspection_type(),
    })
}

#[cfg(test)]
mod tests;
