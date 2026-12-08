use super::*;

#[rustfmt::skip]
#[plico_tree::component]
pub(super) fn show(
    ui: &mut Ui<'_>,
    state: &mut Patterns,
    view: &mut ViewState,
    history: [bool; 2],
    action: &mut Option<NavigationAction>,
) {
    source_list(ui, state);
    form_fields(ui, state);
    panel(Some("Radios, links and history"), None, |ui| {
        let sizes = ["Small", "Medium", "Large"];
        let mut selected = sizes.iter().position(|size| *size == state.size).unwrap_or(1);
        if radio_group(&mut selected, &sizes).show(ui) {
            state.size = sizes[selected].into();
            ui.request_rebuild();
        }
        if link(ui, "Open the workspace") {
            *action = Some(NavigationAction::OpenWorkspace);
        }
        if link(ui, "Plico on GitHub") {
            *action = Some(NavigationAction::OpenRepository);
        }
        row().gap(4.).show(ui, |ui| {
            if button("Back").disabled(!history[0]).show(ui).clicked() {
                *action = Some(NavigationAction::Back);
            }
            if button("Forward").disabled(!history[1]).show(ui).clicked() {
                *action = Some(NavigationAction::Forward);
            }
        });
    }).show(ui);
    panel(Some("Date input"), None, |ui| {
        date_input("Birthday", &mut state.birthday).show(ui);
        text_fmt(format_args!(
            "Chosen {}-{:02}-{:02}",
            state.birthday.year(),
            state.birthday.month(),
            state.birthday.day()
        )).color(Color::Muted).show(ui);
    }).show(ui);
    find(ui, state);
    panel(Some("Alert dialog"), None, |ui| {
        if button("Delete notes…").ghost().show(ui).clicked() {
            view.alert = true;
        }
        text_fmt(format_args!(
            "Deleted {} times; dismissed {} times",
            state.deleted, state.dismissed
        )).color(Color::Muted).show(ui);
    }).show(ui);
    panel(Some("Accordion"), None, |ui| {
        accordion().show(ui, |ui| {
            accordion_item("General", &mut state.general_open).show(ui, |ui| {
                text("General settings live here.").color(Color::Muted).show(ui);
            });
            accordion_item("Privacy", &mut state.privacy_open).show(ui, |ui| {
                text("Privacy settings live here.").color(Color::Muted).show(ui);
            });
        });
    }).show(ui);
    panel(
        Some("Time input"),
        Some("Use Left and Right to select a segment, Up and Down to step it, or type digits."),
        |ui| {
            time_input("Meeting", &mut state.meeting).show(ui);
            text_fmt(format_args!("Meeting at {}", state.meeting)).color(Color::Muted).show(ui);
        },
    ).show(ui);
    shader_panel(ui, view);
}

#[rustfmt::skip]
#[plico_tree::component]
fn source_list(ui: &mut Ui<'_>, state: &mut Patterns) {
    panel(Some("Source list and search"), None, |ui| {
        row().gap(16.).wrap(true).align(Align::Start).show(ui, |ui| {
            sidebar().width(220.).height(200.).show(ui, |ui| {
                sidebar_section("Mailboxes").disclosure(&mut state.mail_open).show(ui, |ui| {
                    sidebar_choice("inbox", &mut state.mailbox, "Inbox").icon(&crate::icons::FOLDER).show(ui);
                    sidebar_choice("sent", &mut state.mailbox, "Sent").icon(&crate::icons::MESSAGE_SQUARE)
                        .show(ui);
                    sidebar_choice("archive", &mut state.mailbox, "Archive").icon(&crate::icons::ARCHIVE)
                        .show(ui);
                });
                sidebar_section("Tags").show(ui, |ui| {
                    sidebar_choice("work", &mut state.mailbox, "Work").show(ui);
                    sidebar_choice("receipts", &mut state.mailbox, "Receipts").show(ui);
                });
            });
            column().gap(8.).grow(1.).show(ui, |ui| {
                search_field("Search mail", &mut state.query).placeholder("Search mail").show(ui);
                text_fmt(format_args!("Query: {}", state.query)).color(Color::Muted).show(ui);
                text_fmt(format_args!("Mailbox: {}", state.mailbox)).color(Color::Muted).show(ui);
            });
        });
    }).show(ui);
    panel(Some("Tree"), None, |ui| {
        tree(ui, |ui| {
            let branch = tree_item(
                ui,
                "src",
                state.file == "src",
                Some(&mut state.file_open),
                0,
                |ui| {
                    for file in ["main.go", "widgets.rs"] {
                        ui.keyed(file, |ui| {
                            if tree_item(ui, file, state.file == file, None, 1, |_| {}).clicked() {
                                state.file = file.into();
                                ui.request_rebuild();
                            }
                        });
                    }
                },
            );
            if branch.clicked() {
                state.file = "src".into();
                ui.request_rebuild();
            }
            if tree_item(ui, "Cargo.toml", state.file == "Cargo.toml", None, 0, |_| {}).clicked() {
                state.file = "Cargo.toml".into();
                ui.request_rebuild();
            }
        });
        text_fmt(format_args!("Selected: {}", state.file)).color(Color::Muted).show(ui);
    }).show(ui);
}

#[rustfmt::skip]
#[plico_tree::component]
fn form_fields(ui: &mut Ui<'_>, state: &mut Patterns) {
    panel(
        Some("Color picker"),
        Some("Adjust hue, saturation, brightness and opacity, or enter a hex color."),
        |ui| {
            row().gap(16.).wrap(true).align(Align::Start).show(ui, |ui| {
                column().width(260.).show(ui, |ui| {
                    color_picker(&mut state.tint).show(ui);
                });
                column().gap(8.).grow(1.).show(ui, |ui| {
                    text("Preview").font_size(12.).color(Color::Muted).show(ui);
                    color_well("Tint", &mut state.tint).show(ui);
                    box_().size(140., 80.).radius(8.).background(state.tint).border(1., Color::Border).show(ui);
                });
            });
        },
    ).show(ui);
    panel(
        Some("Form fields"),
        Some("Click a label to focus its field. Help and validation appear under the control."),
        |ui| {
            form().show(ui, |ui| {
                let error = if !state.email.is_empty() && !state.email.contains('@') {
                    "Enter an email address."
                } else {
                    ""
                };
                field("Email").description("For receipts.").show(ui, |ui| {
                    if text_input("", &mut state.email).validation_error(error).show(ui).changed() {
                        ui.request_rebuild();
                    }
                });
                field("Copies").description("How many to print.").show(ui, |ui| {
                    number_input("Copies", &mut state.copies, 1.0..=99., 1.).show(ui);
                });
                field("Amount").show(ui, |ui| {
                    decimal_input("Amount", &mut state.amount, "0.01").min("0").show(ui);
                });
                field("Font").show(ui, |ui| {
                    combobox(
                        "Font",
                        &mut state.font,
                        &["Inter", "Instrument Sans", "IBM Plex Mono", "Manrope"],
                    ).width(200.).show(ui);
                });
                field("City").show(ui, |ui| {
                    autocomplete(
                        "City",
                        &mut state.city,
                        &["Hong Kong", "New York", "York", "Tokyo", "Taipei"],
                    ).width(200.).placeholder("City").show(ui);
                });
                field("Tags").show(ui, |ui| {
                    token_field(
                        "Tags",
                        &mut state.tags,
                        &["Print", "Proof", "Layout", "Archive"],
                    ).placeholder("Add a tag…").show(ui);
                });
                field("Filename").description("Double-click or press Enter to rename.").show(ui, |ui| {
                    editable_text(&mut state.filename).show(ui);
                });
                let (mail, calendar) = &mut state.notification_channels;
                checkbox_group(
                    ui,
                    "Notifications",
                    &mut [
                        CheckboxGroupItem::new("mail", "Mail", mail),
                        CheckboxGroupItem::new("calendar", "Calendar", calendar),
                    ],
                );
                field("Print job alerts").description("Report print queue failures.").show(ui, |ui| {
                    switch("", &mut state.print_alerts).show(ui);
                });
            });
        },
    ).show(ui);
}

#[rustfmt::skip]
#[plico_tree::component]
fn find(ui: &mut Ui<'_>, state: &mut Patterns) {
    const SAMPLE: &str = "the quick brown fox jumps over the lazy dog; the fox naps";
    panel(Some("Find bar"), None, |ui| {
        if button(if state.finding { "Close find bar" } else { "Open find bar" }).ghost().show(ui).clicked() {
            state.finding = !state.finding;
            ui.request_rebuild();
        }
        let matches = if state.find_query.is_empty() { 0 } else { SAMPLE.matches(state.find_query.as_str()).count() };
        if state.finding {
            state.find_current = state.find_current.min(matches.saturating_sub(1));
            let result = find_bar(&mut state.find_query, state.find_current, matches).show(ui);
            match result {
                Some(FindAction::Close) => state.finding = false,
                Some(FindAction::Next) if matches > 0 => {
                    state.find_current = (state.find_current + 1) % matches
                }
                Some(FindAction::Previous) if matches > 0 => {
                    state.find_current = (state.find_current + matches - 1) % matches
                }
                _ => {}
            }
            if result.is_some() {
                ui.request_rebuild();
            }
        }
        text_fmt(format_args!("Sample: {SAMPLE}")).color(Color::Muted).show(ui);
        if matches > 0 {
            text_fmt(format_args!(
                "Match {} of {matches}",
                state.find_current + 1
            )).color(Color::Muted).show(ui);
        }
    }).show(ui);
}

#[rustfmt::skip]
#[plico_tree::component]
fn shader_panel(ui: &mut Ui<'_>, view: &mut ViewState) {
    panel(Some("Custom shader"), None, |ui| {
        row().gap(8.).align(Align::Center).wrap(true).show(ui, |ui| {
            text("Exposure").font_size(12.).color(Color::Muted).show(ui);
            slider("Exposure", &mut view.exposure, -1.0..=1.).step(0.05).width(120.).show(ui);
            if button(if view.shader_paused { "Resume shader" } else { "Pause shader" }).ghost().show(ui).clicked() {
                view.shader_paused = !view.shader_paused;
                ui.request_rebuild();
            }
        });
        let _ = shader(&crate::AURORA).width_full().height(110.).values(&[view.exposure as f32])
            .animated(!view.shader_paused).show(ui);
    }).show(ui);
}
