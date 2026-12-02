//! Throw a card between two resting positions with a selectable spring.
//! @family Motion
//! MyGO examples/gallery/main.go, “Flings that land” (MIT, 2b2ff53d).
use plico::{Animation, DragBounds, DragMotion, SplitAxis, nearest_snap, prelude::*};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let preset = cx.state(|| 0);
    let target = cx.state(|| 0_f32);
    let motion = cx.state(DragMotion::default);
    let mut selected = preset.get();
    segmented_control(cx, &mut selected, &["Smooth", "Snappy", "Bouncy"]).label("Spring").changed();
    preset.set(selected);
    column(cx).width_percent(100.).max_width(322.).height(110.).radius(10.).border(1., Color::Border).clip(true)
    + |cx|
    {
        let width = cx.layout_size().map_or(322., |size| size[0]);
        let travel = (width - 122.).clamp(0., 200.);
        let mut driver = motion.get();
        let mut destination = target.get().clamp(0_f32, travel);
        let shown = driver.shown();
        let cursor = if driver.dragging() { CursorStyle::Grabbing } else { CursorStyle::Grab };
        let lift = cx.animate_to("lift", if driver.dragging() { 1.06 } else { 1. }, Animation::SNAPPY);
        column(cx).absolute(16., 24.).width(90.).height(60.).translate(shown, 0.).scale(lift, lift)
            .pointer_drag_axis(SplitAxis::Horizontal).aria_label("Fling card").cursor(cursor).radius(10.)
            .background(Color::Accent).align(Align::Center).justify(Justify::Center) + |cx|
        {
            driver.set_animation([Animation::SMOOTH, Animation::SNAPPY, Animation::BOUNCY][selected]);
            driver.update(cx, SplitAxis::Horizontal, &mut destination, [0., travel],
                DragBounds::Elastic(width), nearest_snap(&[0., travel]));
            text(cx, "Throw me").font_size(12).weight(700).color(Color::OnAccent);
        };
        target.set(destination);
        motion.set(driver);
    };
}
