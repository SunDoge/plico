use super::{Button, Text, button_base, text};
use crate::{Color, NodeId, Response, Ui};

/// Command menus, select options and suggestions share one row geometry.
/// The glass popup overrides the height and radius with its animated face.
pub(super) fn popup_row(label: &str, metrics: plico::Metrics) -> Button<'_> {
    button_base(label)
        .width_full()
        .align(crate::Align::Center)
        .min_height(24.)
        .padding_x(f32::from(metrics.space(2)))
        .padding_y(metrics.nested_control_inset(4., 0.))
        .radius(f32::from(metrics.radius.saturating_sub(1)))
}

pub(super) fn option_button(
    label: &str,
    index: usize,
    count: usize,
    active: bool,
    metrics: plico::Metrics,
) -> Button<'_> {
    popup_row(label, metrics)
        .select_option(index, count)
        .selected(active)
}

pub(super) fn option_label(label: &str, color: Color) -> Text<'_> {
    text(label)
        .grow(1.)
        .ellipsis(true)
        .semantic_hidden()
        .color(color)
}

/// Interaction collected while declaring the currently visible options.
pub(super) struct OptionRows<K> {
    pub(super) active_node: Option<NodeId>,
    pub(super) chosen: Option<K>,
    hovered: Option<K>,
    commanded: Option<K>,
}

impl<K: Copy + Eq> OptionRows<K> {
    pub(super) fn new() -> Self {
        Self {
            active_node: None,
            chosen: None,
            hovered: None,
            commanded: None,
        }
    }

    pub(super) fn observe(
        &mut self,
        ui: &mut Ui<'_>,
        id: NodeId,
        key: K,
        active: bool,
        response: Response,
    ) {
        if active {
            self.active_node = Some(id);
        }
        if response.hovered() && response.enabled {
            self.hovered = Some(key);
        }
        if ui.tree.option_focus == Some(id) {
            ui.tree.option_focus = None;
            if response.enabled {
                self.commanded = Some(key);
            }
        }
        if response.clicked() {
            self.chosen = Some(key);
        }
    }

    pub(super) fn update_highlight(
        &self,
        ui: &mut Ui<'_>,
        active: &mut Option<K>,
        hovered: &mut Option<K>,
    ) {
        let entered = (self.hovered != *hovered).then_some(self.hovered).flatten();
        *hovered = self.hovered;
        if let Some(next) = self.commanded.or(entered)
            && *active != Some(next)
        {
            *active = Some(next);
            ui.request_rebuild();
        }
    }
}

/// Prefix matches precede substring matches. Within a rank retain source order.
pub(super) fn rank_matches<'a, T>(
    items: impl Iterator<Item = (&'a str, T)>,
    query: &str,
) -> Vec<T> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return items.map(|(_, item)| item).collect();
    }
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for (label, item) in items {
        let position = if label.is_ascii() {
            label
                .as_bytes()
                .windows(query.len())
                .position(|part| part.eq_ignore_ascii_case(query.as_bytes()))
        } else {
            label.to_lowercase().find(&query)
        };
        match position {
            Some(0) => prefix.push(item),
            Some(_) => contains.push(item),
            None => {}
        }
    }
    prefix.extend(contains);
    prefix
}
