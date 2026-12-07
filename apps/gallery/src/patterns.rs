//! Desktop paradigms demo: tab strips, toolbars, toasts, drag surfaces,
//! breadcrumbs, indicators, steppers, split panes, a source list, a search
//! field, radios, links, router history, date and time inputs, and a find bar
//! (the shared widgets in plico::widgets, MyGO semantics).
mod retained;
pub(crate) use retained::NavigationAction;

use crate::heading;
use plico::{ContextMenuItem, prelude::*};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Patterns {
    tab: usize,
    toasts: ToastHost,
    toast_count: u32,
    #[serde(default)]
    save_menu: PopoverState,
    #[serde(default)]
    export_metadata: bool,
    dot: (f64, f64),
    crumb: usize,
    disk: f64,
    price_low: f64,
    price_high: f64,
    stars: u8,
    copies: f64,
    #[serde(skip)]
    refresh_until: Option<std::time::Duration>,
    #[serde(default = "default_amount")]
    amount: String,
    #[serde(default = "default_font")]
    font: String,
    #[serde(default)]
    city: String,
    #[serde(default = "default_tags")]
    tags: Vec<String>,
    #[serde(default = "default_filename")]
    filename: String,
    #[serde(default)]
    grid_item: Option<usize>,
    #[serde(default)]
    grid_opened: Option<usize>,
    #[serde(default = "default_grid_order")]
    grid_order: Vec<usize>,
    #[serde(default)]
    grid_names: std::collections::HashMap<usize, String>,
    #[serde(skip, default = "default_outline")]
    project_outline: OutlineState<u64>,
    #[serde(skip, default = "default_outline_table")]
    project_outline_table: OutlineTableState<u64>,
    #[serde(skip)]
    build_table: TableState,
    #[serde(skip)]
    build_interaction: usize,
    #[serde(skip)]
    dropped_builds: Vec<u64>,
    #[serde(skip)]
    dropped_label: Option<&'static str>,
    #[serde(skip)]
    native_drop: Option<String>,
    #[serde(skip)]
    native_drag_result: Option<String>,
    #[serde(skip, default = "default_build_order")]
    build_order: Vec<u64>,
    #[serde(default)]
    build_names: std::collections::HashMap<u64, String>,
    #[serde(default)]
    formatting: (bool, bool),
    #[serde(default)]
    hide_sample: bool,
    #[serde(default = "default_notification_channels")]
    notification_channels: (bool, bool),
    #[serde(default)]
    print_alerts: bool,
    pane: f32,
    mailbox: String,
    mail_open: bool,
    query: String,
    file: String,
    file_open: bool,
    tint: Color,
    email: String,
    size: String,
    birthday: CalendarDate,
    birthday_open: PopoverState,
    finding: bool,
    find_query: String,
    find_current: usize,
    tint_open: bool,
    meeting: TimeOfDay,
    alert: ModalState,
    deleted: usize,
    dismissed: usize,
    general_open: bool,
    privacy_open: bool,
}

fn default_amount() -> String {
    "1234.50".into()
}

fn default_notification_channels() -> (bool, bool) {
    (true, false)
}

fn default_font() -> String {
    "Inter".into()
}

fn default_tags() -> Vec<String> {
    vec!["Print".into(), "Proof".into()]
}

fn default_filename() -> String {
    "Untitled.md".into()
}

fn default_build_order() -> Vec<u64> {
    (0_u64..120).collect()
}

fn default_grid_order() -> Vec<usize> {
    (0..120).collect()
}

fn default_outline() -> OutlineState<u64> {
    let mut state = OutlineState::default();
    state.set_expanded(1, true);
    state
}

fn default_outline_table() -> OutlineTableState<u64> {
    let mut state = OutlineTableState::default();
    state.set_expanded(1, true);
    state
}

fn project_children(id: &u64) -> Option<&'static [u64]> {
    match id {
        1 => Some(&[2, 4]),
        2 => Some(&[3]),
        4 => Some(&[5]),
        _ => None,
    }
}

const fn project_label(id: &u64) -> &'static str {
    match id {
        1 => "Example project",
        2 => "src",
        3 => "main.rs",
        4 => "assets",
        5 => "logo.svg",
        _ => "README.md",
    }
}

impl Default for Patterns {
    fn default() -> Self {
        let mut build_table = TableState::default();
        build_table.selection = Some(Default::default());
        Self {
            tab: 0,
            toasts: ToastHost::default(),
            toast_count: 0,
            save_menu: PopoverState::default(),
            export_metadata: false,
            dot: (0., 0.),
            crumb: 0,
            disk: 42.,
            price_low: 200.,
            price_high: 800.,
            stars: 3,
            copies: 1.,
            refresh_until: None,
            amount: default_amount(),
            font: default_font(),
            city: String::new(),
            tags: default_tags(),
            filename: default_filename(),
            grid_item: None,
            grid_opened: None,
            grid_order: default_grid_order(),
            grid_names: Default::default(),
            project_outline: default_outline(),
            project_outline_table: default_outline_table(),
            build_table,
            build_interaction: 0,
            dropped_builds: Vec::new(),
            dropped_label: None,
            native_drop: None,
            native_drag_result: None,
            build_order: default_build_order(),
            build_names: Default::default(),
            formatting: (false, false),
            hide_sample: false,
            notification_channels: default_notification_channels(),
            print_alerts: false,
            pane: 200.,
            mailbox: "inbox".into(),
            mail_open: true,
            query: String::new(),
            file: "main.go".into(),
            file_open: true,
            tint: Color::Literal(0x3b82f6),
            email: String::new(),
            size: "Medium".into(),
            birthday: CalendarDate::new(2026, 11, 6).expect("demo date"),
            birthday_open: PopoverState::default(),
            finding: false,
            find_query: String::new(),
            find_current: 0,
            tint_open: false,
            meeting: TimeOfDay::new(15, 4).expect("demo time"),
            alert: ModalState::default(),
            deleted: 0,
            dismissed: 0,
            general_open: true,
            privacy_open: false,
        }
    }
}

impl Patterns {
    pub fn tick(&mut self) -> bool {
        !self.toasts.is_empty()
    }
}

#[component]
#[rustfmt::skip]
pub fn page(ui: &mut UiContext, state: &mut Patterns, router: &mut plico::Router<crate::Page>) {
    heading(ui, "Desktop patterns", "Tabs, toolbars, toasts and drag surfaces — the shared desktop widgets.");
    toolbar(ui).wrap(true) + |ui| {
        if button(ui).text("Toast").primary().clicked() {
            state.toast_count += 1;
            state.toasts.add(Toast::message(format!("Saved {} times", state.toast_count)));
        }
        if button(ui).text("Action toast").ghost().clicked() {
            state.toasts.add(Toast::message("Background task completed").with_action("Dismiss", || {}));
        }
        if button(ui).text("Failure").ghost().clicked() {
            state.toasts.add(Toast {
                kind: ToastKind::Error,
                description: Some("The disk filled up mid-write.".into()),
                ..Toast::message("Save failed")
            });
        }
        if button(ui).text("Sticky").ghost().clicked() {
            state.toasts.add(Toast::message("Still here until closed").sticky());
        }
        toolbar_spacer(ui);
        text!(ui, "{} in flight", state.toasts.len()).color(Color::Muted);
    };
    row(ui).gap(8).align(Align::Center) + |ui| {
        let save = primary_split_button(ui, &mut state.save_menu, "Save") + |ui| {
            if menu_item(ui, "Save a copy").subtitle("Keep the original unchanged").clicked() {
                state.toasts.add(Toast::message("Copy saved"));
            }
        };
        if save.action.clicked() {
            state.toasts.add(Toast::message("Saved"));
        }
        let export = native_split_button(ui, "Export").items(|| {
            vec![
                ContextMenuCommand::new("pdf", "Export as PDF…")
                    .subtitle("Preserve text and vector artwork")
                    .tooltip("Create a PDF copy")
                    .into(),
                ContextMenuItem::Item {
                    id: "image".into(),
                    label: "Export as image…".into(),
                    enabled: true,
                    checked: false,
                },
                ContextMenuItem::Checkbox {
                    id: "metadata".into(),
                    label: "Include metadata".into(),
                    enabled: true,
                    checked: state.export_metadata,
                },
                ContextMenuItem::Submenu {
                    label: "More formats".into(),
                    items: vec![
                        ContextMenuItem::Item {
                            id: "archive".into(),
                            label: "Archive".into(),
                            enabled: false,
                            checked: false,
                        },
                        ContextMenuItem::Item {
                            id: "text".into(),
                            label: "Plain text…".into(),
                            enabled: true,
                            checked: false,
                        },
                    ],
                },
            ]
        });
        if let Some(selection) = export.menu {
            if selection.command == "metadata" {
                state.export_metadata = !state.export_metadata;
                let status = if state.export_metadata { "Metadata enabled" } else { "Metadata disabled" };
                state.toasts.add(Toast::message(status));
            } else {
                state.toasts.add(Toast::message(format!("Exported {}", selection.command)));
            }
        }
        if export.action.clicked() {
            state.toasts.add(Toast::message("Exported"));
        }
    };
    panel(ui, "Formatting toolbar") + |ui| {
        toolbar(ui).aria_label("Formatting") + |ui| {
            let (bold, accent) = &mut state.formatting;
            toggle_group(ui, "Text style") + |ui| {
                toggle_button(ui, "Bold", bold).response();
                toggle_button(ui, "Accent", accent).response();
            };
            toggle_button(ui, "Hide sample", &mut state.hide_sample).response();
        };
        if !state.hide_sample {
            text(ui, "The quick brown fox jumps over the lazy dog.")
                .weight(if state.formatting.0 { 700 } else { 400 })
                .color(if state.formatting.1 { Color::Accent } else { Color::Foreground });
        }
    };
    separator(ui);
    if tabs(ui, &mut state.tab, &["Overview", "Details", "Activity"]) {
        ui.request_rebuild();
    }
    column(ui).height(0.).grow(1.).gap(16).scroll_y(true).padding_right(24) + |ui| {
        panel(ui, None) + |ui| {
            match state.tab {
                0 => {
                    text(ui, "Overview").font_size(16).weight(650);
                    text(ui, "Click a tab above; the strip reports the change and the tab underlines with the accent color.")
                        .color(Color::Muted);
                }
                1 => {
                    text(ui, "Details").font_size(16).weight(650);
                    text(ui, "Each tab keeps its semantic role for screen readers; each tab reports its selected state.")
                        .color(Color::Muted);
                }
                _ => {
                    text(ui, "Activity").font_size(16).weight(650);
                    text(ui, "Use the toolbar to try transient messages, errors and persistent notifications.")
                        .color(Color::Muted);
                }
            };
        };
        panel(ui, "Grid view") + |ui| {
            let order = &state.grid_order;
            let names = state.grid_names.clone();
            let name = |id| {
                names.get(&id).cloned().unwrap_or_else(|| format!("Project {:03}", id + 1))
            };
            let files = grid_view(ui, order.len(), 118., 64.).height(160.).aria_label("Project files")
                .select(&mut state.grid_item).reorderable(true).cells_labeled(
                |i| order[i],
                |i| name(order[i]),
                |ui, i| {
                    let _ = column(ui).grow(1.).width_percent(100.).gap(4).align(Align::Center)
                        .justify(Justify::Center) + |ui|
                    {
                        icon(ui, &crate::icons::FOLDER).color(Color::Accent);
                        let id = order[i];
                        let mut title = name(id);
                        if editable_text(ui, &mut title).justify(Justify::Center).changed() {
                            state.grid_names.insert(id, title);
                        }
                    };
                },
            );
            if let Some(index) = files.submitted {
                state.grid_opened = order.get(index).copied();
            }
            if let Some(drop) = files.reordered {
                let selected = state.grid_item.and_then(|index| order.get(index)).copied();
                let insert =
                    drop.before - drop.items.partition_point(|&index| index < drop.before);
                let moved: Vec<_> = drop.items.into_iter().rev().map(|index| state.grid_order.remove(index))
                    .collect();
                state.grid_order.splice(insert..insert, moved.into_iter().rev());
                state.grid_item = selected.and_then(|id| state.grid_order.iter().position(|&item| item == id));
                ui.request_rebuild();
            }
            if let Some(index) = state.grid_opened {
                text!(ui, "Opened {}", name(index)).color(Color::Muted);
            }
        };
        panel(ui, "Project outline") + |ui| {
            outline(ui).height(184.).aria_label("Project outline").generation(1).rows(
                &mut state.project_outline,
                &[1, 6],
                project_children,
                |&id| id.into(),
                project_label,
                |ui, id| {
                    if matches!(id, 1 | 2 | 4) {
                        icon(ui, &crate::icons::FOLDER);
                    }
                    text(ui, project_label(id)).ellipsis(true);
                },
            );
        };
        panel(ui, "Outline table") + |ui| {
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
            outline_table(ui).height(184.).virtual_columns(true).aria_label("Project outline table")
                .generation(1).rows(
                &mut state.project_outline_table,
                &columns,
                &[1, 6],
                project_children,
                |&id| id.into(),
                project_label,
                |ui, id, column| {
                    let folder = project_children(id).is_some();
                    match column {
                        0 => {
                            text(ui, project_label(id)).ellipsis(true);
                        }
                        1 => {
                            text(ui, if folder { "Folder" } else { "File" });
                        }
                        _ if !folder => {
                            text!(ui, "{} KB", id * 3);
                        }
                        _ => {}
                    }
                },
            );
        };
        panel(ui, "Build table").description("Select a project and press F2 to rename it.") + |ui| {
            if segmented(ui, &mut state.build_interaction, &["Select cells", "Reorder rows", "Drag rows"]) {
                ui.request_rebuild();
            }
            let reorder = state.build_interaction == 1;
            let value_drag = state.build_interaction == 2;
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
            let mut builds = state.build_order.clone();
            let names = state.build_names.clone();
            let project_name = |id| {
                names.get(&id).cloned().unwrap_or_else(|| format!("Project {:03}", id + 1))
            };
            let time = |id: u64| 180 + (id * 37) % 900;
            if !reorder {
                builds.sort_by(|&a, &b| {
                    for sort in &state.build_table.sort {
                        let order = match sort.column {
                            "time" => time(a).cmp(&time(b)),
                            _ => project_name(a).cmp(&project_name(b)),
                        };
                        if !order.is_eq() {
                            return if sort.descending { order.reverse() } else { order };
                        }
                    }
                    a.cmp(&b)
                });
            }
            let rows: Vec<_> = builds.chunks(12).flat_map(|group| {
                std::iter::once(None).chain(group.iter().copied().map(Some))
            }).collect();
            let table = table(ui).height(196.).virtual_columns(true).cell_select(state.build_interaction == 0)
                .reorderable(reorder).aria_label("Recent builds")
                .section_headers(|index| rows[index].is_none());
            let table = if value_drag {
                table.drag_rows(|indices| {
                    Some(indices.iter().filter_map(|&index| rows[index]).collect::<Vec<_>>())
                })
            } else {
                table
            };
            let response = table.header_cell(|ui, column| {
                if column == 1 {
                    icon(ui, &crate::icons::CLOCK).size(13., 13.).color(Color::Muted);
                }
            }).header_menu(|column| {
                let reset = |id: &str, label: &str| ContextMenuItem::Item {
                    id: id.into(),
                    label: label.into(),
                    enabled: true,
                    checked: false,
                };
                match column {
                    Some(_) => vec![
                        reset("reset-width", "Reset column width"),
                        reset("reset-all", "Reset columns"),
                    ],
                    None => vec![reset("reset-all", "Reset columns")],
                }
            }).cell_menu(|_, _| {
                vec![ContextMenuItem::Item {
                    id: "select-row".into(),
                    label: "Select row".into(),
                    enabled: true,
                    checked: false,
                }]
            }).rows(
                &mut state.build_table,
                &columns,
                rows.len(),
                |index| rows[index].unwrap_or(120 + index as u64).into(),
                |index| {
                    rows[index].map_or_else(|| format!("Batch {}", index / 13 + 1), project_name)
                },
                |ui, index, column| {
                    let Some(id) = rows[index] else {
                        text!(ui, "Batch {}", index / 13 + 1);
                        return;
                    };
                    match column {
                        0 => {
                            let mut name = project_name(id);
                            if editable_text(ui, &mut name).changed() {
                                state.build_names.insert(id, name);
                            }
                        }
                        1 => {
                            text!(ui, "{} ms", time(id));
                        }
                        _ => {
                            text(ui, if id % 7 == 0 { "Queued" } else { "Ready" });
                        }
                    }
                },
            );
            if let Some(drop) = response.reordered {
                let moved: Vec<_> =
                    drop.rows.iter().filter_map(|&index| rows[index]).collect();
                let destination = rows[..drop.before].iter().flatten().filter(|id| !moved.contains(id)).count();
                state.build_order.retain(|id| !moved.contains(id));
                state.build_order.splice(destination..destination, moved);
                ui.request_rebuild();
            }
            if let Some(command) = response.header_command {
                if command.command == "reset-all" {
                    state.build_table.columns = TableLayout::default();
                } else if command.command == "reset-width"
                    && let Some(column) = command.column
                {
                    state.build_table.columns.widths.remove(columns[column].id);
                }
                ui.request_rebuild();
            }
            if let Some(command) = response.cell_command {
                state.build_table.selected = Some(command.row_key);
                if let Some(selection) = &mut state.build_table.selection {
                    selection.clear();
                    selection.insert(command.row_key);
                }
                state.build_table.cells.all = true;
                ui.request_rebuild();
            }
            if value_drag {
                let radius = f32::from(ui.theme().metrics.surface_radius());
                column(ui).width_percent(100.).padding(12.).radius(radius).background(Color::Surface) + |ui| {
                    let drop = ui.drop_target::<Vec<u64>>();
                    if let Some(value) = drop.dropped {
                        state.dropped_builds.clone_from(value.as_ref());
                    }
                    if let Some(value) = drop.over {
                        text!(ui, "Release to drop {} build(s)", value.len()).color(Color::Accent);
                    } else if state.dropped_builds.is_empty() {
                        text(ui, "Drop builds here").color(Color::Muted);
                    } else {
                        let builds = state.dropped_builds.iter().map(|id| format!("{:03}", id + 1))
                            .collect::<Vec<_>>().join(", ");
                        text!(ui, "Received projects {builds}").ellipsis(true);
                    }
                };
            }
        };
        panel(ui, "Drag and drop") + |ui| {
            let radius = f32::from(ui.theme().metrics.surface_radius());
            row(ui).width_percent(100.).gap(8.) + |ui| {
                column(ui).padding(12.).radius(radius).background(Color::Control) + |ui| {
                    let drag = ui.drag("Release notes");
                    text(ui, "Release notes").color(if drag.dragging {
                        Color::Muted
                    } else {
                        Color::Foreground
                    });
                };
                column(ui).min_width(0.).grow(1.).padding(12.).radius(radius).background(Color::Surface) + |ui| {
                    let target = ui.drop_target::<&'static str>();
                    if let Some(label) = target.dropped.as_deref() {
                        state.dropped_label = Some(*label);
                    }
                    if target.over.is_some() {
                        text(ui, "Release to drop").color(Color::Accent);
                    } else {
                        text(ui, state.dropped_label.unwrap_or("Drop a label here")).ellipsis(true);
                    }
                };
            };
            row(ui).width_percent(100.).gap(8.) + |ui| {
                column(ui).padding(12.).radius(radius).background(Color::Control) + |ui| {
                    let drag = ui.native_drag(
                        &[
                            DropData::Text("Release notes from Plico".into()),
                            DropData::Html("<p>Release notes from <strong>Plico</strong></p>".into()),
                        ],
                        &[DropAction::Copy],
                    );
                    if let Some(outcome) = drag.outcome {
                        state.native_drag_result = Some(match outcome {
                            NativeDragOutcome::Dropped(_) => {
                                "Release notes sent".into()
                            }
                            NativeDragOutcome::Canceled => "Drag canceled".into(),
                            NativeDragOutcome::Failed(error) => error,
                        });
                    }
                    text(ui, "Drag to another app").color(if drag.dragging {
                        Color::Muted
                    } else {
                        Color::Foreground
                    });
                };
                column(ui).min_width(0.).grow(1.).padding(12.).radius(radius).background(Color::Surface) + |ui| {
                    let response = ui.native_drop(
                        &[
                            DropFormat::Text,
                            DropFormat::UriList,
                            DropFormat::Html,
                            DropFormat::Png,
                        ],
                        &[DropAction::Copy],
                    );
                    if let Some(drop) = response.dropped {
                        state.native_drop =
                            drop.data.into_iter().next().map(|data| match data {
                                DropData::Text(text) | DropData::Html(text) => {
                                    text.to_string()
                                }
                                DropData::Png(bytes) => {
                                    format!("PNG ({} bytes)", bytes.len())
                                }
                                DropData::Uris(uris) => uris.join(", "),
                            });
                    }
                    if response.over.is_some() {
                        text(ui, "Release to import").color(Color::Accent);
                    } else {
                        text(
                            ui,
                            state.native_drop.as_deref().unwrap_or("Drop text, files, HTML or PNG"),
                        ).ellipsis(true);
                    }
                };
            };
            if let Some(status) = &state.native_drag_result {
                text(ui, status).ellipsis(true).color(Color::Muted);
            }
        };
        panel(ui, "Navigation and indicators")
            .description("Breadcrumb links, a leveled meter, a spinning indicator and a star rating, ported from MyGO.")
        + |ui|
        {
            if breadcrumbs(ui, &["Macintosh HD", "Users", "ada", "Documents"], &mut state.crumb) {
                ui.request_rebuild();
            }
            text!(ui, "Chosen: {}", state.crumb).color(Color::Muted);
            separator(ui);
            meter(ui, "Disk", state.disk, 0.0..=100.0, MeterLevels {
                warning: Some(80.),
                critical: Some(95.),
            });
            let _ = slider(ui, "Disk used", &mut state.disk, 0.0..=100.0).step(1.);
            if range_slider(ui, "Price", &mut state.price_low, &mut state.price_high, 0.0..=1000.0).changed() {
                ui.request_rebuild();
            }
            text!(ui, "${:.0} – ${:.0}", state.price_low, state.price_high).color(Color::Muted);
            row(ui).gap(8).align(Align::Center) + |ui| {
                spinner(ui);
                text(ui, "Loading messages…").color(Color::Muted);
            };
            if rating(ui, &mut state.stars, 5) {
                ui.request_rebuild();
            }
            text!(ui, "{} of 5 stars", state.stars).color(Color::Muted);
            separator(ui);
            row(ui).gap(8).align(Align::Center) + |ui| {
                text!(ui, "{} copies", state.copies);
                stepper_labeled(ui, "Copies", &mut state.copies, 1.0..=99.0, 1.0);
            };
        };
        panel(ui, "Sticky header").description(
            "The header stays at the scroll port's top until its parent scrolls away.") + |ui|
        {
            let _ = column(ui).width_percent(100.).height(150.).scroll_y(true).scroll_overscroll(true).clip(true)
            + |ui|
            {
                let _ = column(ui).sticky(0.).height(28.).shrink(0.).width_percent(100.)
                    .background(Color::Panel).padding_x(8).align(Align::Center) + |ui|
                {
                    text(ui, "Pinned section").weight(650);
                };
                for index in 0..12 {
                    ui.keyed(index as u64, |ui| {
                        let _ = row(ui).height(26.).shrink(0.).width_percent(100.).padding_x(8)
                            .align(Align::Center) + |ui|
                        {
                            plico::text!(ui, "Scrollable row {}", index + 1);
                        };
                    });
                }
            };
        };
        panel(ui, "Scroll snapping") + |ui| {
            row(ui).width_percent(100.).height(96.).gap(12).scroll_x(true).scroll_snap(Snap::Mandatory) + |ui| {
                for page in 0..6u64 {
                    ui.keyed(page, |ui| {
                        column(ui).width(200.).height(80.).shrink(0.).snap_align_x(Align::Start).padding(12)
                            .radius(8.).background(Color::Control) + |ui|
                        {
                            text!(ui, "Page {}", page + 1).weight(650);
                        };
                    });
                }
            };
        };
        panel(ui, "Pull to refresh").description("Pull down from the top of the list, then release.") + |ui| {
            let now = ui.now();
            state.refresh_until = state.refresh_until.filter(|until| *until > now);
            let list = column(ui).width_percent(100.).height(200.).clip(true)
                .pull_to_refresh(state.refresh_until.is_some()) + |ui|
            {
                for index in 0..8 {
                    ui.keyed(index as u64, |ui| {
                        row(ui).height(28.).shrink(0.).padding_x(8).align(Align::Center) + |ui| {
                            plico::text!(ui, "Item {}", index + 1);
                        };
                    });
                }
            };
            if list.clicked() {
                state.refresh_until = Some(now + std::time::Duration::from_secs(1));
            }
            if let Some(until) = state.refresh_until {
                ui.request_rebuild_at(until);
            }
        };
        panel(ui, "Resizable split").description("Drag or use the arrow keys. Double-click the divider to reset.")
        + |ui|
        {
            let _ = split_pane(ui, &mut state.pane).reset(200.).panes(
                |ui| {
                    column(ui).padding(12).height(150.).background(Color::Panel) + |ui| {
                        text(ui, "Sidebar").weight(650);
                    };
                },
                |ui| {
                    column(ui).padding(12).height(150.) + |ui| {
                        text(ui, "Content").weight(650);
                        text(
                            ui,
                            "The divider moves the first pane and keeps the rest.",
                        ).color(Color::Muted);
                    };
                },
            );
        };
        panel(ui, "Source list and search").description(
            "A sidebar of sections with icon items and a search field, ported from MyGO.") + |ui|
        {
            row(ui).gap(16).align(Align::Start) + |ui| {
                let _ = sidebar(ui).width(220.).height(200.) + |ui| {
                    sidebar_section(
                        ui,
                        "Mailboxes",
                        Some(&mut state.mail_open),
                        |ui| {
                            sidebar_choice_with(
                                ui,
                                "inbox",
                                &mut state.mailbox,
                                "Inbox",
                                Some(&crate::icons::FOLDER),
                                |ui| {
                                    badge(ui, "12");
                                },
                            );
                            sidebar_choice(ui, "sent", &mut state.mailbox, "Sent",
                                Some(&crate::icons::MESSAGE_SQUARE));
                            sidebar_choice(ui, "archive", &mut state.mailbox, "Archive",
                                Some(&crate::icons::ARCHIVE));
                        },
                    );
                    sidebar_section(ui, "Tags", None, |ui| {
                        sidebar_choice(ui, "work", &mut state.mailbox, "Work", None);
                        sidebar_choice(ui, "receipts", &mut state.mailbox, "Receipts", None);
                    });
                };
                column(ui).gap(8.).grow(1.) + |ui| {
                    search_field(ui, "Search mail", "Search mail", &mut state.query);
                    text!(ui, "Query: {}", state.query).color(Color::Muted);
                    text!(ui, "Mailbox: {}", state.mailbox).color(Color::Muted);
                    text(ui, "Click a sidebar item, collapse Mailboxes, or clear the search text.")
                        .color(Color::Muted);
                };
            };
        };
        panel(ui, "Tree").description("A disclosure tree of files, ported from MyGO's Tree/TreeItem.") + |ui| {
            tree(ui, |ui| {
                let branch = tree_item(
                    ui,
                    "src",
                    state.file == "src",
                    Some(&mut state.file_open),
                    0,
                    |ui| {
                        if tree_item(ui, "main.go", state.file == "main.go", None, 1, |_| {}).clicked() {
                            state.file = "main.go".into();
                        }
                        if tree_item(ui, "widgets.rs", state.file == "widgets.rs", None, 1, |_| {}).clicked() {
                            state.file = "widgets.rs".into();
                        }
                    },
                );
                if branch.clicked() {
                    state.file = "src".into();
                }
                if tree_item(ui, "Cargo.toml", state.file == "Cargo.toml", None, 0, |_| {}).clicked() {
                    state.file = "Cargo.toml".into();
                }
            });
            text!(ui, "Selected: {}", state.file).color(Color::Muted);
        };
        panel(ui, "Color picker").description(
            "Adjust hue, saturation, brightness and opacity, or enter a hex color.") + |ui|
        {
            row(ui).gap(16.).align(Align::Start) + |ui| {
                column(ui).gap(8.).width(260.) + |ui| {
                    if color_picker(ui, &mut state.tint) {
                        ui.request_rebuild();
                    }
                };
                column(ui).gap(8.).grow(1.) + |ui| {
                    text(ui, "Preview").font_size(12).color(Color::Muted);
                    color_well(ui, "Tint", &mut state.tint, &mut state.tint_open);
                    column(ui).width(140.).height(80.).radius(8.).background(state.tint)
                        .border(1., Color::Border) + |_ui|
                    {};
                };
            };
        };
        panel(ui, "Form fields").description(
            "Click a label to focus its field. Help and validation appear under the control.") + |ui|
        {
            form(ui, |ui| {
                let error = if !state.email.is_empty() && !state.email.contains('@') {
                    "Enter an email address."
                } else {
                    ""
                };
                let _ = field(ui, "Email").description("For receipts.").error(error) + |ui| {
                    text_input_string(ui, "", &mut state.email);
                };
                let _ = field(ui, "Copies").description("How many to print.") + |ui| {
                    number_input(ui, "Copies", &mut state.copies, 1.0, 99.0, 1.0);
                };
                let _ = field(ui, "Amount") + |ui| {
                    decimal_input(ui, "Amount", &mut state.amount, "0", "", "0.01");
                };
                let _ = field(ui, "Font") + |ui| {
                    combobox_with(
                        ui,
                        "Font",
                        &mut state.font,
                        &["Inter", "Instrument Sans", "IBM Plex Mono", "Manrope"],
                        SuggestionFieldOptions {
                            width: Some(px(200.)),
                            ..Default::default()
                        },
                    );
                };
                let _ = field(ui, "City") + |ui| {
                    autocomplete_with(
                        ui,
                        "City",
                        &mut state.city,
                        &["Hong Kong", "New York", "York", "Tokyo", "Taipei"],
                        SuggestionFieldOptions {
                            width: Some(px(200.)),
                            placeholder: "City",
                            ..Default::default()
                        },
                    );
                };
                let _ = field(ui, "Tags") + |ui| {
                    token_field(
                        ui,
                        "Tags",
                        &mut state.tags,
                        &["Print", "Proof", "Layout", "Archive"],
                    ).placeholder("Add a tag…").response();
                };
                let _ = field(ui, "Filename").description("Double-click or press Enter to rename.") + |ui| {
                    editable_text(ui, &mut state.filename).response();
                };
                let (mail, calendar) = &mut state.notification_channels;
                checkbox_group(
                    ui,
                    "Notifications",
                    &mut [
                        CheckboxGroupItem::new("mail", "Mail", mail),
                        CheckboxGroupItem::new("calendar", "Calendar", calendar),
                    ],
                );
            });
            let control = row(ui).gap(8.).align(Align::Center).children(|ui| {
                let (control, _) = ui.capture_control(|ui| {
                    switch(ui, "", &mut state.print_alerts);
                });
                let (label, _) = ui.capture_element(|ui| {
                    text(ui, "Print job alerts");
                });
                ui.labelled_by(control, label);
                control
            }).inner;
            let (help, _) = ui.capture_element(|ui| {
                text(ui, "Report print queue failures.").color(Color::Muted);
            });
            ui.described_by(control, help);
        };
        panel(ui, "Radios, links and history").description(
            "Radio buttons, text links and router history buttons, ported from MyGO.") + |ui|
        {
            radio_group(ui, |ui| {
                for size in ["Small", "Medium", "Large"] {
                    ui.keyed(size, |ui| {
                        if radio(ui, size, state.size == size).clicked() {
                            state.size = size.into();
                        }
                    });
                }
            });
            route_link(ui, "Open the workspace", router, crate::Page::Workspace);
            link_url(ui, "Plico on GitHub", "https://github.com/SunDoge/plico");
            row(ui).gap(4.) + |ui| {
                router.set_history_label(|page| page.label().to_owned());
                back_button(ui, router);
                forward_button(ui, router);
            };
        };
        panel(ui, "Date input").description("An ISO date field with a calendar popover, ported from MyGO.") + |ui| {
            if date_input(ui, "Birthday", &mut state.birthday, &mut state.birthday_open) {
                ui.request_rebuild();
            }
            text!(
                ui,
                "Chosen {}-{:02}-{:02}",
                state.birthday.year(),
                state.birthday.month(),
                state.birthday.day()
            ).color(Color::Muted);
        };
        panel(ui, "Find bar").description(
            "A query field with match status, previous/next and Done, ported from MyGO.") + |ui|
        {
            const SAMPLE: &str = "the quick brown fox jumps over the lazy dog; the fox naps";
            if button(ui).text(if state.finding { "Close find bar" } else { "Open find bar" }).ghost().clicked() {
                state.finding = !state.finding;
            }
            let matches = if state.find_query.is_empty() {
                0
            } else {
                SAMPLE.matches(state.find_query.as_str()).count()
            };
            if find_bar(ui, &mut state.finding, &mut state.find_query, matches, &mut state.find_current).changed() {
                ui.request_rebuild();
            }
            text!(ui, "Sample: {SAMPLE}").color(Color::Muted);
            if !state.find_query.is_empty() && matches > 0 {
                text!(ui, "Match {} of {matches}", state.find_current + 1).color(Color::Muted);
            }
        };
        panel(ui, "Alert dialog").description("A modal alert returning the chosen button, ported from MyGO.") + |ui| {
            if button(ui).text("Delete notes…").ghost().clicked() {
                state.alert.open();
            }
            text!(
                ui,
                "Deleted {} times; dismissed {} times",
                state.deleted,
                state.dismissed
            ).color(Color::Muted);
        };
        panel(ui, "Accordion").description("A bordered stack of collapsible sections, ported from MyGO.") + |ui| {
            accordion(ui, |ui| {
                let _ = collapsible(ui, "General", &mut state.general_open, |ui| {
                    text(ui, "General settings live here.").color(Color::Muted);
                });
                let _ = collapsible(ui, "Privacy", &mut state.privacy_open, |ui| {
                    text(ui, "Privacy settings live here.").color(Color::Muted);
                });
            });
        };
        panel(ui, "Time input").description(
            "Use Left and Right to select a segment, Up and Down to step it, or type digits.") + |ui|
        {
            if time_input(ui, "Meeting", &mut state.meeting) {
                ui.request_rebuild();
            }
            text!(ui, "Meeting at {}", state.meeting).color(Color::Muted);
        };
        crate::shader_demo(ui);
        panel(ui, "Drag surface").description("Hold the pointer down and move it: the dot follows the drag.") + |ui| {
            row(ui).height(120.) + |ui| {
                column(ui).grow(1.).height_percent(100.).radius(8.).background(Color::Surface)
                    .border(1., Color::Border) + |ui|
                {
                    column(ui).absolute(0., 0.).width_percent(100.).height_percent(100.) + |ui| {
                        drag_area(ui, &mut |dx, dy| {
                            state.dot.0 = (state.dot.0 + dx).clamp(-80., 80.);
                            state.dot.1 = (state.dot.1 + dy).clamp(-40., 40.);
                        });
                    };
                    let (x, y) = state.dot;
                    row(ui).width_percent(100.).height_percent(100.).align(Align::Center)
                        .justify(Justify::Center) + |ui|
                    {
                        column(ui).width(14.).height(14.).radius(7.).background(Color::Accent)
                            .translate(x as f32, y as f32).children(|_| {});
                    };
                };
            };
        };
        column(ui).selectable(true).padding(12).gap(8).radius(10.).background(Color::Panel)
            .border(1., Color::Border) + |ui|
        {
            text(ui, "Text selection").font_size(16).weight(650);
            text(ui, "Drag to select text across these paragraphs. Double-click a word, triple-click a paragraph, then Ctrl/Cmd+C to copy.")
                .color(Color::Muted);
            text(ui, "中文与日本語 · Selectable text · e\u{301} · 👩‍💻").font_size(18);
            text(ui, "Ctrl/Cmd+A selects this group; Escape clears the selection.").color(Color::Muted);
        };
    };
    // Overlay after the page so retiring cards remain above the content.
    toast_viewport(ui, &mut state.toasts);
    match alert_dialog(ui, &mut state.alert, "Delete notes?", "You can't undo this.", &["Cancel", "Delete"]) {
        1 => state.deleted += 1,
        ALERT_DISMISSED => state.dismissed += 1,
        _ => {}
    }
}
