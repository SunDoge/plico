//! MyGO gallery's pill tabs built on TabsBase (2b2ff53d, MIT).
//! @name Period
use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| 0);
    let mut selected = state.get();
    tabs_base(cx, &mut selected, 3).list(|list| {
        list.aria_label("Period").padding(3.).radius(999.).background(Color::Panel)
    }).children(|cx, tabs| {
        for (i, name) in ["Day", "Week", "Month"].into_iter().enumerate() {
            let active = i == tabs.selected();
            tabs.tab(cx, i, name).style(|tab| {
                let tab = tab.padding_y(5.).padding_x(14.).radius(999.);
                if active {
                    tab.background(Color::Surface).shadow(plico::BoxShadow {
                        offset_x: 0.,
                        offset_y: 1.,
                        blur: 2.,
                        spread: 0.,
                        color: Color::Literal(0),
                        opacity: 0.15,
                    })
                } else {
                    tab
                }
            }).children(|cx| {
                text(cx, name);
            });
        }
    });
    state.set(selected);
}
