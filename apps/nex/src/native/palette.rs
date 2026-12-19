use super::chrome::tool;
use super::view::KEYS;
use super::*;
use crate::icons::{MOON, SUN, X};
use plico::InputNavigation;

#[component]
fn opacity_control(ui: &mut Ui, label: &'static str, value: &mut f64, disabled: bool) {
    row()
        .key(label)
        .width_full()
        .gap(8.)
        .align(Align::Center)
        .show(ui, |ui| {
            row().width(120.).show(ui, |ui| {
                text(label).show(ui);
            });
            slider(label, value, 0. ..=100.)
                .step(1.)
                .grow(1.)
                .min_width(0.)
                .disabled(disabled)
                .show(ui);
            row().width(42.).justify(Justify::End).show(ui, |ui| {
                text(format!("{value:.0}%")).show(ui);
            });
        });
}

impl Workspace {
    #[component]
    pub(super) fn overlay(&mut self, ui: &mut Ui) -> Option<Action> {
        let kind = self.last_dialog?;
        let title = match kind {
            Dialog::Commands => "Command palette",
            Dialog::Settings => "Settings",
            Dialog::Rename => "Rename session",
            Dialog::Activity => "Activity",
        };
        let mut result = None;
        let ms = if matches!(kind, Dialog::Settings | Dialog::Rename) {
            220
        } else {
            160
        };
        let mut panel = modal(title, self.dialog.is_some())
            .width(380.)
            .gap(8.)
            .tween(std::time::Duration::from_millis(ms), chrome::ease())
            .backdrop_alpha(89);
        if self.glass.enabled && !ui.display_preferences().reduce_transparency {
            panel = panel.material(chrome::glass(true));
        }
        let modal = panel.show(ui, |ui| {
            row()
                .width_full()
                .align(Align::Center)
                .justify(Justify::SpaceBetween)
                .show(ui, |ui| {
                    text(title).font_size(16.).weight(650).show(ui);
                    if tool(ui, &X, "Dismiss") {
                        result = Some(Action::Cancel);
                    }
                });
            if kind == Dialog::Settings {
                let previous = self.glass;
                let reduced = ui.display_preferences().reduce_transparency;
                row().width_full().align(Align::Center).show(ui, |ui| {
                    switch("Glass background", &mut self.glass.enabled)
                        .disabled(reduced)
                        .show(ui);
                });
                let disabled = reduced || !self.glass.enabled;
                opacity_control(
                    ui,
                    "Window opacity",
                    &mut self.glass.window_opacity,
                    disabled,
                );
                opacity_control(
                    ui,
                    "Terminal opacity",
                    &mut self.glass.terminal_opacity,
                    disabled,
                );
                // The window and panes were declared before the settings overlay.
                if previous != self.glass {
                    ui.request_rebuild();
                }
                row().width_full().align(Align::Center).show(ui, |ui| {
                    text("Appearance").grow(1.).show(ui);
                    if tool(ui, if self.light { &MOON } else { &SUN }, "Toggle theme") {
                        result = Some(Action::Light);
                    }
                });
                row()
                    .width_full()
                    .gap(8.)
                    .align(Align::Center)
                    .show(ui, |ui| {
                        text("Terminal font size").grow(1.).show(ui);
                        if button("−").show(ui).clicked() {
                            result = Some(Action::Font(-1.));
                        }
                        text(format!("{} px", self.font)).show(ui);
                        if button("+").show(ui).clicked() {
                            result = Some(Action::Font(1.));
                        }
                    });
                if button("Rename session").width_full().show(ui).clicked() {
                    result = Some(Action::Dialog(Dialog::Rename));
                }
                return;
            }
            let edit = text_input("Search or rename", &mut self.input)
                .width_full()
                .placeholder(if kind == Dialog::Rename {
                    "Session name"
                } else {
                    "Type to filter…"
                })
                .navigation(true)
                .request_focus(std::mem::take(&mut self.autofocus))
                .show(ui);
            if edit.navigation() == Some(InputNavigation::Cancel) {
                result = Some(Action::Cancel);
                return;
            }
            let enter = edit.submitted();
            if edit.changed() {
                self.choice = 0;
            }
            if kind == Dialog::Rename {
                if button("Save")
                    .primary()
                    .disabled(self.input.trim().is_empty())
                    .show(ui)
                    .clicked()
                    || enter
                {
                    result = Some(Action::Rename);
                }
                return;
            }
            let query = self.input.trim().to_lowercase();
            let mut options = Vec::new();
            if kind == Dialog::Activity {
                for tab in &self.tabs {
                    let p = &self.panes[&tab.active];
                    let label = format!(
                        "{}  /  {}",
                        tab.session,
                        tab.name.as_ref().unwrap_or(&p.title)
                    );
                    options.push((
                        label,
                        p.status.clone().unwrap_or_default(),
                        Action::Select(tab.id),
                    ));
                }
            } else {
                for ((name, action), key) in self.commands().into_iter().zip(KEYS) {
                    options.push((name.to_owned(), key.label(), action));
                }
                options.push((
                    "Settings".into(),
                    String::new(),
                    Action::Dialog(Dialog::Settings),
                ));
            }
            options.retain(|(name, _, _)| name.to_lowercase().contains(&query));
            let count = options.len();
            if count == 0 {
                text("No matches").color(Color::Muted).show(ui);
                return;
            }
            let delta = match edit.navigation() {
                Some(InputNavigation::Next) => 1,
                Some(InputNavigation::Previous) => -1,
                Some(InputNavigation::PageUp) => -6,
                Some(InputNavigation::PageDown) => 6,
                _ => 0,
            };
            self.choice = self.choice.saturating_add_signed(delta).min(count - 1);
            if enter {
                result = Some(options[self.choice].2);
            }
            scroll()
                .width_full()
                .max_height(336.)
                .fit_content()
                .reveal_item(Some(self.choice), 28.)
                .show(ui, |ui| {
                    column().width_full().show(ui, |ui| {
                        for (i, (name, hint, action)) in options.into_iter().enumerate() {
                            if button_base(name.as_str())
                                .key(i)
                                .width_full()
                                .height(28.)
                                .padding_x(9.)
                                .radius(7.)
                                .background(if self.choice == i {
                                    Color::Selection
                                } else {
                                    Color::Rgba(0)
                                })
                                .hover_background(Color::ControlHover)
                                .align(Align::Center)
                                .show_children(ui, |ui| {
                                    text(&name).grow(1.).font_size(13.).ellipsis(true).show(ui);
                                    text(&hint).color(Color::Muted).font_size(12.).show(ui);
                                })
                                .response
                                .clicked()
                            {
                                result = Some(action);
                            }
                        }
                    });
                });
        });
        if modal.dismissed() {
            Some(Action::Cancel)
        } else {
            result
        }
    }
}
