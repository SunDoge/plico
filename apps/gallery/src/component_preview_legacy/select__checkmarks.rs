//! MyGO gallery's select with a check beside the committed value (2b2ff53d, MIT).
//! @name Checkmarks
use plico::{Style, prelude::*};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let state = cx.state(|| "Apple");
    let popup = cx.state(PopoverState::default);
    let mut fruit = state.get();
    let mut open = popup.get();
    let options =
        ["Apple", "Banana", "Cherry", "Durian"].map(|name| SelectOption::new(name, name, name));
    select_base(cx, &mut open, "Fruit", &mut fruit, &options).anchor_gap(4.).trigger_style(Style {
        gap: 6.,
        padding_x: Some(10.),
        padding_y: Some(6.),
        align: Some(Align::Center),
        radius: 8.,
        border_width: 1.,
        border_color: Color::Border,
        ..Default::default()
    }).panel_style(Style {
        padding: 4.,
        radius: 10.,
        background: Some(Color::Surface),
        border_width: 1.,
        border_color: Color::Border,
        scroll_y: true,
        shadow: Some(plico::BoxShadow {
            offset_x: 0.,
            offset_y: 8.,
            blur: 24.,
            spread: 0.,
            color: Color::Literal(0),
            opacity: 0.15,
        }),
        ..Default::default()
    }).children(
        |cx, name| {
            text(cx, *name);
            icon(cx, &plico::icons::CHEVRON_DOWN).size(16., 16.).color(Color::Muted);
        },
        |item, name, highlighted| {
            let item = item.gap(8.).align(Align::Center).padding_y(6.).padding_x(10.).radius(6.);
            let ink = if highlighted { Color::OnAccent } else { Color::Foreground };
            let item = if highlighted { item.background(Color::Accent) } else { item };
            item.children(|cx| {
                icon(cx, &plico::icons::CHECK).size(16., 16.).color(ink)
                    .opacity(if *name == state.get() { 1. } else { 0. });
                text(cx, *name).color(ink);
            })
        },
    );
    state.set(fruit);
    popup.set(open);
}
