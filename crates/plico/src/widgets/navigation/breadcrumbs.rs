//! Breadcrumbs follow MyGO ui/feedback.go at
//! 74c3f26d8725e839a611e7ce0ef38388a906db20 (third_party/mygo-LICENSE).
use super::{draw_chevron, link_base};
use crate::{WidgetRole, prelude::*};

/// A path of items separated by chevrons (MyGO `Breadcrumbs`): every item
/// but the last is a link, and a click sets `chosen` to its index. The last
/// item is where the user is, so it is plain text rather than a link.
/// Returns true on each parent activation. Rebuilding or shortening the path preserves the last choice.
///
/// The trail is a navigation landmark and the last item is announced as the
/// current page. Long labels shorten to fit the available width.
///
/// ```text
/// let path = ["Macintosh HD", "Users", "ada", "Documents"];
/// if breadcrumbs(cx, &path, &mut chosen) {
///     open(&path[..=chosen]);
/// }
/// ```
pub fn breadcrumbs(cx: &mut UiContext, items: &[&str], chosen: &mut usize) -> bool {
    let label = cx.tr("breadcrumbs", "Breadcrumbs");
    breadcrumbs_named(cx, label.as_ref(), items, chosen)
}

/// A breadcrumb trail with a caller-provided accessible landmark name.
pub fn breadcrumbs_named(
    cx: &mut UiContext,
    label: &str,
    items: &[&str],
    chosen: &mut usize,
) -> bool {
    let m = cx.theme().metrics;
    let half_space = f32::from(m.spacing) * 0.5;
    let direction = cx.inherited.layout.direction;
    let mut activated = false;
    row(cx)
        .gap(half_space)
        .min_width(0.)
        .align(Align::Center)
        .direction(direction)
        .semantic_role(WidgetRole::Navigation)
        .aria_label(label)
        .children(|cx| {
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    row(cx)
                        .key(index * 2 - 1)
                        .width(m.space(3))
                        .height(m.space(3))
                        .shrink(0.)
                        .semantic_hidden(true)
                        .children(|cx| {
                            let size = f32::from(m.space(3));
                            let mid = f64::from(size) * 0.5;
                            let dy = f64::from(size) / 3.;
                            let dx = if direction == Direction::Rtl { -dy } else { dy } * 0.5;
                            draw_chevron(cx, mid - dx, mid + dx, mid, dy, 1.2, Color::Muted);
                        });
                }
                if index + 1 == items.len() {
                    let _ = text(cx, *item)
                        .key(index * 2)
                        .padding_x(half_space * 3.)
                        .padding_y(half_space)
                        .min_width(m.space(6))
                        .shrink(0.5)
                        .font_size(m.font_size)
                        .weight(500)
                        .color(Color::Foreground)
                        .ellipsis(true)
                        .aria_current_page();
                    continue;
                }
                let response = link_base(cx, item)
                    .key(index * 2)
                    .padding_x(half_space * 3.)
                    .padding_y(half_space)
                    .radius(m.radius as f32)
                    .min_width(m.space(6))
                    .shrink(1.)
                    .hover_background(Color::ControlHover)
                    .children(|cx| {
                        let _ = text(cx, *item)
                            .font_size(m.font_size)
                            .color(Color::Muted)
                            .min_width(0.)
                            .ellipsis(true)
                            .semantic_hidden();
                    })
                    .response;
                if response.clicked() {
                    *chosen = index;
                    activated = true;
                }
            }
        });
    activated
}
