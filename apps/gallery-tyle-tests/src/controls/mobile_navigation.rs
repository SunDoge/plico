use plico_tree::{
    Size, Ui,
    widgets::mobile::{BottomBarOptions, Destination, bottom_bar},
};

use super::{Fixture, mount};

#[derive(Debug, Default)]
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

#[tyle::export]
pub fn mount_mobile_navigation() {
    let view = Fixture::MobileNavigation(Navigation::default());
    mount(view, Size::new(390., 640.))
}
