//! Navigate between views and move backward or forward in their history.
//! @family Navigation

use plico_tree::prelude::*;

#[rustfmt::skip]
pub(super) fn preview(ui: &mut Ui<'_>) {
    ui.local(Router::<Page>::default, |router, ui| {
        let previous = router.current();
        column().gap(12.).show(ui, |ui| {
            row().gap(6.).wrap(true).show(ui, |ui| {
                back_button(ui, router);
                forward_button(ui, router);
            });
            row().gap(8.).show(ui, |ui| {
                nav_menu(ui, router);
            });
            text(if router.current() == Page::Overview { "Project overview" } else { "Recent activity" }).show(ui);
        });
        if router.current() != previous {
            ui.request_rebuild();
        }
    });
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Route)]
enum Page {
    #[default]
    Overview,
    Activity,
}
