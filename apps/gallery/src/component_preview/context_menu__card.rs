//! MyGO Gallery card commands, shared by the context target and More button.
//! @name Card actions

use plico::Shortcut;
use plico_tree::prelude::*;

struct Card {
    pinned: bool,
    zoom: &'static str,
    label: &'static str,
}

#[derive(Clone, Copy, Hash)]
enum Action {
    Duplicate,
    Pin,
    ZoomMenu,
    Zoom(&'static str),
    Delete,
}

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(
        || {
            (
                false,
                Card {
                    pinned: false,
                    zoom: "Medium",
                    label: "Right-click me",
                },
            )
        },
        |(open, card), ui| {
            let zoom = ["Small", "Medium", "Large"]
                .map(|size| MenuItem::new(Action::Zoom(size), size).radio(card.zoom == size));
            let items = [
                MenuItem::new(Action::Duplicate, "Duplicate").shortcut(Shortcut::primary("d")),
                MenuItem::new(Action::Pin, "Pinned").checked(card.pinned),
                MenuItem::submenu(Action::ZoomMenu, "Zoom", &zoom),
                MenuItem::separator(),
                MenuItem::new(Action::Delete, "Delete").disabled(card.pinned),
            ];
            let radius = f32::from(ui.theme().metrics.radius);
            let target = row().group("Card").gap(4.).align(Align::Center).padding(2.).padding_left(12.).radius(radius)
                .border(1., Color::Border);
            column().align(Align::Start).show(ui, |ui| {
                let (button, context) =
                    context_menu("Card actions").show(ui, target, &items, |ui| {
                        text(card.label).show(ui);
                        menu("More", open).icon_trigger(&crate::icons::ELLIPSIS).show(ui, &items)
                    });
                if let Some(action) = context.or(button) {
                    match action {
                        Action::Duplicate => card.label = "Duplicated",
                        Action::Pin => card.pinned = !card.pinned,
                        Action::Zoom(size) => card.zoom = size,
                        Action::Delete => card.label = "Deleted",
                        Action::ZoomMenu => {}
                    }
                    ui.request_rebuild();
                }
            });
        },
    );
}
