use plico::prelude::*;

#[component]
pub(super) fn preview(cx: &mut UiContext) {
    column(cx)
        .width_percent(100.)
        .max_width(Length::Px(480.))
        .height(174)
        .clip(true)
        .radius(18.)
        .background(Color::Literal(0x4c5481))
        .align(Align::Center)
        .justify(Justify::Center)
        .children(|cx| {
            column(cx)
                .absolute(-34., -34.)
                .width(220)
                .height(220)
                .radius(110.)
                .background(Color::Literal(0xd58e72))
                .end();
            column(cx)
                .absolute(152., 50.)
                .width(300)
                .height(130)
                .radius(65.)
                .background(Color::Literal(0x6aa6af))
                .end();
            column(cx)
                .padding(22)
                .radius(18.)
                .material(LiquidGlass::regular())
                .children(|cx| {
                    text(cx, "Liquid Glass")
                        .weight(650)
                        .color(Color::Literal(0xffffff));
                });
        });
}
