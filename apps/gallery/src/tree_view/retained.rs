use plico::Localizer;
use plico_tree::prelude::*;

use super::{DEPLOYMENTS, TreeNode, TreeState, WORKSPACE, find, label};
use crate::{i18n, icons, legacy_icons};

pub struct TreePage {
    files: TreeState,
    deployments: TreeState,
}

impl Default for TreePage {
    fn default() -> Self {
        Self {
            files: TreeState::default(),
            deployments: TreeState::deployment(),
        }
    }
}

impl TreePage {
    #[rustfmt::skip]
    pub fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let l = i18n::catalog(language);
        column().gap(8.).shrink(0.).show(ui, |ui| {
            text(l.text("tree-title", "Tree navigation")).font_size(22.).weight(650).show(ui);
            text(l.text(
                "tree-description",
                "Explore a workspace and customize how each row is presented.",
            )).color(Color::Muted).show(ui);
        });
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().padding_right(24.).gap(20.).show(ui, |ui| {
                row().width_full().gap(20.).wrap(true).align(Align::Start).show(ui, |ui| {
                    card(360.).show(ui, |ui| {
                        text(l.text("tree-workspace", "Workspace navigation")).font_size(18.).weight(600).show(ui);
                        row().gap(8.).wrap(true).show(ui, |ui| {
                            if button(l.text("tree-expand-all", "Expand all")).ghost().font_size(13.).show(ui)
                                .clicked() {
                                self.files.expand_all(WORKSPACE);
                            }
                            if button(l.text("tree-collapse-all", "Collapse all")).ghost().font_size(13.).show(ui)
                                .clicked() {
                                self.files.expanded.clear();
                            }
                        });
                        divider().show(ui);
                        show_tree(ui, WORKSPACE, &mut self.files, l, false);
                        divider().show(ui);
                        selection(ui, WORKSPACE, &self.files, l);
                    });
                    card(320.).show(ui, |ui| {
                        text(l.text("tree-custom", "Application-rendered rows")).font_size(18.).weight(600).show(ui);
                        text(l.text("tree-custom-description", "The same navigation, with service labels and badges."))
                            .font_size(14.).color(Color::Muted).show(ui);
                        divider().show(ui);
                        show_tree(ui, DEPLOYMENTS, &mut self.deployments, l, true);
                        divider().show(ui);
                        selection(ui, DEPLOYMENTS, &self.deployments, l);
                    });
                });
                text(l.text("tree-hint",
                    "Use Tab to move between controls and Enter or Space to activate. Collapsing a folder keeps its selection."))
                    .font_size(14.).color(Color::Muted).show(ui);
            });
        });
    }
}

fn card(basis: f32) -> plico_tree::widgets::Flex {
    column()
        .flex_basis(basis)
        .grow(1.)
        .min_width(280.)
        .padding(20.)
        .gap(16.)
        .radius(12.)
        .background(Color::Panel)
        .border(1., Color::Border)
}

#[rustfmt::skip]
fn show_tree(
    ui: &mut Ui<'_>,
    roots: &'static [TreeNode],
    state: &mut TreeState,
    l: &dyn Localizer,
    custom: bool,
) {
    column().width_full().gap(2.).show(ui, |ui| {
        for (node, depth) in state.visible(roots) {
            let branch = !node.children.is_empty();
            let expanded = state.expanded.contains(node.id);
            let selected = state.selected.as_deref() == Some(node.id);
            let title = label(node, l);
            row().key(node.id).width_full().height(36.).shrink(0.).padding_left(depth as f32 * 16.).gap(2.)
                .align(Align::Center).show(ui, |ui| {
                    if branch {
                        let action = if expanded {
                            l.text("tree-collapse", "Collapse")
                        } else {
                            l.text("tree-expand", "Expand")
                        };
                        let asset = if expanded { &plico::icons::CHEVRON_DOWN } else { &plico::icons::CHEVRON_RIGHT };
                        if button("").aria_label(format!("{action} {title}")).aria_expanded(expanded).icon(asset)
                            .size(24., 30.).padding(0.).ghost().disabled(node.disabled).show(ui).clicked()
                        {
                            state.toggle(roots, node.id);
                            ui.request_rebuild();
                        }
                    } else {
                        box_().width(24.).shrink(0.).show(ui);
                    }
                    let item = button_base(title.as_ref()).width(0.).grow(1.).min_width(0.).height(34.).padding_x(8.)
                        .gap(8.).align(Align::Center).radius(6.).selected(selected).disabled(node.disabled)
                        .opacity(if node.disabled { 0.45 } else { 1. })
                        .background(if selected { Color::Selection } else { Color::Panel })
                        .hover_background(Color::ControlHover).pressed_background(Color::ControlPressed);
                    let item = if branch { item.aria_expanded(expanded) } else { item };
                    if item.show_children(ui, |ui| {
                        let asset = if !branch {
                            &legacy_icons::FILE_TEXT
                        } else if expanded { &legacy_icons::FOLDER_OPEN } else { &icons::FOLDER };
                        let foreground = if selected { Color::Accent } else { Color::Foreground };
                        icon(asset).size(16., 16.).color(foreground).show(ui);
                        text(title.as_ref()).font_size(14.).weight(if selected { 600 } else { 400 }).grow(1.)
                            .ellipsis(true).color(foreground).semantic_hidden().show(ui);
                        if custom {
                            let kind = if branch {
                                l.text("tree-group", "Group")
                            } else {
                                l.text("tree-service", "Service")
                            };
                            badge(&kind, Tone::Neutral).show(ui);
                        }
                    }).clicked()
                        && state.select(roots, node.id)
                    {
                        ui.request_rebuild();
                    }
                });
        }
    });
}

fn selection(ui: &mut Ui<'_>, roots: &[TreeNode], state: &TreeState, l: &dyn Localizer) {
    ui.scope(|ui| {
        row()
            .gap(8.)
            .wrap(true)
            .align(Align::Center)
            .show(ui, |ui| {
                text(l.text("tree-selected", "Selected node"))
                    .font_size(13.)
                    .color(Color::Muted)
                    .show(ui);
                let node = state.selected.as_deref().and_then(|id| find(roots, id));
                let title = node.map_or_else(|| l.text("tree-none", "None"), |node| label(node, l));
                text(title).font_size(14.).weight(600).show(ui);
            });
    });
}
