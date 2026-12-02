//! Disclosure and accordion controls based on MyGO ui/collapsible.go
//! (MIT, 74c3f26d8725e839a611e7ce0ef38388a906db20).
use crate::{Layout, prelude::*};

/// A bordered box of collapsible sections (MyGO `Accordion`): each item opens
/// and closes on its own. Use [`accordion_item`] for a section heading.
///
/// Headers retain ordinary Tab/Enter/Space behavior. While one is focused,
/// Up/Down/Home/End traverse the accordion's visible headers and clamp at its
/// ends, matching MyGO's group keyboard handling.
///
/// ```text
/// accordion(cx, |cx| {
///     accordion_item(cx, "General", general_open, |cx| general(cx));
///     accordion_item(cx, "Privacy", privacy_open, |cx| privacy(cx));
/// });
/// ```
pub fn accordion(cx: &mut UiContext, content: impl FnOnce(&mut UiContext)) {
    let m = cx.theme().metrics;
    accordion_base(cx)
        .radius(m.radius as f32)
        .clip(true)
        .border(1., Color::Border)
        .children(|cx| content(cx));
}

/// An unstyled stack of disclosure headers with vertical keyboard navigation.
pub fn accordion_base<'u, 'e>(cx: &'u mut UiContext<'e>) -> Layout<'u, 'e> {
    column(cx)
        .width_percent(100.)
        .shrink(0.)
        .focus_group(FocusAxis::Vertical)
        .accordion_items()
}

#[derive(Clone, Copy, Default, PartialEq)]
struct CollapsibleMeasure {
    height: f32,
}

/// Draw MyGO's disclosurePath at the requested angle, retaining its slot while hidden.
pub(super) fn disclosure_chevron(
    cx: &mut UiContext,
    size: f32,
    angle: f32,
    direction: Direction,
    color: Color,
    visible: bool,
) {
    column(cx)
        .width(size)
        .height(size)
        .shrink(0.)
        .semantic_hidden(true)
        .children(|cx| {
            if !visible {
                return;
            }
            let sign = if direction == Direction::Rtl { -1. } else { 1. };
            let (sin, cos) = (sign * f64::from(angle)).sin_cos();
            let mid = f64::from(size) / 2.;
            let d = mid / 4.;
            let point = |x: f64, y: f64| {
                (
                    mid + sign * x * cos - y * sin,
                    mid + sign * x * sin + y * cos,
                )
            };
            let mut path = crate::drawing::BezPath::new();
            path.move_to(point(-d, -2. * d));
            path.line_to(point(d, 0.));
            path.line_to(point(-d, 2. * d));
            let mut drawing = crate::drawing::Drawing::default();
            drawing.stroke(path, color, 1.5);
            cx.draw(drawing);
        });
}

fn disclosure_icon(cx: &mut UiContext, progress: f32, accordion: bool) {
    let degrees = if accordion {
        90. + 180. * progress
    } else {
        90. * progress
    };
    disclosure_chevron(
        cx,
        cx.theme().metrics.space(4).into(),
        degrees.to_radians(),
        cx.inherited.layout.direction,
        Color::Muted,
        true,
    );
}

/// A disclosure with application-owned open state. Like MyGO, the indicator
/// rotates and the clipped panel grows or shrinks over 200ms. Closing keeps
/// the content mounted (but disabled and hidden from semantics) until the exit
/// reaches zero; reduced motion mounts or unmounts it immediately.
#[component]
pub fn collapsible<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> Option<R> {
    collapsible_with_response(cx, label, open, content).inner
}

/// A themed disclosure returning header activation as well as the mounted panel's result.
#[component]
pub fn collapsible_with_response<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> crate::InnerResponse<Option<R>> {
    themed_disclosure(cx, label, open, cx.accordion_items, content)
}

/// A full-width accordion section, also usable as a standalone section.
#[component]
pub fn accordion_item<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> Option<R> {
    accordion_item_with_response(cx, label, open, content).inner
}

/// A themed accordion section reporting user activation, including when closing.
#[component]
pub fn accordion_item_with_response<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> crate::InnerResponse<Option<R>> {
    themed_disclosure(cx, label, open, true, content)
}

#[component]
fn themed_disclosure<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    accordion: bool,
    content: impl FnOnce(&mut UiContext) -> R,
) -> crate::InnerResponse<Option<R>> {
    let m = cx.theme().metrics;
    let grouped = accordion && cx.accordion_items;
    let separated = grouped && cx.accordion_index > 0;
    if grouped {
        cx.accordion_index += 1;
    }
    let rtl = cx.inherited.layout.direction == Direction::Rtl;
    column(cx)
        .shrink(0.)
        .children(|cx| {
            if separated {
                column(cx)
                    .width_percent(100.)
                    .height(1.)
                    .background(Color::Border)
                    .children(|_cx| {});
            }
            let start = m.spacing as f32 * if accordion { 3. } else { 0.5 };
            let end = m.space(if accordion { 3 } else { 2 }) as f32;
            let header = button_base(cx, label)
                .shrink(0.)
                .min_height(0.)
                .gap(m.space(if accordion { 2 } else { 1 }))
                .padding_y(m.spacing as f32 * if accordion { 2.5 } else { 1. })
                .padding_left(if rtl { end } else { start })
                .padding_right(if rtl { start } else { end })
                .align_self(if accordion {
                    Align::Stretch
                } else {
                    Align::Start
                })
                .radius(if accordion { 0. } else { m.radius as f32 })
                .hover_background(Color::ControlHover)
                .pressed_background(Color::ControlPressed)
                .align(Align::Center)
                .motion(Motion::Quick);
            let header = if accordion {
                header
                    .focus_ring_offset(-m.resolved_focus_ring_width() - f32::from(m.spacing) * 0.5)
            } else {
                header
            };
            let header = header.disclosure_children(open, |cx, shown| {
                let progress = disclosure_progress(cx, shown);
                if !accordion {
                    disclosure_icon(cx, progress, false);
                }
                let title = text(cx, label).weight(if accordion { 500 } else { 400 });
                if accordion {
                    title
                        .grow(1.)
                        .text_align(if rtl { Align::End } else { Align::Start });
                    disclosure_icon(cx, progress, true);
                } else {
                    title.no_wrap();
                }
                progress
            });
            let inner = disclosure_panel(
                cx,
                *open,
                header.inner,
                |layout| {
                    let start = m.spacing as f32 * if accordion { 3. } else { 5.5 };
                    let end = if accordion { m.space(3) as f32 } else { 0. };
                    layout
                        .padding_top(if accordion { 0. } else { m.space(1) as f32 })
                        .padding_bottom(m.space(if accordion { 3 } else { 1 }))
                        .padding_left(if rtl { end } else { start })
                        .padding_right(if rtl { start } else { end })
                        .gap(m.space(2))
                },
                content,
            );
            crate::InnerResponse {
                response: header.response,
                inner,
            }
        })
        .inner
}

/// An unstyled disclosure. The trigger receives the shared animation progress,
/// including during exit. The response reports activation, and the inner value
/// is present while the panel is mounted.
#[component]
pub fn collapsible_base<R>(
    cx: &mut UiContext,
    label: &str,
    open: &mut bool,
    trigger: impl FnOnce(crate::ButtonBase<'_, '_, '_>, f32) -> Response,
    content: impl FnOnce(&mut UiContext) -> R,
) -> crate::InnerResponse<Option<R>> {
    if cx.accordion_items {
        cx.accordion_index += 1;
    }
    let progress = disclosure_progress(cx, *open);
    let response = trigger(button_base(cx, label).expanded(*open).shrink(0.), progress);
    if response.clicked() {
        *open = !*open;
        cx.request_rebuild();
    }
    let inner = disclosure_panel(cx, *open, progress, |layout| layout, content);
    crate::InnerResponse { response, inner }
}

fn disclosure_progress(cx: &mut UiContext, open: bool) -> f32 {
    cx.animate(
        "collapsible.open",
        f32::from(open),
        std::time::Duration::from_millis(200),
    )
}

#[component]
fn disclosure_panel<R>(
    cx: &mut UiContext,
    open: bool,
    progress: f32,
    panel_style: impl for<'u, 'e> FnOnce(Layout<'u, 'e>) -> Layout<'u, 'e>,
    content: impl FnOnce(&mut UiContext) -> R,
) -> Option<R> {
    let reduced_motion = cx.display_preferences().reduce_motion;
    let measured = cx.state(CollapsibleMeasure::default);
    if open || (!reduced_motion && progress > 0.) {
        let measured_height = measured.get().height;
        // Plico receives intrinsic geometry after the host layout pass.
        // Mount one transparent, unconstrained measurement declaration
        // before starting from zero; Source settles that feedback before
        // presenting. Later frames can keep the inner column in flow and
        // clip it to the animated outer height.
        let measuring = !reduced_motion && open && measured_height == 0.;
        let panel = column(cx)
            .position(crate::Position::Relative)
            .width_percent(100.)
            .shrink(0.)
            .clip(!reduced_motion && progress < 1.)
            .opacity(if measuring { 0. } else { 1. });
        let panel = if reduced_motion || measuring || progress >= 1. {
            panel
        } else {
            panel.height(measured_height * progress)
        };
        Some(
            panel
                .children(|cx| {
                    panel_style(
                        column(cx)
                            .width_percent(100.)
                            .shrink(0.)
                            .focus_group_boundary()
                            .disabled(!open)
                            .semantic_hidden(!open),
                    )
                    .children(|cx| {
                        if !reduced_motion
                            && let Some([_, height]) = cx.layout_size()
                            && height.is_finite()
                            && height >= 0.
                        {
                            measured.set(CollapsibleMeasure { height });
                        }
                        let enclosing = cx.accordion_items;
                        cx.accordion_items = false;
                        let result = content(cx);
                        cx.accordion_items = enclosing;
                        result
                    })
                    .inner
                })
                .inner,
        )
    } else {
        None
    }
}
