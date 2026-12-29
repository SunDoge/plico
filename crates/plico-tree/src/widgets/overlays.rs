//! Complete selection & overlay control family composed from `plico-tree` owned builders.
//!
//! Covers `toggle_button` and `toast_host`.

use crate::{
    Component,
    style::{Align, Color},
    ui::Ui,
    widgets::{Tone, button, button_base, column, control_row, spacer, text, toast},
};

use plico::widgets::{ToastFrame, ToastHost};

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
    plico::builder_setters! { disabled(disabled: bool); }

    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        let metrics = ui.theme().metrics;
        let standalone_active = *self.active && super::toggle_group::parent_group(ui).is_none();
        let response = button_base(self.label).toggle_state(*self.active).selected(*self.active).disabled(self.disabled)
            .min_height(f32::from(metrics.control_height)).center().padding_x(12.).padding_y(metrics.control_inset(6.))
            .radius(f32::from(metrics.radius)).background(if *self.active { Color::Accent } else { Color::Control })
            .hover_background(if *self.active { Color::AccentHover } else { Color::ControlHover }).border(1.,
                if *self.active { Color::Accent } else { Color::Border }).child(
            text(self.label).font_size(f32::from(metrics.font_size)).weight(500)
                .color(if standalone_active { Color::OnAccent } else { Color::Foreground }).ellipsis(true)
                .semantic_hidden(),
        ).show(ui);
        response.toggle_on_click(ui, self.active);
        response.clicked()
    }
}

leaf_component!(ToggleButton<'_> => bool);

/// Managed stack of dismissible toast notifications.
#[rustfmt::skip]
pub fn toast_host(ui: &mut Ui<'_>, toasts: &mut Vec<(Tone, String)>) {
    ui.scope(|ui| {
        let mut dismiss = None;
        column().gap(8.).show(ui, |ui| {
            for (i, (tone, msg)) in toasts.iter().enumerate() {
                control_row(6.).key(i).show(ui, |ui| {
                    toast(ui, *tone, msg);
                    spacer().show(ui);
                    button("×").aria_label(format!("Dismiss toast {i}")).ghost().square(24.)
                        .on_click(|| dismiss = Some(i)).show(ui);
                });
            }
        });
        if let Some(i) = dismiss {
            toasts.remove(i);
        }
    });
}

/// Show notifications in the bottom-right of the enclosing layout. Mount
/// outside scrolling content for window-wide messages and live announcements.
pub fn toast_viewport(host: &mut ToastHost) -> ToastViewport<'_> {
    ToastViewport {
        host,
        interaction_ms: None,
    }
}

#[must_use = "call .show(ui) to render"]
pub struct ToastViewport<'a> {
    host: &'a mut ToastHost,
    interaction_ms: Option<u16>,
}

leaf_component!(ToastViewport<'_> => bool);

impl ToastViewport<'_> {
    plico::builder_setters! {
        interaction_ms(ms: u16) => interaction_ms = Some(ms);
    }

    pub fn show(self, ui: &mut Ui<'_>) -> bool {
        self.show_with(ui, show_toasts)
    }

    /// Customize the cards and live announcements. Set each card's interaction
    /// flags in the closure. The viewport owns timing, callbacks and scheduling.
    pub fn show_with(
        self,
        ui: &mut Ui<'_>,
        render: impl FnOnce(&mut Ui<'_>, &mut [ToastFrame<'_>], Vec<String>),
    ) -> bool {
        let ms = if ui.reduced_motion() {
            0
        } else {
            self.interaction_ms
                .unwrap_or(ui.theme().metrics.interaction_ms)
        };
        let result = self
            .host
            .with_frame(ui.now(), ms, |cards, log| render(ui, cards, log));
        ui.request_rebuild_if(result.state_changed);
        if result.animating {
            ui.request_animation_frame();
        } else if let Some(deadline) = result.next_expiry {
            ui.request_rebuild_at(deadline);
        }
        result.has_visible
    }
}

#[rustfmt::skip]
fn show_toasts(ui: &mut Ui<'_>, frames: &mut [ToastFrame<'_>], announcements: Vec<String>) {
    let metrics = ui.theme().metrics;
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
        column().absolute_fill().gap(8.).padding(16.).align(Align::End).justify(crate::Justify::End).show(ui, |ui| {
            for frame in frames {
                column().key(frame.key()).track_hover().padding([10., 14.])
                    .radius(f32::from(metrics.panel_radius())).background(Color::Panel).border(1., Color::Border)
                    .width_full().max_width(360.).opacity(frame.value)
                    .translate(0., 16. * (1. - frame.value)).show(ui, |ui| {
                        frame.held = ui.hover_within();
                        control_row(8.).show(ui, |ui| {
                            let height = if frame.description.is_some() { 32. } else { 16. };
                            column().size(3., height).background(frame.accent).show_empty(ui);
                            column().gap(2.).grow(1.).show(ui, |ui| {
                                text(frame.title).font_size(f32::from(metrics.font_size)).weight(600)
                                    .semantic_hidden().show(ui);
                                if let Some(description) = frame.description {
                                    text(description).font_size(f32::from(
                                        metrics.font_size.saturating_sub(1),
                                    )).color(Color::Muted).semantic_hidden().show(ui);
                                }
                            });
                            if let Some(label) = frame.action {
                                let action = button(label).disabled(frame.exiting).show(ui);
                                frame.activated = action.clicked();
                                frame.held |= action.focused();
                            }
                            let close = button_base("Close toast").square(24.).center().disabled(frame.exiting)
                                .radius(f32::from(metrics.radius)).hover_background(Color::Control).child(
                                    text("×").font_size(14.).color(Color::Muted).semantic_hidden()).show(ui);
                            frame.dismissed = close.clicked();
                            frame.held |= close.focused();
                        });
                    });
            }
        });
    }
}
