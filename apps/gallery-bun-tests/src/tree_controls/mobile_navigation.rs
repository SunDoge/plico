use napi_derive::napi;
use plico_tree::{
    Size, TreeTester, Ui,
    widgets::mobile::{BottomBarOptions, Destination, bottom_bar},
};

use super::{Controls, TreeSession};

#[derive(Default)]
pub(super) struct Navigation {
    selected: usize,
}

impl Navigation {
    pub(super) fn show(&mut self, ui: &mut Ui<'_>) {
        let destinations = ["Files", "Settings"].map(|label| Destination {
            label,
            icon: None,
            badge: "",
        });
        bottom_bar(
            ui,
            &mut self.selected,
            &destinations,
            BottomBarOptions {
                label: Some("Destinations"),
                ..Default::default()
            },
        );
    }
}

#[napi]
pub fn mount_mobile_navigation() -> TreeSession {
    let view = Controls::MobileNavigation(Navigation::default());
    TreeSession::mount(TreeTester::with_viewport(view, Size::new(390., 640.)))
}
