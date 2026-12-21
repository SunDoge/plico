//! Shared Gallery window chrome for retained pages.

use plico::Localizer;
use plico_tree::prelude::*;

use crate::{Page, i18n, retained_sidebar::Navigation};

#[derive(Default)]
pub struct Shell {
    pub navigation: Navigation,
    pub dark: bool,
    pub large: bool,
}

impl Shell {
    pub fn theme(&self) -> Theme {
        let mut theme = if self.navigation.compact {
            plico_ui::compact_theme(self.dark)
        } else {
            plico_ui::desktop_theme(self.dark)
        };
        if self.large {
            theme.metrics.font_size = theme.metrics.font_size.saturating_add(2);
            theme.metrics.label_size = theme.metrics.label_size.saturating_add(2);
            theme.metrics.control_height = theme.metrics.control_large();
        }
        theme
    }

    #[rustfmt::skip]
    #[component]
    pub fn show(&mut self, ui: &mut Ui<'_>, page: impl FnOnce(&mut Ui<'_>, Page, i18n::Language)) {
        let before = (self.dark, self.large);
        row().size_full().align(Align::Stretch).show(ui, |ui| {
            component_view(|ui| self.navigation.show(ui)).show(ui);
            let catalog = i18n::catalog(self.navigation.language);
            let space = f32::from(ui.theme().metrics.spacing);
            column().width(0.).min_width(0.).grow(1.).padding_left(space * 6.).padding_y(space * 6.)
                .gap(space * 4.).show(ui, |ui| {
                    row().justify(Justify::SpaceBetween).wrap(true).gap(8.).padding_right(space * 6.).show(ui, |ui| {
                        crate::page::caption(
                            catalog.text("workspace-gallery", "Workspace / Gallery").as_ref(),
                        ).grow(1.).show(ui);
                        switch(catalog.text("dark-theme", "Dark theme"), &mut self.dark).show(ui);
                        checkbox(catalog.text("large-text", "Large text"), &mut self.large).show(ui);
                    });
                    let current = self.navigation.page();
                    column().key(current as usize).width_full().height(0.).min_height(0.).grow(1.)
                        .show(ui, |ui| page(ui, current, self.navigation.language));
                });
        });
        if (self.dark, self.large) != before {
            ui.request_rebuild();
        }
    }
}
