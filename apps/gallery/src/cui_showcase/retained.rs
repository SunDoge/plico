//! Retained composition of the CUI release workspace.

use plico::{CalendarDate, WeekStart};
use plico_tree::prelude::*;

use super::CuiShowcase;

impl CuiShowcase {
    #[rustfmt::skip]
    #[plico_tree::component]
    pub(crate) fn show_retained(&mut self, ui: &mut Ui<'_>) {
        scroll().size_full().show_content(ui, crate::page::body(16.), |ui| {
            column().gap(5.).show(ui, |ui| {
                crate::page::title("Release workspace").show(ui);
                text("A dense, interactive composition of Plico controls based on CUI's component showcase.")
                    .color(Color::Muted).show(ui);
            });
            row().width_full().gap(16.).wrap(true).align(Align::Start).show(ui, |ui| {
                column().width(300.).grow(1.).min_width(280.).gap(16.).show(ui, |ui| {
                    runner_card(ui, self);
                    panel().title("Email me when").show(ui, |ui| {
                        setting_toggle(ui, "A build fails", "Only for branches you pushed to", &mut self.build_fails);
                        setting_toggle(ui, "A build recovers", "After at least one failure", &mut self.build_recovers);
                        setting_toggle(ui, "The nightly report is ready", "Every weekday at 07:00", &mut self
                            .nightly_report);
                    });
                    cache_card(ui);
                });
                column().width(420.).grow(1.35).min_width(360.).gap(16.).show(ui, |ui| {
                    metric_cards(ui);
                    schedule_card(ui, self);
                    build_chart(ui);
                });
                column().width(320.).grow(1.).min_width(300.).gap(16.).show(ui, |ui| {
                    reviewers_card(ui);
                    release_card(ui, self);
                    coverage_card(ui, self);
                    matrix_card(ui, &mut self.matrix);
                });
            });
            crate::page::fine_print("Composition adapted from CUI · MIT license · public Plico widgets only").show(ui);
        });
    }
}

#[rustfmt::skip]
#[plico_tree::component]
fn runner_card(ui: &mut Ui<'_>, state: &mut CuiShowcase) {
    panel().title("Add a runner").description("Runners pick up jobs for the platforms you choose.").show(ui, |ui| {
        segmented(&mut state.platform, &["Linux", "macOS", "Windows"]).show(ui);
        field("Name").child(text_input("Runner name", &mut state.runner_name).width_full()).show(ui);
        field("Address").child(text_input("Runner address", &mut state.address).width_full()).show(ui);
        field("Registration token").description("Shown once. Store it with the runner.").show(ui, |ui| {
            let metrics = ui.theme().metrics;
            control_row(4.).width_full().show(ui, |ui| {
                row().height(f32::from(metrics.control_height)).padding_x(12.).grow(1.).min_width(0.)
                    .align(Align::Center).radius(f32::from(metrics.radius)).background(Color::Control)
                    .border(1., Color::Border)
                    .child(text(if state.token_visible { "ck_live_A7y3QZx92M" } else { "••••••••••••••••••" }))
                    .show(ui);
                let label = if state.token_visible { "Hide" } else { "Show" };
                button(label).aria_label(format!("{label} registration token")).ghost()
                    .toggle_on_click(&mut state.token_visible).show(ui);
            });
        });
        button("Add runner").primary().width_full().show(ui);
    });
}

#[rustfmt::skip]
fn setting_toggle(ui: &mut Ui<'_>, title: &str, subtitle: &str, value: &mut bool) {
    ui.keyed(title, |ui| {
        control_row(12.).width_full().show(ui, |ui| {
            column().gap(2.).grow(1.).min_width(0.).show(ui, |ui| {
                text(title).weight(550).show(ui);
                crate::page::caption(subtitle).show(ui);
            });
            switch(title, value).indicator_only().show(ui);
        });
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn cache_card(ui: &mut Ui<'_>) {
    panel().title("Build cache").show(ui, |ui| {
        row().width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
            text("Used").weight(550).show(ui);
            text("68.4 / 100 GB").color(Color::Muted).show(ui);
        });
        row().size(FULL, 8.).radius(4.).background(Color::Control).child(
            box_().size(percent(68.4), FULL).radius(4.).background(Color::Foreground)).show(ui);
    });
}

#[rustfmt::skip]
fn metric_cards(ui: &mut Ui<'_>) {
    row().width_full().gap(16.).show(ui, |ui| {
        metric(ui, "Median build", "3m 42s", "↘ −17.6%", Color::Success, Color::Accent,
            [28., 20., 24., 16., 17., 11., 8., 4., 6., 0.]);
        metric(ui, "Flaky tests", "7", "↗ +2 this week", Color::Danger, Color::Danger,
            [2., 8., 1., 14., 7., 20., 14., 21., 28., 28.]);
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn metric(
    ui: &mut Ui<'_>,
    title: &str,
    value: &str,
    change: &str,
    tone: Color,
    fill: Color,
    bars: [f32; 10],
) {
    column().key(title).flex_width().show(ui, |ui| {
        panel().title(title).show(ui, |ui| {
            row().gap(8.).align(Align::End).show(ui, |ui| {
                text(value).font_size(27.).weight(650).show(ui);
                text(change).font_size(12.).weight(650).color(tone).show(ui);
            });
            row().height(34.).gap(3.).align(Align::End).show(ui, |ui| {
                for (index, value) in bars.into_iter().enumerate() {
                    box_().key(index).flex_width().height(value.max(3.)).radius(2.).background(fill).show(ui);
                }
            });
        });
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn schedule_card(ui: &mut Ui<'_>, state: &mut CuiShowcase) {
    panel().title("November 2026").show(ui, |ui| {
        row().width_full().gap(20.).wrap(true).align(Align::Start).show(ui, |ui| {
            grid().width(210.).grid_columns([fr(1.); 7]).column_gap(3.).row_gap(4.).show(ui, |ui| {
                for label in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] {
                    row().key(label).justify(Justify::Center).child(crate::page::fine_print(label)).show(ui);
                }
                let month = CalendarDate::new(2026, 11, 1).expect("valid release month");
                for date in month.month_grid(WeekStart::Monday).into_iter().flatten() {
                    let day = usize::from(date.day());
                    let outside = date.month() != month.month();
                    let selected = !outside && day == state.selected_day;
                    let color = match (selected, outside) {
                        (true, _) => Color::Panel,
                        (false, true) => Color::Muted,
                        _ => Color::Foreground,
                    };
                    let cell = button(day.to_string()).ghost().selected(selected).disabled(outside).square(28.)
                        .min_width(28.).padding(0.).radius(14.)
                        .background(if selected { Color::Foreground } else { Color::Panel }).text_color(color)
                        .font_size(12.).weight(if selected { 600 } else { 400 });
                    row().key(date).justify(Justify::Center).child(cell.on_click(|| state.selected_day = day))
                        .show(ui);
                }
            });
            column().width(150.).grow(1.).min_width(140.).gap(8.).show(ui, |ui| {
                text("Release 2.4").weight(650).show(ui);
                crate::page::caption("Pick a window while the on-call team is in.").show(ui);
                for (index, slot) in
                    ["09:00", "11:30", "14:00", "16:30"].into_iter().enumerate()
                {
                    let item = button(slot).key(slot).width_full().selected(state.selected_slot == index)
                        .when(state.selected_slot == index, |item| item.primary());
                    item.on_click(|| state.selected_slot = index).show(ui);
                }
            });
        });
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn build_chart(ui: &mut Ui<'_>) {
    panel().title("Build minutes").description("Linux and Windows runners · last 7 days").show(ui, |ui| {
        row().gap(16.).show(ui, |ui| {
            legend(ui, "Linux", Color::Accent);
            legend(ui, "Windows", Color::Warning);
        });
        row().height(190.).gap(12.).align(Align::End).show(ui, |ui| {
            for (day, linux, windows) in [
                ("Mon", 120., 72.),
                ("Tue", 145., 90.),
                ("Wed", 105., 76.),
                ("Thu", 158., 94.),
                ("Fri", 142., 86.),
                ("Sat", 34., 16.),
                ("Sun", 28., 13.),
            ] {
                column().key(day).flex_width().height_full().justify(Justify::End).gap(6.)
                    .align(Align::Center).show(ui, |ui| {
                        row().size(FULL, 160.).align(Align::End).gap(3.).show(ui, |ui| {
                            box_().flex_width().height(linux).radius(4.).background(Color::Accent).show(ui);
                            box_().flex_width().height(windows).radius(4.).background(Color::Warning)
                                .show(ui);
                        });
                        crate::page::fine_print(day).show(ui);
                    });
            }
        });
    });
}

#[rustfmt::skip]
fn legend(ui: &mut Ui<'_>, label: &str, color: Color) {
    control_row(6.).key(label).show(ui, |ui| {
        box_().square(8.).radius(2.).background(color).show(ui);
        crate::page::caption(label).show(ui);
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn reviewers_card(ui: &mut Ui<'_>) {
    panel().title("Reviewers").show(ui, |ui| {
        for (name, email, role) in [
            ("Jonas Berg", "jonas@northlight.io", "Required"),
            ("Priya Nair", "priya@harbor.dev", "Required"),
            ("Tomas Rivera", "tomas@kiln.app", "Optional"),
        ] {
            control_row(10.).key(email).show(ui, |ui| {
                avatar(name).size(34.).show(ui);
                column().gap(1.).grow(1.).min_width(0.).show(ui, |ui| {
                    text(name).weight(600).ellipsis(true).show(ui);
                    crate::page::fine_print(email).ellipsis(true).show(ui);
                });
                button(role).show(ui);
            });
        }
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn release_card(ui: &mut Ui<'_>, state: &mut CuiShowcase) {
    panel().title("Release candidate").description("Builds for all three platforms, signed.").show(ui, |ui| {
        text_input("Release URL", &mut state.release_url).width_full().show(ui);
        segmented(&mut state.release_access, &["Public", "Team only"]).aria_label("Release visibility")
            .fill_equally().show(ui);
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn coverage_card(ui: &mut Ui<'_>, state: &mut CuiShowcase) {
    panel().show(ui, |ui| {
        control_row(14.).show(ui, |ui| {
            column().position(Position::Relative).square(76.).show(ui, |ui| {
                progress_ring(0.763, 76.).stroke(7.).colors(Color::Foreground, Color::Border).show(ui);
                column().absolute_fill().center().child(text("76%").font_size(20.).weight(650)).show(ui);
            });
            column().gap(3.).show(ui, |ui| {
                text("Line coverage").weight(650).show(ui);
                crate::page::fine_print("76.3% on main, 3,912 of 5,127 lines.").show(ui);
            });
        });
        row().width_full().justify(Justify::SpaceBetween).show(ui, |ui| {
            text("Fail below").weight(550).show(ui);
            fmt!("{:.0}%", state.coverage_floor).color(Color::Muted).show(ui);
        });
        if slider("Fail below", &mut state.coverage_floor, 0.0..=100.0).width_full().show(ui).changed() {
            ui.request_rebuild();
        }
    });
}

#[rustfmt::skip]
#[plico_tree::component]
fn matrix_card(ui: &mut Ui<'_>, matrix: &mut [bool; 6]) {
    panel().title("Build matrix").show(ui, |ui| {
        row().gap(8.).wrap(true).show(ui, |ui| {
            for (label, selected) in ["x86-64", "ARM64", "Debug", "Release", "ASan", "MinGW"].into_iter().zip(matrix)
            {
                ui.keyed(label, |ui| {
                    if chip(label, *selected).show(ui) {
                        *selected = !*selected;
                        ui.request_rebuild();
                    }
                });
            }
        });
    });
}
