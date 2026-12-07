//! Search and mount registered previews inside the retained Gallery shell.

use plico_tree::prelude::*;

use crate::{component_preview::ComponentPreview, i18n};

/// The component browser's retained selection.
pub struct ComponentBrowser {
    selected: String,
}

impl Default for ComponentBrowser {
    fn default() -> Self {
        Self {
            selected: "Loading indicators".into(),
        }
    }
}

impl ComponentBrowser {
    /// Show the browser and the selected preview at the available window size.
    pub fn show(&mut self, ui: &mut Ui<'_>, language: i18n::Language) {
        use plico::Localizer;
        let title = i18n::catalog(language).text("component-browser", "Component browser");
        column().size_full().gap(8.).show(ui, |ui| {
            text(title.as_ref()).font_size(22.).weight(650).show(ui);
            combobox(
                title.as_ref(),
                &mut self.selected,
                ComponentPreview::labels(),
            )
            .width(280.)
            .show(ui);
            if let Some(preview) = ComponentPreview::from_label(&self.selected) {
                column()
                    .width_full()
                    .min_height(0.)
                    .grow(1.)
                    .show(ui, |ui| {
                        ui.keyed(preview.slug(), |ui| preview.show_retained(ui));
                    });
            }
        });
    }
}
