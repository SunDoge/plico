use plico::Localizer;
use plico_tree::prelude::*;

use super::{COLUMNS, PROJECTS, Project, Sort, Status, TableState};
use crate::{i18n, legacy_icons};

impl TableState {
    #[rustfmt::skip]
    pub fn show_retained(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        let l = i18n::catalog(language);
        column().gap(8.).shrink(0.).show(ui, |ui| {
            text(l.text("table-title", "Project table")).font_size(22.).weight(650).show(ui);
            text(l.text(
                "table-description",
                "Filter, sort and select the projects you want to work on.",
            )).color(Color::Muted).show(ui);
        });
        scroll().width_full().height(0.).min_height(0.).grow(1.).show(ui, |ui| {
            column().width_full().gap(16.).padding_right(24.).show(ui, |ui| {
                column().width_full().radius(12.).clip(true).background(Color::Panel).border(1., Color::Border)
                    .show(ui, |ui| {
                        self.show_filter(ui, l);
                        divider().show(ui);
                        self.show_header(ui, l);
                        let rows = self.visible_localized(l);
                        self.show_rows(ui, l, &rows);
                        divider().show(ui);
                        self.show_selection(ui, l, &rows);
                    });
                text(l.text("table-selection-hint",
                    "Selections stay with each project when you sort, filter or switch pages.")).font_size(14.)
                    .color(Color::Muted).show(ui);
            });
        });
    }

    #[rustfmt::skip]
    fn show_filter(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        row().padding(16.).gap(12.).wrap(true).align(Align::Center).show(ui, |ui| {
            text_input(l.text("table-filter", "Filter projects"), &mut self.query).placeholder(l.text(
                "table-filter-placeholder",
                "Filter by project, owner or status…",
            )).width(320.).max_width(Length::Percent(100.)).show(ui);
            if !self.query.is_empty()
                && button(l.text("table-clear-filter", "Clear filter")).ghost().show(ui).clicked()
            {
                self.query.clear();
                ui.request_rebuild();
            }
            spacer().show(ui);
            text_fmt(format_args!(
                "{} / {}",
                self.visible_localized(l).len(),
                PROJECTS.len()
            )).font_size(14.).color(Color::Muted).show(ui);
        });
    }

    #[rustfmt::skip]
    fn show_header(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer) {
        grid().width_full().grid_columns(COLUMNS).gap(12.).padding_x(16.).padding_y(8.).background(Color::Control)
            .show(ui, |ui| {
                for (sort, id, title) in [
                    (Sort::Project, "table-project", "Project"),
                    (Sort::Owner, "table-owner", "Owner"),
                    (Sort::Status, "table-status", "Status"),
                    (Sort::Score, "table-score", "Score"),
                ] {
                    let active = self.sort == sort;
                    let title = l.text(id, title);
                    if button_base(title.as_ref()).key(id).width_full().min_width(0.).padding_y(4.)
                        .padding_left(if sort == Sort::Project { 32. } else { 0. }).gap(6.).background(Color::Control)
                        .hover_background(Color::ControlHover).radius(6.).show_children(ui, |ui| {
                            text(title.as_ref()).font_size(13.).weight(600)
                                .color(if active { Color::Foreground } else { Color::Muted }).semantic_hidden()
                                .show(ui);
                            if active {
                                let arrow = if self.descending {
                                    &legacy_icons::ARROW_DOWN
                                } else {
                                    &legacy_icons::ARROW_UP
                                };
                                icon(arrow).size(14., 14.).color(Color::Accent).show(ui);
                            }
                        }).clicked()
                    {
                        self.sort_by(sort);
                        ui.request_rebuild();
                    }
                }
            });
    }

    #[rustfmt::skip]
    fn show_rows(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer, rows: &[&Project]) {
        scroll().width_full().height(316.).show(ui, |ui| {
            if rows.is_empty() {
                column().height(316.).align(Align::Center).justify(Justify::Center).gap(12.).show(ui, |ui| {
                    text(l.text("table-empty", "No matching projects")).font_size(17.).weight(600).show(ui);
                    text(l.text("table-empty-hint", "Try a different name, owner or status.")).font_size(14.)
                        .color(Color::Muted).show(ui);
                    if button(l.text("table-show-all", "Show all projects")).ghost().show(ui).clicked() {
                        self.query.clear();
                        ui.request_rebuild();
                    }
                });
            }
            for &project in rows {
                self.show_project(ui, l, project);
            }
        });
    }

    #[rustfmt::skip]
    fn show_project(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer, project: &Project) {
        let mut checked = self.selected.contains(project.id);
        grid().key(project.id).width_full().grid_columns(COLUMNS).height(52.).shrink(0.).padding_x(16.).gap(12.)
            .align(Align::Center).background(if checked { Color::Selection } else { Color::Panel }).show(ui, |ui| {
                column().min_width(0.).show(ui, |ui| {
                    if checkbox(project.name, &mut checked).show(ui).changed() {
                        self.select_rows(&[project], checked);
                        ui.request_rebuild();
                    }
                });
                text(project.owner).font_size(14.).ellipsis(true).show(ui);
                row().min_width(0.).align(Align::Center).show(ui, |ui| {
                    row().gap(6.).padding_x(8.).padding_y(4.).radius(6.).background(Color::Control).align(Align::Center)
                        .show(ui, |ui| {
                            let color = match project.status {
                                Status::Active => 0x16a34a,
                                Status::Review => 0xd97706,
                                Status::Paused => 0x71717a,
                            };
                            box_().size(6., 6.).radius(3.).background(Color::Literal(color)).show(ui);
                            text(project.status.label(l)).font_size(13.).ellipsis(true).show(ui);
                        });
                });
                text_fmt(format_args!("{}", project.score)).font_size(14.).weight(600).show(ui);
            });
    }

    #[rustfmt::skip]
    fn show_selection(&mut self, ui: &mut Ui<'_>, l: &dyn Localizer, rows: &[&Project]) {
        row().padding(16.).gap(12.).wrap(true).align(Align::Center).show(ui, |ui| {
            let mut all = !rows.is_empty() && rows.iter().all(|p| self.selected.contains(p.id));
            if checkbox(l.text("table-select-visible", "Select visible"), &mut all).disabled(rows.is_empty())
                .show(ui).changed()
            {
                self.select_rows(rows, all);
                ui.request_rebuild();
            }
            spacer().show(ui);
            text_fmt(format_args!(
                "{} {}",
                self.selected.len(),
                l.text("table-selected", "selected")
            )).font_size(14.).color(Color::Muted).show(ui);
            if button(l.text("table-clear-selection", "Clear selection")).ghost().disabled(self.selected.is_empty())
                .show(ui).clicked()
            {
                self.selected.clear();
                ui.request_rebuild();
            }
        });
    }
}
