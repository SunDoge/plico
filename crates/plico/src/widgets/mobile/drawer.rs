//! Sliding navigation panel from MyGO ui/mobile/bars.go (MIT, 2b2ff53d).
use crate::{BoxShadow, Edges, LayoutStyle, Position, Style, prelude::*};

#[derive(Clone, Copy, Default)]
pub struct DrawerOptions {
    /// Logical pixels. Nonpositive widths use the 300-point platform default.
    pub width: f32,
    pub end: bool,
    pub top_inset: f32,
    pub bottom_inset: f32,
}

#[derive(Clone, Copy, PartialEq)]
struct Drag {
    x: f32,
    shown: f32,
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
    let direction = if options.end { 1. } else { -1. };
    let mounted = cx.state(|| false);
    let drag = cx.state(|| None::<Drag>);
    if !*open && !mounted.get() {
        return;
    }
    let pointer = drag
        .get()
        .and_then(|_| cx.pointer_position())
        .map(|(x, _)| x as f32);
    let shown = if !mounted.get() {
        mounted.set(true);
        cx.request_animation_frame();
        cx.jump("drawer", 0.)
    } else if *open && let (Some(start), Some(x)) = (drag.get(), pointer) {
        cx.jump(
            "drawer",
            (start.shown - direction * (x - start.x) / width).clamp(0., 1.),
        )
    } else {
        cx.spring("drawer", f32::from(*open), Default::default())
            .clamp(0., 1.)
    };
    if !*open && shown * width <= 0.5 {
        mounted.set(false);
        drag.commit(None);
        return;
    }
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
        translate: [direction * (1. - shown) * width, 0.],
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
            opacity: 0.4 * shown,
            ..Default::default()
        })
        .children(|cx| {
            if *open && cx.pressed() {
                if drag.get().is_none()
                    && let Some((x, _)) = cx.pointer_position()
                {
                    drag.set(Some(Drag { x: x as f32, shown }));
                }
            } else if drag.get().is_some() {
                if shown < 0.5 {
                    *open = false;
                }
                drag.set(None);
                cx.request_animation_frame();
            }
            content(cx);
        });
    if response.dismissed() {
        *open = false;
        cx.request_animation_frame();
    }
}
