//! A destination bar with a count badge and platform-specific selection treatment.
//! @family Navigation

use plico_tree::prelude::*;
use plico_tree::widgets::mobile::{self, BottomBarOptions, Destination, Look};

struct State {
    platform: usize,
    page: usize,
}

impl Default for State {
    fn default() -> Self {
        Self {
            platform: 1,
            page: 0,
        }
    }
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    let items = [
        Destination {
            label: "Folders",
            icon: Some(&crate::icons::FOLDER),
            badge: "",
        },
        Destination {
            label: "Messages",
            icon: Some(&crate::icons::MESSAGE_SQUARE),
            badge: "3",
        },
        Destination {
            label: "Archive",
            icon: Some(&crate::icons::ARCHIVE),
            badge: "",
        },
    ];
    ui.local(State::default, |state, ui| {
        column().width_percent(100.).max_width(px(440.)).gap(16.).show(ui, |ui| {
            segmented(&mut state.platform, &["Cupertino", "Material"]).aria_label("Appearance").show(ui);
            text(items[state.page].label).aria_heading(1).font_size(22.).weight(600).show(ui);
            mobile::bottom_bar(
                ui,
                &mut state.page,
                &items,
                BottomBarOptions {
                    label: Some("Destinations"),
                    look: if state.platform == 0 { Look::Cupertino } else { Look::Material },
                },
            );
        });
    });
}
