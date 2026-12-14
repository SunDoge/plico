//! Editable suggestions with MyGO's prefix-first ranking and editor-owned focus.
//! Behavior follows ui/combobox.go at e577a4d7 (MIT, third_party/mygo-LICENSE).

mod field;
mod tokens;

pub use field::{SuggestionField, SuggestionResponse, autocomplete, combobox};
pub use tokens::{TokenField, token_field};

use plico::{AttachmentPoint, Direction, Motion};
use plico_renderer::SemanticRole;

use crate::{NodeId, Ui, style::Color};

use super::{
    InputNavigation, TextInputWidget,
    option_rows::{OptionRows, option_button, option_label, rank_matches},
    popup::{Placement, Portal},
};

#[derive(Default)]
struct Suggestions {
    open: bool,
    active: Option<usize>,
    hovered: Option<usize>,
}

impl Suggestions {
    fn close(&mut self) {
        *self = Self::default();
    }

    fn show(
        &mut self,
        ui: &mut Ui<'_>,
        label: &str,
        anchor: NodeId,
        target: Option<NodeId>,
        options: &[(usize, &str)],
        input: super::TextInputResponse,
    ) -> Option<usize> {
        let was_open = self.open;
        let navigation = input.navigation();
        if navigation == Some(InputNavigation::Cancel) {
            self.close();
        } else if let Some(last) = options.len().checked_sub(1) {
            match navigation {
                Some(InputNavigation::Next) => {
                    self.open = true;
                    self.active = Some(self.active.map_or(0, |index| (index + 1).min(last)));
                }
                Some(InputNavigation::Previous) => {
                    self.open = true;
                    self.active = Some(
                        self.active
                            .map_or(if was_open { 0 } else { last }, |index| {
                                index.saturating_sub(1)
                            }),
                    );
                }
                _ => {}
            }
            self.active = self.active.map(|index| index.min(last));
        } else {
            self.active = None;
        }

        let mut open = self.open && !options.is_empty();
        let mut choice = if open && input.submitted() {
            self.active
                .and_then(|active| options.get(active))
                .map(|&(index, _)| index)
        } else {
            None
        };
        if choice.is_some() {
            self.close();
            open = false;
        }
        let was_visible = open;
        let metrics = ui.theme().metrics;
        let spacing = f32::from(metrics.spacing);
        let popup = Portal {
            label,
            place: Placement {
                anchor,
                target: target.map(super::popup::PlacementTarget::Node),
                points: [AttachmentPoint::BottomStart, AttachmentPoint::TopStart],
                direction: ui.env::<Direction>().copied().unwrap_or(Direction::Ltr),
                width: None,
                height_limit: spacing * 70.,
                gap: spacing,
                margin: 8.,
            },
            role: SemanticRole::ListBox,
            motion: Motion::Quick,
            keyboard: None,
        };
        let active_node = popup
            .show(ui, &mut open, |ui| {
                let mut rows = OptionRows::new();
                for (rank, &(index, label)) in options.iter().enumerate() {
                    let active = self.active == Some(rank);
                    let (id, response) = option_button(label, rank, options.len(), active)
                        .key(index)
                        .padding_x(spacing * 2.5)
                        .padding_y(spacing * 1.5)
                        .radius(f32::from(metrics.radius))
                        .background(if active { Color::Accent } else { Color::Panel })
                        .show_children_id(ui, |ui| {
                            let foreground = if active {
                                Color::OnAccent
                            } else {
                                Color::Foreground
                            };
                            option_label(label, foreground).show(ui);
                        });
                    rows.observe(ui, id, rank, active, response.response);
                }
                rows.update_highlight(ui, &mut self.active, &mut self.hovered);
                if let Some(rank) = rows.chosen {
                    choice = Some(options[rank].0);
                }
                (rows.active_node, choice.is_some())
            })
            .flatten();
        if was_visible && !open {
            self.close();
        }
        let active = active_node.filter(|_| open);
        let mut reveal = None;
        update_editor(ui, anchor, |widget| {
            let dirty = widget.set_suggestion_popup(open, active, None);
            if !dirty.is_empty() {
                reveal = active;
            }
            dirty
        });
        if let Some(target) = reveal {
            ui.reveal_in_scroll(target);
        }
        choice
    }
}

fn select_editor_text(ui: &mut Ui<'_>, id: NodeId) {
    update_editor(ui, id, TextInputWidget::select_all);
}

pub(super) fn update_editor(
    ui: &mut Ui<'_>,
    id: NodeId,
    update: impl FnOnce(&mut TextInputWidget) -> crate::DirtyFlags,
) {
    let Some(widget) = ui
        .tree
        .pod_mut(id)
        .widget
        .as_deref_mut()
        .and_then(|widget| widget.as_any_mut().downcast_mut::<TextInputWidget>())
    else {
        return;
    };
    let dirty = update(widget);
    if !dirty.is_empty() {
        ui.tree.mark_dirty(id, dirty);
    }
}

fn ranked_matches<'a>(
    options: &[&'a str],
    query: &str,
    mut include: impl FnMut(&str) -> bool,
) -> Vec<(usize, &'a str)> {
    let items = options
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, label)| include(label))
        .map(|(index, label)| (label, (index, label)));
    rank_matches(items, query)
}
