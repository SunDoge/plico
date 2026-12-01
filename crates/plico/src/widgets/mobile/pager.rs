//! MyGO ui/mobile/pager.go (MIT, 2b2ff53d).
use super::drag::{DragAxis, DragBounds, DragMotion};
use crate::prelude::*;

/// Only the visible page and its two neighbours declare their contents.
/// The bound index commits after a swipe settles and can also be set by the app.
#[component]
pub fn page_view(
    cx: &mut UiContext,
    label: &str,
    page: &mut usize,
    count: usize,
    mut render: impl FnMut(&mut UiContext, usize),
) {
    column(cx)
        .width_percent(100.)
        .height_percent(100.)
        .clip(true)
        .pointer_drag_axis(crate::SplitAxis::Horizontal)
        .semantic_role(crate::WidgetRole::Group)
        .semantic_label(label)
        .children(|cx| {
            let motion = cx.state(DragMotion::default);
            let last = cx.state(|| None::<(usize, f32, usize)>);
            let offset = cx.state(|| 0.);
            let width = cx.layout_size().unwrap_or_default()[0];
            if count == 0 || width <= 0. {
                last.commit(None);
                return;
            }
            *page = (*page).min(count - 1);
            let mut drag = motion.get();
            let mut target = offset.get();
            let geometry_changed = last.get().is_none_or(|(_, w, n)| w != width || n != count);
            if geometry_changed || last.get().is_some_and(|(p, _, _)| p != *page) {
                target = -(*page as f32) * width;
                if geometry_changed {
                    drag.reset(target);
                }
            }
            let index = |x: f32| ((-x / width).round() as usize).min(count - 1);
            let shown = drag.update(
                cx,
                DragAxis::Horizontal,
                &mut target,
                [-((count - 1) as f32) * width, 0.],
                DragBounds::Elastic(width),
                |x| {
                    let to = index(x).clamp(
                        page.saturating_sub(1),
                        page.saturating_add(1).min(count - 1),
                    );
                    -(to as f32) * width
                },
            );
            if drag.at_rest() {
                *page = index(target);
            }
            motion.commit(drag);
            offset.commit(target);
            last.commit(Some((*page, width, count)));
            let current = index(shown);
            for i in current.saturating_sub(1)..=current.saturating_add(1).min(count - 1) {
                column(cx)
                    .key(i)
                    .absolute(0., 0.)
                    .width(width)
                    .height_percent(100.)
                    .translate(shown + i as f32 * width, 0.)
                    .children(|cx| render(cx, i));
            }
        });
}

/// Noninteractive page count and selection indicator.
#[component]
pub fn page_dots(cx: &mut UiContext, page: usize, count: usize) {
    row(cx)
        .gap(8)
        .justify(Justify::Center)
        .align(Align::Center)
        .padding(8)
        .children(|cx| {
            for i in 0..count {
                let dot = column(cx).key(i).width(7.).height(7.).radius(3.5);
                if i == page {
                    dot.background(Color::Foreground)
                } else {
                    dot.background(Color::Muted).background_alpha(0.35)
                }
                .children(|_| {});
            }
        });
}
