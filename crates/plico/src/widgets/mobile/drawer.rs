//! Sliding navigation panel from MyGO ui/mobile/bars.go (MIT, 2b2ff53d).
use super::drag::{DragAxis, DragBounds, DragMotion};
use crate::{BoxShadow, Edges, LayoutStyle, Position, Style, prelude::*};

#[derive(Clone, Copy, Default)]
pub struct DrawerOptions {
    /// Logical pixels. Nonpositive widths use the 300-point platform default.
    pub width: f32,
    pub end: bool,
    pub top_inset: f32,
    pub bottom_inset: f32,
}

/// Declare each frame, including while closed, so the panel can finish sliding out.
#[component]
pub fn drawer(
    cx: &mut UiContext,
    open: &mut bool,
    label: &str,
    options: DrawerOptions,
    content: impl FnOnce(&mut UiContext),
) {
    let width = if options.width > 0. {
        options.width
    } else {
        300.
    };
    let closed = if options.end { width } else { -width };
    let mounted = cx.state(|| false);
    let motion = cx.state(DragMotion::default);
    let offset = cx.state(|| closed);
    let born = !mounted.get();
    if born {
        if !*open {
            return;
        }
        mounted.set(true);
        let mut drag = DragMotion::default();
        drag.reset(closed);
        motion.commit(drag);
        offset.commit(closed);
        cx.request_animation_frame();
    } else if !*open && (offset.get() - closed).abs() <= 0.5 {
        mounted.set(false);
        return;
    }
    let shown = offset.get();
    let zero = px(0.);
    let (left, right) = if options.end {
        (AUTO, zero)
    } else {
        (zero, AUTO)
    };
    let panel = Style {
        width: Some(width),
        height_percent: Some(100.),
        background: Some(Color::Surface),
        tracks_pointer_drag: true,
        pointer_drag_axis: Some(crate::SplitAxis::Horizontal),
        translate: [shown, 0.],
        layout: LayoutStyle {
            position: Position::Absolute,
            inset: Some(Edges::new(zero, right, zero, left)),
            padding: Some(Edges::new(
                px(options.top_inset.max(0.)),
                zero,
                px(options.bottom_inset.max(0.)),
                zero,
            )),
            ..Default::default()
        },
        shadow: Some(BoxShadow {
            offset_x: 0.,
            offset_y: 0.,
            blur: 16.,
            spread: 0.,
            opacity: 0.2,
            color: Color::Literal(0),
        }),
        ..Default::default()
    };
    let mut modal = ModalState::default();
    modal.open();
    let response = dialog_base(cx, &mut modal)
        .title(label)
        .panel_style(panel)
        .backdrop_style(Style {
            background: Some(Color::Literal(0)),
            opacity: 0.4 * (1. - (shown / width).abs()).clamp(0., 1.),
            ..Default::default()
        })
        .children(|cx| {
            let mut drag = motion.get();
            let mut target = if born || !*open { closed } else { 0. };
            let shown = drag.update(
                cx,
                DragAxis::Horizontal,
                &mut target,
                [closed.min(0.), closed.max(0.)],
                DragBounds::Rigid,
                |projected| {
                    if (projected - closed).abs() < projected.abs() {
                        *open = false;
                        closed
                    } else {
                        0.
                    }
                },
            );
            motion.commit(drag);
            offset.set(shown);
            content(cx);
        });
    if response.dismissed() {
        *open = false;
        cx.request_animation_frame();
    }
}
