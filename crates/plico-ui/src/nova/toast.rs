//! Single-message desktop notification. A new event replaces the previous
//! message and restarts both entry and the accessible live announcement.
use super::TextRole;
use plico::{
    SvgAsset,
    widgets::{Toast, ToastHost},
};
use plico_tree::prelude::*;

/// Mount once per frame above the page. Supply Some only on a new event.
/// Pass a localized close label and an application-provided close glyph.
pub fn toast_region<'a>(
    next: Option<Toast>,
    close_label: &'a str,
    close_icon: &'static SvgAsset,
) -> impl Component<Response = ()> + 'a {
    component_view(move |ui| {
        ui.local(
            || (0_u64, None::<ToastHost>),
            |(generation, slot), ui| {
                if let Some(message) = next {
                    *generation = generation.wrapping_add(1);
                    if let Some(previous) = slot {
                        previous.close("");
                    }
                    slot.insert(ToastHost::default()).add(message);
                }
                if let Some(host) = slot
                    && !render(ui, host, *generation, close_label, close_icon)
                {
                    *slot = None;
                }
            },
        );
    })
}

#[rustfmt::skip]
#[component]
fn render(
    ui: &mut Ui,
    host: &mut ToastHost,
    generation: u64,
    label: &str,
    glyph: &'static SvgAsset,
) -> bool {
    let now = ui.now();
    let ms = if ui.display_preferences().reduce_motion { 0 } else { 200 };
    let (cards, _) = host.step_frame(now, ms);
    let Some(card) = cards.first() else {
        return false;
    };
    let width = (ui.viewport_width() - 2. * super::INSET).clamp(0., 388.);
    let hidden = 1. - card.value;
    let (dx, dy) = if card.exiting { ((width + super::INSET) * hidden, 0.) } else { (0., 112. * hidden) };
    let mut dismiss = false;
    let mut activate = false;
    let mut paused = false;
    super::card().key(generation).absolute_bottom_right(super::INSET - dx, super::INSET - dy).width(width).track_hover()
        .padding_right(40.).gap(4.).aria_log("Toasts").show(ui, |ui| {
            paused = ui.hover_within();
            TextRole::Headline.text(&card.title).color(card.accent).show(ui);
            if let Some(body) = &card.description {
                TextRole::Body.text(body).color(Color::Muted).show(ui);
            }
            if let Some(action) = &card.action {
                let response = super::button(action).show(ui);
                activate = response.clicked();
                paused |= response.focused();
            }
            let close = button_base(label).absolute_right(8., 8.).size(24., 24.).radius(4.).center()
                .hover_background(Color::ControlHover).show_children(ui, |ui| {
                    icon(glyph).size(16., 16.).color(Color::Muted).show(ui);
                });
            dismiss = close.clicked();
            paused |= close.focused();
        });
    let id = std::slice::from_ref(&card.id);
    let result = host.finish_frame(now, paused, if activate { id } else { &[] }, if dismiss { id } else { &[] });
    if result.state_changed {
        ui.request_rebuild();
    }
    if result.animating {
        ui.request_animation_frame();
    } else if let Some(deadline) = result.next_expiry {
        ui.request_rebuild_at(deadline);
    }
    result.has_visible
}
