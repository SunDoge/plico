//! Drag a cloth surface to deform its content.
//! @family Materials

use plico::prelude::*;

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    const STAGE: [f32; 2] = [230., 180.];
    const CARD: [f32; 2] = [160., 130.];
    let state = cx.state(ClothMotion::default);
    let mut motion = state.get();
    button_base(cx, "Drag cloth").width(STAGE[0]).height(STAGE[1]).position(Position::Relative) + |cx| {
        let pointer = cx.pointer_fraction().filter(|_| cx.pressed())
            .map(|uv| std::array::from_fn(|axis| (uv[axis] - 0.5) * STAGE[axis]));
        motion.update(cx, pointer, CARD);
        let surface = ClothSurface::new(STAGE, CARD, Color::Surface).radius(14.);
        cloth_surface(cx, surface, &motion, |cx| {
            column(cx).width(CARD[0]).height(CARD[1]).background(Color::Accent).align(Align::Center)
                .justify(Justify::Center) + |cx|
            {
                text(cx, "Drag the cloth").color(Color::OnAccent);
            };
        });
    };
    state.set(motion);
}
