//! Navigate between views and move backward or forward in their history.
//! @family Navigation

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| std::cell::RefCell::new(Router::<Page>::default()));
    let source = state.read();
    let mut router = source.borrow_mut();
    let previous = router.current();
    column(cx).gap(12) + |cx| {
        row(cx).gap(6).wrap(true) + |cx| {
            back_button(cx, &mut router);
            forward_button(cx, &mut router);
        };
        row(cx).gap(8) + |cx| {
            nav_menu(cx, &mut router);
        };
        router.view().show(cx, |cx, page| {
            text(cx, if page == Page::Overview { "Project overview" } else { "Recent activity" });
        });
    };
    if router.current() != previous {
        cx.request_rebuild();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Route)]
enum Page {
    #[default]
    Overview,
    Activity,
}
