use super::*;

use std::rc::Rc;

#[rustfmt::skip]
#[plico_tree::component]
pub(super) fn show(ui: &mut Ui<'_>, state: &mut Patterns, view: &mut ViewState) {
    panel(Some("Grid view"), None, |ui| project_grid(ui, state, view)).show(ui);
    panel(Some("Project outline"), None, |ui| {
        outline().height(184.).aria_label("Project outline").generation(1).rows(
            ui,
            &mut state.project_outline,
            &[1, 6],
            project_children,
            |&id| id.into(),
            project_label,
            |ui, id| {
                if project_children(id).is_some() {
                    icon(&crate::icons::FOLDER).show(ui);
                }
                text(project_label(id)).ellipsis(true).show(ui);
            },
        );
    }).show(ui);
    panel(Some("Outline table"), None, |ui| {
        let columns = [
            TableColumnSpec {
                frozen: true,
                width: 176.,
                ..TableColumnSpec::new("project", "Project")
            },
            TableColumnSpec {
                width: 106.,
                ..TableColumnSpec::new("kind", "Kind")
            },
            TableColumnSpec {
                width: 104.,
                align: Justify::End,
                ..TableColumnSpec::new("bytes", "Size")
            },
        ];
        outline_table().height(184.).aria_label("Project outline table").generation(1).rows(
            ui,
            &mut state.project_outline_table,
            &columns,
            &[1, 6],
            project_children,
            |&id| id.into(),
            project_label,
            |ui, id, column| match column {
                0 => text(project_label(id)).ellipsis(true).show(ui),
                1 => text(if project_children(id).is_some() { "Folder" } else { "File" }).show(ui),
                _ if project_children(id).is_none() => {
                    text_fmt(format_args!("{} KB", id * 3)).show(ui)
                }
                _ => {}
            },
        );
    }).show(ui);
    panel(Some("Build table"), Some("Select a project and press F2 to rename it."), |ui| builds(ui, state)).show(ui);
    panel(Some("Drag and drop"), None, |ui| release_notes(ui, state)).show(ui);
}

fn project_name(names: &std::collections::HashMap<u64, String>, id: u64) -> String {
    names
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("Project {:03}", id + 1))
}

#[rustfmt::skip]
fn project_grid(ui: &mut Ui<'_>, state: &mut Patterns, view: &mut ViewState) {
    toggle_button("Reorder projects", &mut view.grid_reorder).show(ui);
    let order = &state.grid_order;
    let names = state.grid_names.clone();
    let name = |id: usize| {
        names.get(&id).cloned().unwrap_or_else(|| format!("Project {:03}", id + 1))
    };
    let mut moved = None;
    let mut selected_label = None;
    drag_drop_scope::<usize, _>(ui, |ui| {
        virtual_grid_view(order.len(), 118., 64.).width(Length::Percent(100.)).height(160.).aria_label("Project files")
            .select(&mut state.grid_item).cells_labeled(
            ui,
            |i| order[i],
            |i| name(order[i]),
            |ui, index| {
                let id = order[index];
                let (cell, _) = column().size_full().gap(4.).align(Align::Center).justify(Justify::Center)
                    .show_id(ui, |ui| {
                    if view.grid_reorder {
                        drag_source(id).show(ui, |ui| {
                            row().height(24.).align(Align::Center).gap(3.).show(ui, |ui| {
                                icon(&crate::icons::FOLDER).size(14., 14.).color(Color::Accent).show(ui);
                                text(name(id)).ellipsis(true).show(ui);
                            });
                        });
                    } else {
                        icon(&crate::icons::FOLDER).size(16., 16.).color(Color::Accent).show(ui);
                        let mut title = name(id);
                        let editor = editable_text(&mut title).show(ui);
                        if editor.changed {
                            state.grid_names.insert(id, title);
                        }
                        if editor.clicked {
                            selected_label = Some(index);
                        }
                    }
                });
                if let Some(from) = drop_target_for::<usize>(ui, cell).dropped
                    && from != id
                {
                    moved = Some((from, id));
                }
            },
        );
    });
    if let Some(index) = selected_label {
        state.grid_item = Some(index);
        ui.request_rebuild();
    }
    if let Some((from, before)) = moved {
        let selected = state.grid_item.and_then(|index| state.grid_order.get(index).copied());
        move_before(&mut state.grid_order, from, before);
        state.grid_item =
            selected.and_then(|id| state.grid_order.iter().position(|item| *item == id));
        ui.request_rebuild();
    }
    row().gap(8.).align(Align::Center).show(ui, |ui| {
        if button("Open project").disabled(state.grid_item.is_none()).show(ui).clicked() {
            state.grid_opened = state.grid_item.and_then(|index| state.grid_order.get(index).copied());
            ui.request_rebuild();
        }
        if let Some(id) = state.grid_opened {
            text_fmt(format_args!("Opened {}", name(id))).color(Color::Muted).show(ui);
        }
    });
}

fn move_before<T: Copy + Eq>(order: &mut Vec<T>, source: T, target: T) {
    if let Some(index) = order.iter().position(|id| *id == source) {
        order.remove(index);
        let index = order
            .iter()
            .position(|id| *id == target)
            .unwrap_or(order.len());
        order.insert(index, source);
    }
}

#[rustfmt::skip]
fn builds(ui: &mut Ui<'_>, state: &mut Patterns) {
    segmented(&mut state.build_interaction, &["Select cells", "Reorder rows", "Drag rows"]).show(ui);
    let reorder = state.build_interaction == 1;
    let external = state.build_interaction == 2;
    let columns = [
        TableColumnSpec {
            sortable: !reorder,
            frozen: true,
            width: 136.,
            min_width: 120.,
            ..TableColumnSpec::new("project", "Project")
        },
        TableColumnSpec {
            sortable: !reorder,
            width: 112.,
            min_width: 72.,
            align: Justify::End,
            ..TableColumnSpec::new("time", "Build time")
        },
        TableColumnSpec {
            width: 98.,
            ..TableColumnSpec::new("status", "Status")
        },
    ];
    let names = state.build_names.clone();
    let name = |id| project_name(&names, id);
    let time = |id| 180 + (id * 37) % 900;
    let mut order = state.build_order.clone();
    if !reorder {
        order.sort_by(|&a, &b| {
            for sort in &state.build_table.sort {
                let result = if sort.column == "time" { time(a).cmp(&time(b)) } else { name(a).cmp(&name(b)) };
                if !result.is_eq() {
                    return if sort.descending { result.reverse() } else { result };
                }
            }
            a.cmp(&b)
        });
    }
    let rows: Rc<[Option<u64>]> = order.chunks(12)
        .flat_map(|group| std::iter::once(None).chain(group.iter().copied().map(Some))).collect();
    let headers = Rc::clone(&rows);
    let mut moved = None;
    drag_drop_scope::<u64, _>(ui, |ui| {
        column().width_full().gap(8.).show(ui, |ui| {
            data_table().height(196.).cell_select(!reorder && !external).aria_label("Recent builds")
                .section_headers(move |index| headers[index].is_none()).rows(
                ui,
                &mut state.build_table,
                &columns,
                rows.len(),
                |index| rows[index].unwrap_or(120 + index as u64).into(),
                |index| rows[index].map_or_else(|| format!("Batch {}", index / 13 + 1), name),
                |ui, index, column_index| {
                    if let Some(id) = rows[index] {
                        match column_index {
                            0 if reorder || external => {
                                let (target, _) =
                                    row().width_full().height(24.).show_id(ui, |ui| {
                                        drag_source(id).show(ui, |ui| {
                                            text(name(id)).ellipsis(true).show(ui);
                                        });
                                    });
                                if reorder
                                    && let Some(source) =
                                        drop_target_for::<u64>(ui, target).dropped
                                    && source != id
                                {
                                    moved = Some((source, id));
                                }
                            }
                            0 => {
                                let mut label = name(id);
                                if editable_text(&mut label).show(ui).changed {
                                    state.build_names.insert(id, label);
                                }
                            }
                            1 => text_fmt(format_args!("{} ms", time(id))).show(ui),
                            _ => text(if id % 7 == 0 { "Queued" } else { "Ready" }).show(ui),
                        }
                    } else {
                        text_fmt(format_args!("Batch {}", index / 13 + 1)).show(ui);
                    }
                },
            );
            if external {
                let text_label = state.dropped_builds.first().map_or_else(|| "Drop builds here".to_owned(),
                    |id| format!("Received projects {:03}", id + 1));
                let (target, _) = row().width_full().height(44.).padding(8.).radius(8.).background(Color::Surface)
                    .show_id(ui, |ui| text(text_label).color(Color::Muted).show(ui));
                if let Some(id) = drop_target_for::<u64>(ui, target).dropped {
                    state.dropped_builds.clear();
                    state.dropped_builds.push(id);
                    ui.request_rebuild();
                }
            }
        });
    });
    if let Some((source, target)) = moved {
        move_before(&mut state.build_order, source, target);
        ui.request_rebuild();
    }
}

#[rustfmt::skip]
fn release_notes(ui: &mut Ui<'_>, state: &mut Patterns) {
    drag_drop_scope::<&'static str, _>(ui, |ui| {
        row().width_full().height(48.).gap(8.).show(ui, |ui| {
            drag_source("Release notes").show(ui, |ui| {
                row().padding(12.).radius(8.).background(Color::Control).show(ui, |ui| text("Release notes").show(ui));
            });
            let (id, _) = row().width(0.).grow(1.).padding(12.).background(Color::Surface).radius(8.).show_id(ui, |ui| {
                text(state.dropped_label.unwrap_or("Drop a label here")).ellipsis(true).show(ui);
            });
            if let Some(label) = drop_target_for::<&str>(ui, id).dropped {
                state.dropped_label = Some(label);
                ui.request_rebuild();
            }
        });
    });
}
