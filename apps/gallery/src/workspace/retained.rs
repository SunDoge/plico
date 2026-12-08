use plico::{Localizer, SvgAsset};
use plico_tree::prelude::*;

use super::{Project, Workspace};
use crate::{i18n, icons};

impl Workspace {
    #[rustfmt::skip]
    pub fn show_retained(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let locale = i18n::catalog(language);
        let metrics = ui.theme().metrics;
        let space = f32::from(metrics.spacing);
        let size = f32::from(metrics.font_size);
        column().gap(space * 2.).shrink(0.).show(ui, |ui| {
            text(locale.text("project-workspace", "Project workspace")).font_size(f32::from(metrics.title_size))
                .weight(700).show(ui);
            text(locale.text(
                "choose-a-project-adjust-its-preferences-and-save-your-changes",
                "Choose a project, adjust its preferences, and save your changes.",
            )).font_size(size).color(Color::Muted).show(ui);
        });
        scroll().height(0.).min_height(0.).grow(1.).width_full().show(ui, |ui| {
            column().width_full().padding_y(space * 2.).padding_right(space * 6.).gap(space * 7.).show(ui, |ui| {
                self.show_projects(ui, locale, space, size);
                if let Some(project) = self.projects.iter_mut()
                    .find(|project| project.id == self.selected && !project.archived)
                {
                    let id = project.id;
                    if ui.keyed(id, |ui| {
                        column().width_full().gap(space * 3.)
                            .show(ui, |ui| preferences(ui, locale, project, space, size)).inner
                    }) {
                        project.archived = true;
                        self.selected = self.projects.iter().find(|p| !p.archived).map_or(0, |p| p.id);
                        ui.request_rebuild();
                    }
                }
                text(locale.text(
                    "preferences-and-archived-projects-are-kept-for-this-session",
                    "Preferences and archived projects are kept for this session.",
                )).font_size(size).color(Color::Muted).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    #[plico_tree::component]
    fn show_projects(&mut self, ui: &mut Ui<'_>, locale: &dyn Localizer, space: f32, size: f32) {
        column().gap(space * 3.).show(ui, |ui| {
            text(locale.text("projects", "Projects")).font_size(size + 2.).weight(650).show(ui);
            if self.projects.iter().all(|p| p.archived) {
                panel(None, None, |ui| {
                    column().gap(space * 3.).padding(space * 3.).show(ui, |ui| {
                        icon(&icons::FOLDER).size(28., 28.).color(Color::Muted).show(ui);
                        text(locale.text("no-active-projects", "No active projects")).font_size(size + 2.).weight(600)
                            .show(ui);
                        text(locale.text(
                            "your-projects-are-archived-restore-them-to-continue",
                            "Your projects are archived. Restore them to continue.",
                        )).font_size(size).color(Color::Muted).show(ui);
                        if action(
                            locale.text("restore-projects", "Restore projects"),
                            &icons::ARCHIVE_RESTORE,
                        ).show(ui).clicked()
                        {
                            for project in &mut self.projects {
                                project.archived = false;
                            }
                            self.selected = self.projects.first().map_or(0, |project| project.id);
                            ui.request_rebuild();
                        }
                    });
                }).show(ui);
                return;
            }

            row().gap(space * 3.).wrap(true).show(ui, |ui| {
                for project in self.projects.iter().filter(|p| !p.archived) {
                    let selected = self.selected == project.id;
                    if ui.keyed(project.id, |ui| {
                        project_tile(ui, project, selected, space, size)
                    }) && !selected
                    {
                        self.selected = project.id;
                        ui.request_rebuild();
                    }
                }
            });
        });
    }
}

#[rustfmt::skip]
fn project_tile(ui: &mut Ui<'_>, project: &Project, selected: bool, space: f32, size: f32) -> bool {
    let radius = f32::from(ui.theme().metrics.radius);
    let accent = if selected { Color::Accent } else { Color::Muted };
    button_base(project.name.as_str()).key(project.id).width(0.).grow(1.).min_width(140.).min_height(104.)
        .padding(space * 4.).radius(radius).align(Align::Start).selected(selected)
        .background(if selected { Color::Selection } else { Color::Panel }).border(
        1.,
        if selected { Color::Accent } else { Color::Border },
    ).hover_background(Color::ControlHover).pressed_background(Color::ControlPressed).show_children(ui, |ui| {
        column().width_full().min_width(0.).gap(space * 3.).show(ui, |ui| {
            row().width_full().min_width(0.).gap(space).show(ui, |ui| {
                icon(&icons::FOLDER).size(16., 16.).color(accent).show(ui);
                text(project.name.as_str()).grow(1.).ellipsis(true).font_size(size).weight(650)
                    .color(if selected { Color::Accent } else { Color::Foreground }).semantic_hidden().show(ui);
            });
            text(project.description.as_str()).font_size(size).color(Color::Muted).show(ui);
        });
    }).clicked()
}

#[rustfmt::skip]
fn preferences(
    ui: &mut Ui<'_>,
    locale: &dyn Localizer,
    project: &mut Project,
    space: f32,
    size: f32,
) -> bool {
    settings_section(
        ui,
        &locale.text("project-preferences", "Project preferences"),
        Some(&locale.text("workspace-preferences-description", "Changes apply only to the selected project.")),
        |ui| {
            row().padding_y(space * 4.).gap(space * 2.).align(Align::Center).show(ui, |ui| {
                icon(&icons::FOLDER).size(18., 18.).color(Color::Accent).show(ui);
                text(project.name.as_str()).font_size(size).weight(650).grow(1.).show(ui);
                text(locale.text("workspace-selected-project", "Selected project")).font_size(size)
                    .color(Color::Muted).show(ui);
            });
            divider().show(ui);
            settings_row(
                ui,
                &locale.text("workspace-updates", "Updates"),
                Some(&locale.text("workspace-updates-description", "Activity and important changes in this project.")),
                |ui| {
                    switch(locale.text("project-notifications", "Project notifications"),
                        &mut project.draft.notifications).show(ui);
                },
            );
            divider().show(ui);
            settings_row(
                ui,
                &locale.text("workspace-editing", "Editing"),
                Some(&locale.text("workspace-editing-description", "Allow this project to save automatically.")),
                |ui| {
                    checkbox(
                        locale.text("save-automatically", "Save automatically"),
                        &mut project.draft.autosave,
                    ).show(ui);
                },
            );
            divider().show(ui);
            save_actions(ui, locale, project, space, size);
        },
    );
    row().show(ui, |ui| {
        action(locale.text("archive-project", "Archive project"), &icons::ARCHIVE).show(ui).clicked()
    }).inner
}

#[rustfmt::skip]
fn save_actions(
    ui: &mut Ui<'_>,
    locale: &dyn Localizer,
    project: &mut Project,
    space: f32,
    size: f32,
) {
    let dirty = project.draft != project.saved;
    row().padding_y(space * 4.).gap(space * 3.).wrap(true).align(Align::Center).show(ui, |ui| {
        let status = if dirty {
            locale.text("unsaved-changes", "Unsaved changes")
        } else {
            locale.text("all-changes-saved", "All changes saved")
        };
        text(status).font_size(size).color(if dirty { Color::Accent } else { Color::Muted }).grow(1.).show(ui);
        row().gap(space * 2.).wrap(true).show(ui, |ui| {
            if button(locale.text("reset-changes", "Reset changes")).ghost().disabled(!dirty).show(ui).clicked() {
                project.draft = project.saved;
                ui.request_rebuild();
            }
            if action(locale.text("save-changes", "Save changes"), &icons::SAVE).primary().disabled(!dirty).show(ui)
                .clicked()
            {
                project.saved = project.draft;
                ui.request_rebuild();
            }
        });
    });
}

fn action<'a>(
    label: impl Into<std::borrow::Cow<'a, str>>,
    icon: &SvgAsset,
) -> plico_tree::widgets::Button<'a> {
    button(label).icon(icon)
}
