//! MyGO ui/mobile/sheet.go (MIT, 2b2ff53d). Heights are fractions of the viewport.
mod actions;
use super::{
    Look,
    drag::{DragAxis, DragBounds, DragMotion},
};
use crate::{BoxShadow, Edges, LayoutStyle, Position, Style, prelude::*};
pub use actions::{ActionSheetOptions, SheetAction, action_sheet};

#[derive(Clone, Copy, Default)]
pub struct SheetOptions<'a> {
    pub look: Look,
    /// Opens at the first detent. An empty list uses half the window height.
    pub detents: &'a [f32],
    pub no_grabber: bool,
    pub no_dismiss: bool,
    pub background: Option<Color>,
}

/// Bottom-aligned modal. Declare it even while closed so its exit animation can finish.
#[component]
pub fn sheet(
    cx: &mut UiContext,
    open: &mut bool,
    label: &str,
    options: SheetOptions<'_>,
    content: impl FnOnce(&mut UiContext),
) {
    let detents = if options.detents.is_empty() {
        &[0.5][..]
    } else {
        options.detents
    };
    let tallest = detents.iter().copied().fold(0., f32::max);
    let win_h = cx.viewport_size()[1].max(1.);
    let height = tallest * win_h;
    let mounted = cx.state(|| false);
    let detent = cx.state(|| Some(0usize));
    let motion = cx.state(DragMotion::default);
    let offset = cx.state(|| height);
    if !*open && !mounted.get() {
        return;
    }
    let rest = |index: usize| height - win_h * detents[index.min(detents.len() - 1)];
    let born = !mounted.get();
    if born {
        mounted.set(true);
        detent.commit(Some(0));
        offset.commit(height);
        let mut drag = DragMotion::default();
        drag.reset(height);
        motion.commit(drag);
        cx.request_animation_frame();
    } else if !*open && height - offset.get() <= 0.5 {
        mounted.set(false);
        return;
    }
    if !*open {
        detent.commit(None);
    } else if detent.get().is_none() {
        detent.commit(Some(0));
    }
    let bottom_inset = cx.safe_area().bottom;
    let shown = offset.get();
    let z = px(0.);
    let radius = if options.look.resolve(cx) == Look::Cupertino {
        14.
    } else {
        28.
    };
    let background = options.background.unwrap_or(Color::Surface);
    let panel = Style {
        width_percent: Some(100.),
        height: Some(height),
        background: Some(background),
        radius,
        tracks_pointer_drag: true,
        pointer_drag_axis: Some(crate::SplitAxis::Vertical),
        translate: [0., shown],
        layout: LayoutStyle {
            position: Position::Absolute,
            inset: Some(Edges::new(AUTO, z, z, z)),
            ..Default::default()
        },
        shadow: Some(BoxShadow {
            offset_x: 0.,
            offset_y: -2.,
            blur: 16.,
            spread: 0.,
            opacity: 0.18,
            color: Color::Literal(0),
        }),
        ..Default::default()
    };
    let mut modal = ModalState::default();
    modal.open();
    let response = dialog_base(cx, &mut modal)
        .title(label)
        .dismiss_on_backdrop(!options.no_dismiss)
        .dismiss_on_escape(!options.no_dismiss)
        .panel_style(panel)
        .backdrop_style(Style {
            background: Some(Color::Literal(0)),
            opacity: 0.4 * (1. - shown / height.max(1.)).clamp(0., 1.),
            ..Default::default()
        })
        .children(|cx| {
            let mut drag = motion.get();
            let mut target = if born {
                height
            } else {
                detent.get().map_or(height, rest)
            };
            let sample = drag.update(
                cx,
                DragAxis::Vertical,
                &mut target,
                [0., height],
                DragBounds::Elastic(win_h),
                |point| {
                    let nearest = (0..detents.len())
                        .min_by(|a, b| {
                            (rest(*a) - point)
                                .abs()
                                .total_cmp(&(rest(*b) - point).abs())
                        })
                        .unwrap();
                    if !options.no_dismiss && (height - point).abs() < (rest(nearest) - point).abs()
                    {
                        *open = false;
                        detent.commit(None);
                        height
                    } else {
                        detent.commit(Some(nearest));
                        rest(nearest)
                    }
                },
            );
            motion.commit(drag);
            offset.set(sample);
            // Extend the fill down through the two bottom corners at the viewport edge.
            column(cx)
                .position(Position::Absolute)
                .inset_bottom(0.)
                .inset_left(0.)
                .inset_right(0.)
                .height(radius.min(height))
                .background(background)
                .children(|_| {});
            if !options.no_grabber {
                column(cx)
                    .width(36.)
                    .height(5.)
                    .shrink(0.)
                    .radius(2.5)
                    .align_self(Align::Center)
                    .margin_top(8)
                    .margin_bottom(4)
                    .background(Color::Muted)
                    .background_alpha(0.35)
                    .children(|_| {});
            }
            column(cx)
                .grow(1.)
                .flex_basis(0.)
                .padding_bottom(bottom_inset)
                .children(content);
        });
    if response.dismissed() {
        *open = false;
        cx.request_animation_frame();
    }
}
