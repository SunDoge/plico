//! Deterministic reference sheet rendered via `plico-tree` and `PreviewScenario::render_tree`.
use plico_desktop::{PreviewError, PreviewScenario, PreviewViewport};
use plico_tree::prelude::*;

struct Controls {
    dark: bool,
    value: String,
    checked: bool,
    selected: usize,
    month: plico::CalendarState,
}

struct Families {
    dark: bool,
    tree_open: bool,
    general_open: bool,
    privacy_open: bool,
    selected: usize,
    tint: Color,
}

impl TreeView for Families {
    #[rustfmt::skip]
    #[plico_tree::component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(20.).gap(12.).show(ui, |ui| {
            text("MyGO component families").show(ui);
            row().gap(24.).align(Align::Start).show(ui, |ui| {
                column().width(320.).gap(12.).show(ui, |ui| {
                    panel().show(ui, |ui| {
                        tree_item(ui, "src", false, Some(&mut self.tree_open), 0, |ui| {
                            tree_item(ui, "main.rs", true, None, 1, |_| {});
                            tree_item(ui, "lib.rs", false, None, 1, |_| {});
                        });
                        tree_item(ui, "Cargo.toml", false, None, 0, |_| {});
                    });
                    accordion().show(ui, |ui| {
                        accordion_item("General", &mut self.general_open).child(text("Shared settings")).show(ui);
                        accordion_item("Privacy", &mut self.privacy_open).child(text("Private settings")).show(ui);
                    });
                    let options = ["Stable", "Beta", "Nightly"].into_iter().enumerate()
                        .map(|(index, label)| SelectOption::new(index, index, label)).collect::<Vec<_>>();
                    select("Release", &mut self.selected, &options).show(ui);
                    button("Tooltip anchor").tooltip("Reference tooltip").show(ui);
                });
                column().width(400.).gap(12.).show(ui, |ui| {
                    let columns = [
                        TableColumn::new("Name", 1.),
                        TableColumn::new("Status", 0.6),
                    ];
                    column().size(400., 170.).clip(true).show(ui, |ui| {
                        table_header(&columns).show(ui);
                        table_row("Renderer", &columns, &["Renderer", "Ready"]).show(ui);
                        table_row("Runtime", &columns, &["Runtime", "Active"]).show(ui);
                        table_row("Desktop", &columns, &["Desktop", "Review"]).show(ui);
                    });
                    color_picker(&mut self.tint).show(ui);
                });
            });
        });
    }

    fn theme(&self) -> Theme {
        Theme::from_dark(self.dark)
    }
}

impl TreeView for Controls {
    #[rustfmt::skip]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(20.).gap(12.).show(ui, |ui| {
            text("MyGO reference controls").show(ui);
            row().gap(8.).show(ui, |ui| {
                button("Ordinary").show(ui);
                button("Primary").primary().show(ui);
                button("Disabled").disabled(true).show(ui);
            });
            toolbar().child(button("Toolbar action").ghost()).show(ui);
            text_input("Name", &mut self.value).width(240.).show(ui);
            checkbox("Remember this device", &mut self.checked).show(ui);
            switch("", &mut self.checked).show(ui);
            segmented(&mut self.selected, &["Password", "Passphrase", "Username"]).show(ui);
            column().size(240., 120.).show(ui, |ui| {
                sidebar().size(240., FULL).show(ui, |ui| {
                    sidebar_entry("Inbox", true).show(ui);
                    sidebar_entry("Archive", false).show(ui);
                });
            });
            calendar(&mut self.month).browse(true).show(ui);
            control_row(12.).show(ui, |ui| {
                badge("12", Tone::Neutral).show(ui);
                avatar("A").size(32.).show(ui);
                avatar("花").size(32.).show(ui);
            });
            progress_bar("Download", 0.5).heading(true).show(ui);
        });
    }

    fn theme(&self) -> Theme {
        Theme::from_dark(self.dark)
    }
}

fn main() -> Result<(), PreviewError> {
    let output = std::path::PathBuf::from(
        std::env::var_os("PLICO_STYLE_OUTPUT").unwrap_or_else(|| "reports/mygo-widgets".into()),
    );
    for (name, dark) in [("light", false), ("dark", true)] {
        let scenario: PreviewScenario<()> = PreviewScenario {
            viewport: PreviewViewport {
                width: 560,
                height: 760,
                scale: 1.,
            },
            ..Default::default()
        };
        scenario
            .render_tree(|_| Controls {
                dark,
                value: "Agjpqy 中文 É".into(),
                checked: true,
                selected: 0,
                month: {
                    let date = plico::CalendarDate::new(2026, 10, 8).expect("valid calendar seed");
                    plico::CalendarState::new(date).with_selected(date)
                },
            })?
            .write_png(output.join(format!("plico-{name}.png")))
            .map_err(|source| PreviewError::Capture { source })?;

        let scenario: PreviewScenario<()> = PreviewScenario {
            viewport: PreviewViewport {
                width: 800,
                height: 760,
                scale: 1.,
            },
            ..Default::default()
        };
        scenario
            .render_tree(|_| Families {
                dark,
                tree_open: true,
                general_open: true,
                privacy_open: false,
                selected: 0,
                tint: Color::Literal(0x3b82f6),
            })?
            .write_png(output.join(format!("plico-families-{name}.png")))
            .map_err(|source| PreviewError::Capture { source })?;
    }
    Ok(())
}
