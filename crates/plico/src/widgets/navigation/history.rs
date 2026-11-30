//! History controls from MyGO ui/router.go at 74c3f26d (third_party/mygo-LICENSE).
use crate::{Response, Router, prelude::*};

/// Navigate back, or open a context menu of up to fifteen earlier entries.
pub fn back_button<R: Copy + Eq>(cx: &mut UiContext, router: &mut Router<R>) -> Response {
    history_button(cx, router, false)
}

/// Navigate forward, or open a context menu of up to fifteen later entries.
pub fn forward_button<R: Copy + Eq>(cx: &mut UiContext, router: &mut Router<R>) -> Response {
    history_button(cx, router, true)
}

fn history_button<R: Copy + Eq>(
    cx: &mut UiContext,
    router: &mut Router<R>,
    forward: bool,
) -> Response {
    let metrics = cx.theme().metrics;
    let (label, enabled) = if forward {
        ("Forward", router.can_forward())
    } else {
        ("Back", router.can_back())
    };
    let rtl = cx.inherited.layout.direction == Direction::Rtl;
    let size = metrics.space(4);
    let control = button(cx)
        .aria_label(label)
        .disabled(!enabled)
        .padding_x(metrics.space(2))
        .padding_y(f32::from(metrics.spacing) * 1.5)
        .children(|cx| {
            column(cx)
                .width(size)
                .height(size)
                .shrink(0.)
                .semantic_hidden(true)
                .tooltip(label)
                .children(|cx| {
                    let mid = f64::from(size) * 0.5;
                    let s = f64::from(size) * 0.22;
                    let dx = if forward != rtl { s } else { -s };
                    super::draw_chevron(
                        cx,
                        mid - dx / 2.,
                        mid + dx,
                        mid,
                        s * 1.6,
                        1.6,
                        if enabled {
                            Color::Foreground
                        } else {
                            Color::Muted
                        },
                    );
                });
            cx.context_menu(|| router.history_menu(forward))
        });
    if let Some(id) = control.inner.and_then(|choice| choice.command.parse().ok()) {
        router.visit_history_entry(id);
        cx.request_rebuild();
    } else if control.response.clicked() {
        if forward {
            router.forward();
        } else {
            router.back();
        }
        cx.request_rebuild();
    }
    control.response
}
