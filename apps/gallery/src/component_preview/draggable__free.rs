//! Drag freely or snap to one of three locations in two dimensions.
//! @family Motion
use plico::{DragBounds, DragMotion, nearest_snap_point, prelude::*};

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let motion = cx.state(DragMotion::<2>::default);
    let offset = cx.state(|| [0.; 2]);
    let snapping = cx.state(|| true);
    let mut enabled = snapping.get();
    checkbox(cx, "Snap to points", &mut enabled);
    snapping.set(enabled);
    column(cx).width_percent(100.).max_width(320.).height(180.).radius(10.).border(1., Color::Border).clip(true)
    + |cx|
    {
        let width = cx.layout_size().map_or(320., |size| size[0]);
        let x = (width - 72.).max(0.);
        let y = 108.;
        let points = [[0., 0.], [x, 0.], [x * 0.5, y]];
        if enabled {
            for (index, [px, py]) in points.into_iter().enumerate() {
                column(cx).key(index).absolute(32. + px, 32. + py).width(8.).height(8.).radius(4.)
                    .background(Color::Muted).end();
            }
        }
        let mut driver = motion.get();
        let mut destination = offset.get();
        let [dx, dy] = driver.shown_point();
        column(cx).absolute(12., 12.).translate(dx, dy).width(48.).height(48.).radius(12.).background(Color::Accent)
            .aria_label("Free drag handle").pointer_drag_handle()
            .cursor(if driver.dragging() { CursorStyle::Grabbing } else { CursorStyle::Grab }) + |cx|
        {
            driver.update_point(cx, &mut destination, [[0., x], [0., y]],
                [DragBounds::Elastic(width), DragBounds::Elastic(180.)],
                enabled.then_some(&nearest_snap_point(&points)));
        };
        offset.set(destination);
        motion.set(driver);
    };
}
