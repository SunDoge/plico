//! Retained desktop patterns and interactions.

use plico_tree::prelude::*;

use super::{Patterns, project_children, project_label};

mod collections;
mod fields;

#[derive(Clone, Copy)]
pub(crate) enum NavigationAction {
    OpenWorkspace,
    Back,
    Forward,
    OpenRepository,
}

#[derive(Default)]
struct ViewState {
    save_menu: bool,
    alert: bool,
    grid_reorder: bool,
    exposure: f64,
    shader_paused: bool,
}

impl Patterns {
    #[rustfmt::skip]
    #[plico_tree::component]
    pub(crate) fn show_retained(
        &mut self,
        ui: &mut Ui<'_>,
        history: [bool; 2],
    ) -> Option<NavigationAction> {
        ui.local(ViewState::default, |view, ui| {
            let mut navigation = None;
            column().size_full().gap(8.).show(ui, |ui| {
                text("Desktop patterns").font_size(28.).weight(750).show(ui);
                text("Tabs, toolbars, toasts and drag surfaces — the shared desktop widgets.").color(Color::Muted)
                    .show(ui);
                actions(ui, self, view);
                tabs(&mut self.tab, &["Overview", "Details", "Activity"]).show(ui);
                crate::page::scroll().gap(16.).padding_right(24.).show(ui, |ui| {
                    overview(ui, self);
                    collections::show(ui, self, view);
                    native_transfer(ui, self);
                    indicators(ui, self);
                    scrolling(ui, self);
                    fields::show(ui, self, view, history, &mut navigation);
                    drag_surface(ui, self);
                    column().width_full().selectable(true).padding(12.).gap(8.).radius(10.)
                        .background(Color::Panel).show(ui, |ui| {
                        text("Text selection").font_size(16.).weight(650).show(ui);
                        text("Drag to select text across these paragraphs. Double-click a word, triple-click a paragraph, then Ctrl/Cmd+C to copy.")
                            .show(ui);
                        text("中文与日本語 · Selectable text · e\u{301} · 👩‍💻").font_size(18.).show(ui);
                        text("Ctrl/Cmd+A selects this group; Escape clears the selection.").color(Color::Muted)
                            .show(ui);
                    });
                });
            });
            toast_viewport(&mut self.toasts).show(ui);
            let choices = ["Cancel", "Delete"].map(AlertButton::new);
            match alert_dialog(ui, &mut view.alert, "Delete notes?", "You can't undo this.", &choices) {
                Some(AlertChoice::Action(1)) => { self.deleted += 1; ui.request_rebuild(); }
                Some(_) => { self.dismissed += 1; ui.request_rebuild(); }
                None => {}
            }
            navigation
        })
    }
}

#[rustfmt::skip]
#[plico_tree::component]
fn actions(ui: &mut Ui<'_>, state: &mut Patterns, view: &mut ViewState) {
    use plico::{ContextMenuCommand, ContextMenuItem, widgets::ToastKind};
    toolbar().wrap(true).show(ui, |ui| {
        if button("Toast").primary().show(ui).clicked() {
            state.toast_count += 1;
            state.toasts.add(Toast::message(format!("Saved {} times", state.toast_count)));
        }
        button("Action toast").ghost().on_click(|| {
            state.toasts.add(Toast::message("Background task completed").with_action("Dismiss", || {}))
        }).show(ui);
        if button("Failure").ghost().show(ui).clicked() {
            state.toasts.add(Toast {
                kind: ToastKind::Error,
                description: Some("The disk filled up mid-write.".into()),
                ..Toast::message("Save failed")
            });
        }
        button("Sticky").ghost().on_click(|| {
            state.toasts.add(Toast::message("Still here until closed").sticky())
        }).show(ui);
        spacer().show(ui);
        fmt!("{} in flight", state.toasts.len()).color(Color::Muted).show(ui);
    });
    control_row(8.).show(ui, |ui| {
        row().width(124.).show(ui, |ui| {
            match split_button("Save", &mut view.save_menu).primary().show(ui, &["Save a copy"])
            {
                Some(SplitAction::Menu(0)) => {
                    state.toasts.add(Toast::message("Copy saved"));
                }
                Some(SplitAction::Primary) => {
                    state.toasts.add(Toast::message("Saved"));
                }
                _ => {}
            }
        });
        button("Export").on_click(|| state.toasts.add(Toast::message("Exported"))).show(ui);
        let metadata = state.export_metadata;
        if let Some(selection) = native_menu_button("Export formats").show(ui, || {
            vec![
                ContextMenuCommand::new("pdf", "Export as PDF…")
                    .subtitle("Preserve text and vector artwork")
                    .tooltip("Create a PDF copy")
                    .into(),
                ContextMenuCommand::new("image", "Export as image…").into(),
                ContextMenuItem::Checkbox {
                    id: "metadata".into(),
                    label: "Include metadata".into(),
                    enabled: true,
                    checked: metadata,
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
                        ContextMenuCommand::new("text", "Plain text…").into(),
                    ],
                },
            ]
        }) {
            if selection == "metadata" {
                state.export_metadata = !state.export_metadata;
                state.toasts.add(Toast::message(if state.export_metadata {
                    "Metadata enabled"
                } else {
                    "Metadata disabled"
                }));
            } else {
                state.toasts.add(Toast::message(format!("Exported {}", selection)));
            }
        }
    });
    panel().title("Formatting toolbar").show(ui, |ui| {
        toolbar().aria_label("Formatting").show(ui, |ui| {
            toggle_button("Bold", &mut state.formatting.0).show(ui);
            toggle_button("Accent", &mut state.formatting.1).show(ui);
            toggle_button("Hide sample", &mut state.hide_sample).show(ui);
        });
        if !state.hide_sample {
            text("The quick brown fox jumps over the lazy dog.").weight(if state.formatting.0 { 700 } else { 400 })
                .color(if state.formatting.1 { Color::Accent } else { Color::Foreground }).show(ui);
        }
    });
}

#[plico_tree::component]
fn overview(ui: &mut Ui<'_>, state: &Patterns) {
    let [title, body] = match state.tab {
        1 => [
            "Details",
            "Each tab reports its selected state to assistive technology.",
        ],
        2 => [
            "Activity",
            "Use the toolbar to try transient messages, errors and persistent notifications.",
        ],
        _ => [
            "Overview",
            "Click a tab above to switch between the desktop patterns.",
        ],
    };
    panel().title(title).description(body).show(ui, |_| {});
}

#[rustfmt::skip]
#[plico_tree::component]
fn indicators(ui: &mut Ui<'_>, state: &mut Patterns) {
    panel().title("Navigation and indicators").show(ui, |ui| {
        if let Some(chosen) = breadcrumbs(&["Macintosh HD", "Users", "ada", "Documents"]).show(ui) {
            state.crumb = chosen;
            ui.request_rebuild();
        }
        fmt!("Chosen: {}", state.crumb).color(Color::Muted).show(ui);
        divider().show(ui);
        gauge("Disk", state.disk, 0.0..=100.).levels(MeterLevels {
            warning: Some(80.),
            critical: Some(95.),
        }).show(ui);
        if slider("Disk used", &mut state.disk, 0.0..=100.).step(1.).show(ui).changed() {
            ui.request_rebuild();
        }
        range_slider("Price", &mut state.price_low, &mut state.price_high, 0.0..=1000.).show(ui);
        fmt!("${:.0} – ${:.0}", state.price_low, state.price_high).color(Color::Muted).show(ui);
        control_row(8.).show(ui, |ui| {
            spinner(16.).show(ui);
            text("Loading messages…").color(Color::Muted).show(ui);
        });
        let mut stars = usize::from(state.stars);
        rating(ui, "Rating", &mut stars, 5);
        state.stars = stars as u8;
        fmt!("{stars} of 5 stars").color(Color::Muted).show(ui);
        control_row(8.).show(ui, |ui| {
            stepper(ui, "Copies", &mut state.copies, 1.0..=99., 1.);
            fmt!("{:.0} copies", state.copies).show(ui);
        });
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn scrolling(ui: &mut Ui<'_>, state: &mut Patterns) {
    panel().title("Sticky header").show(ui, |ui| {
        column().width_full().gap(2.).show(ui, |ui| {
            row().size(FULL, 28.).padding_x(8.).align(Align::Center).background(Color::Control)
                .child(text("Pinned section").weight(650)).show(ui);
            scroll().size(FULL, 122.).show(ui, |ui| {
                for index in 0..12 {
                    row().key(index).size(FULL, 26.).padding_x(8.).align(Align::Center)
                        .child(fmt!("Scrollable row {}", index + 1)).show(ui);
                }
            });
        });
    });
    panel().title("Scroll snapping").show(ui, |ui| {
        scroll().axis(ScrollAxis::Horizontal).size(FULL, 96.).gap(12.).snap(Snap::Mandatory)
            .aria_label("Snap pages").show(ui, |ui| {
                for page in 0..6 {
                    column().key(page).size(200., 80.).padding(12.).radius(8.).background(Color::Control)
                        .snap_align(Align::Start).child(fmt!("Page {}", page + 1).weight(650)).show(ui);
                }
            });
    });
    panel().title("Pull to refresh").description("Pull down from the top of the list, then release.").show(ui, |ui| {
        let now = ui.now();
        state.refresh_until = state.refresh_until.filter(|end| *end > now);
        let response = scroll().size(FULL, 200.).track_pull_to_refresh().show(ui, |ui| {
            for index in 0..8 {
                row().key(index).height(28.).padding_x(8.).align(Align::Center)
                    .child(fmt!("Item {}", index + 1)).show(ui);
            }
        });
        if response.clicked() {
            state.refresh_until = Some(now + Duration::from_secs(1));
        }
        if let Some(until) = state.refresh_until {
            ui.request_rebuild_at(until);
            control_row(8.).show(ui, |ui| {
                spinner(16.).show(ui);
                text("Refreshing…").show(ui);
            });
        }
    });
    panel().title("Resizable split")
        .description("Drag or use the arrow keys. Double-click the divider to reset.").show(ui, |ui| {
            split_pane(&mut state.pane).height(150.).reset(200.).show(
                ui,
                |ui| {
                    column().size_full().padding(12.).background(Color::Panel).child(text("Sidebar").weight(650))
                        .show(ui);
                },
                |ui| {
                    column().size_full().padding(12.).show(ui, |ui| {
                        text("Content").weight(650).show(ui);
                        text("The divider moves the first pane and keeps the rest.").color(Color::Muted).show(ui);
                    });
                },
            );
        });
}

#[rustfmt::skip]
#[plico_tree::component]
fn drag_surface(ui: &mut Ui<'_>, state: &mut Patterns) {
    panel().title("Drag surface")
        .description("Hold the pointer down and move it: the dot follows the drag.").show(ui, |ui| {
            let drag = drag_area("Move marker").size(FULL, 120.).radius(8.).background(Color::Surface)
                .align(Align::Center).justify(Justify::Center).show(ui, |ui| {
                    row().square(14.).radius(7.).background(Color::Accent)
                        .translate(state.dot.0 as f32, state.dot.1 as f32).show_empty(ui);
                });
            if drag.delta != (0., 0.) {
                state.dot.0 += drag.delta.0;
                state.dot.1 += drag.delta.1;
                ui.request_rebuild();
            }
        });
}

#[rustfmt::skip]
#[plico_tree::component]
fn native_transfer(ui: &mut Ui<'_>, state: &mut Patterns) {
    use plico::{DropData, DropFormat, NativeDragOptions, NativeDragOutcome, transfer};
    use std::sync::OnceLock;

    static RELEASE_NOTES: OnceLock<transfer::Data> = OnceLock::new();
    let notes = RELEASE_NOTES.get_or_init(|| {
        let text =
            transfer::Representation::bytes(transfer::TEXT, b"Release notes from Plico".as_slice()).unwrap();
        let html = transfer::Representation::bytes(transfer::HTML,
            b"<p>Release notes from <strong>Plico</strong></p>".as_slice()).unwrap();
        transfer::Data::new([transfer::Item::new([text, html]).unwrap()])
    });

    panel().title("Drag between applications").show(ui, |ui| {
        row().width_full().gap(8.).show(ui, |ui| {
            drag_area("Drag to another app").padding(12.).radius(8.).background(Color::Control)
                .native_drag(notes.clone(), NativeDragOptions::default()).show(ui, |ui, response| {
                    if let Some(outcome) = response.outcome {
                        state.native_drag_result = Some(match outcome {
                            NativeDragOutcome::Dropped(_) => "Release notes sent".into(),
                            NativeDragOutcome::Canceled => "Drag canceled".into(),
                            NativeDragOutcome::Failed(error) => error,
                        });
                    }
                    text("Drag to another app").color(if response.dragging { Color::Muted } else { Color::Foreground })
                        .show(ui);
                });
            native_drop_target(
                &[
                    DropFormat::Text,
                    DropFormat::UriList,
                    DropFormat::Html,
                    DropFormat::Png,
                ],
                &[],
            ).min_width(0.).grow(1.).padding(12.).radius(8.).background(Color::Surface).show(ui, |ui, response| {
                for drop in response.dropped {
                    if let Some(data) = drop.data.into_iter().next() {
                        state.native_drop = Some(match data {
                            DropData::Text(text) | DropData::Html(text) => text.to_string(),
                            DropData::Uris(uris) => uris.join(", "),
                            DropData::Png(bytes) => format!("PNG ({} bytes)", bytes.len()),
                        });
                    }
                }
                if response.over.is_some() {
                    text("Release to import").color(Color::Accent).show(ui);
                } else {
                    text(
                        state.native_drop.as_deref().unwrap_or("Drop text, files, HTML or PNG"),
                    ).ellipsis(true).show(ui);
                }
            });
        });
        if let Some(status) = &state.native_drag_result {
            text(status.as_str()).ellipsis(true).color(Color::Muted).show(ui);
        }
    });
}
