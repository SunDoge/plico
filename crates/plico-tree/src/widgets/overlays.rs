//! Complete selection & overlay control family composed from `plico-tree` owned builders.
//!
//! Covers `toggle_button` and `toast_host`.

use crate::{
    Component, component_view,
    style::{Align, Color},
    ui::Ui,
    widgets::{Tone, button, button_base, column, row, spacer, text, toast},
};

/// Controlled toggle button with a pressed accessibility state.
#[must_use = "call .show(ui) to render"]
pub struct ToggleButton<'a> {
    label: &'a str,
    active: &'a mut bool,
    disabled: bool,
}

pub fn toggle_button<'a>(label: &'a str, active: &'a mut bool) -> ToggleButton<'a> {
    ToggleButton {
        label,
        active,
        disabled: false,
    }
}

impl ToggleButton<'_> {
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let metrics = ui.theme().metrics;
        let standalone_active = *self.active && super::toggle_group::parent_group(ui).is_none();
        let response = button_base(self.label).toggle_state(*self.active).selected(*self.active).disabled(self.disabled)
            .min_height(f32::from(metrics.control_height)).center().padding_x(12.).padding_y(metrics.control_inset(6.))
            .radius(f32::from(metrics.radius)).background(if *self.active { Color::Accent } else { Color::Control })
            .hover_background(if *self.active { Color::AccentHover } else { Color::ControlHover }).border(1.,
                if *self.active { Color::Accent } else { Color::Border }).show_children(ui, |ui| {
                    text(self.label).font_size(f32::from(metrics.font_size)).weight(500)
                        .color(if standalone_active { Color::OnAccent } else { Color::Foreground }).ellipsis(true)
                        .semantic_hidden().show(ui);
                });
        if response.clicked() {
            *self.active = !*self.active;
            ui.request_rebuild();
        }
        response.clicked()
    }
}

/// Managed stack of dismissible toast notifications.
#[rustfmt::skip]
pub fn toast_host(ui: &mut Ui<'_>, toasts: &mut Vec<(Tone, String)>) {
    ui.scope(|ui| {
        let mut dismiss = None;
        column().gap(8.).show(ui, |ui| {
            for (i, (tone, msg)) in toasts.iter().enumerate() {
                row().key(i).gap(6.).align(Align::Center).show(ui, |ui| {
                    toast(ui, *tone, msg);
                    spacer().show(ui);
                    if button("×").aria_label(format!("Dismiss toast {i}")).ghost().width(24.).height(24.).show(ui)
                        .clicked()
                    {
                        dismiss = Some(i);
                    }
                });
            }
        });
        if let Some(i) = dismiss {
            toasts.remove(i);
        }
    });
}

/// Show `host`'s toasts near the bottom-right of the window, expiring timed
/// entries and exposing polite live-region announcements via `Status`.
pub fn toast_viewport(
    host: &mut plico::widgets::ToastHost,
) -> impl Component<Response = bool> + '_ {
    component_view(|ui| show_toast_viewport(ui, host))
}

#[rustfmt::skip]
fn show_toast_viewport(ui: &mut Ui<'_>, host: &mut plico::widgets::ToastHost) -> bool {
    let now = ui.now();
    let metrics = ui.theme().metrics;
    let (frames, announcements) = host.step_frame(now, metrics.interaction_ms);
    let mut close_ids = Vec::new();
    let mut action_ids = Vec::new();
    let mut held_now = false;
    ui.local(
        || (0u64, Vec::<(u64, String)>::new()),
        |(seq, log), ui| {
            for message in announcements {
                let id = *seq;
                *seq = seq.wrapping_add(1);
                log.push((id, message));
            }
            if log.len() > 32 {
                let drain = log.len() - 32;
                log.drain(..drain);
            }
            column().position(crate::Position::Absolute).aria_log("Toasts").show(ui, |ui| {
                for (id, message) in log.iter() {
                    text(message.as_str()).key(*id).opacity(0.).show(ui);
                }
            });
        },
    );
    if !frames.is_empty() {
        column().position(crate::Position::Absolute).gap(8.).padding(16.).align(Align::End)
            .justify(crate::Justify::End).show(ui, |ui| {
                for frame in &frames {
                    let card_resp = column().key(frame.key).gap(4.).padding_y(10.).padding_x(14.)
                        .radius(f32::from(metrics.panel_radius())).background(Color::Panel).border(1., Color::Border)
                        .width_full().max_width(360.).opacity(frame.value).show(ui, |ui| {
                            row().gap(8.).align(Align::Center).show(ui, |ui| {
                                column().width(3.).height(if frame.description.is_some() { 32. } else { 16. })
                                    .background(frame.accent).show(ui, |_| {});
                                column().gap(2.).grow(1.).show(ui, |ui| {
                                    text(frame.title.as_str()).font_size(f32::from(metrics.font_size)).weight(600)
                                        .semantic_hidden().show(ui);
                                    if let Some(description) = &frame.description {
                                        text(description.as_str()).font_size(f32::from(
                                            metrics.font_size.saturating_sub(1),
                                        )).color(Color::Muted).semantic_hidden().show(ui);
                                    }
                                });
                                if let Some(label) = &frame.action
                                    && button(label.as_str()).show(ui).clicked()
                                {
                                    action_ids.push(frame.id.clone());
                                }
                                if button_base("Close toast").size(24., 24.).center().radius(f32::from(metrics.radius))
                                    .hover_background(Color::Control).show_children(ui, |ui| {
                                        text("×").font_size(14.).color(Color::Muted).semantic_hidden().show(ui);
                                    }).clicked()
                                {
                                    close_ids.push(frame.id.clone());
                                }
                            });
                        }).response;
                    if !frame.exiting && card_resp.hovered() {
                        held_now = true;
                    }
                }
            });
    }
    let result = host.finish_frame(now, held_now, &action_ids, &close_ids);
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
