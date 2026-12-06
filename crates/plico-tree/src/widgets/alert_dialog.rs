//! Alert layout and action behavior follow MyGO ui/feedback.go at
//! e577a4d76f94326295a74b8d543c10faebe784f0 (third_party/mygo-LICENSE).

use super::overlay::ModalWidget;
use crate::{
    Color, Elevation, Justify, Length, Ui,
    widgets::{button, modal, row, scroll, text},
};

const ALERT_ELEVATION: Elevation = Elevation {
    ambient: None,
    contact: Some(plico::BoxShadow {
        offset_x: 0.,
        offset_y: 10.,
        blur: 30.,
        spread: 0.,
        color: Color::Literal(0),
        opacity: 0.3,
    }),
};

#[derive(Clone, Copy)]
pub struct AlertButton<'a> {
    label: &'a str,
    destructive: bool,
}

impl<'a> AlertButton<'a> {
    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            destructive: false,
        }
    }

    /// Use the danger color and exclude this action from initial focus.
    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertChoice {
    Action(usize),
    Dismissed,
}

/// Show a modal alert. Escape dismisses it. The last non-destructive action
/// receives initial focus. An outside click leaves it open.
#[track_caller]
#[rustfmt::skip]
pub fn alert_dialog(
    ui: &mut Ui<'_>,
    open: &mut bool,
    title: &str,
    message: &str,
    actions: &[AlertButton<'_>],
) -> Option<AlertChoice> {
    let metrics = ui.theme().metrics;
    let inset = f32::from(metrics.space(5));
    let gap = f32::from(metrics.space(2));
    let default = actions.iter().rposition(|button| !button.destructive);
    ui.scope(|ui| {
        let response = modal(title, *open).alert().padding(inset).gap(f32::from(metrics.space(3)))
            .radius(f32::from(metrics.spacing) * 2.5).background(Color::Surface).elevation(ALERT_ELEVATION)
            .show(ui, |ui| {
                let description = scroll().fit_content().gap(f32::from(metrics.space(3))).show(ui, |ui| {
                    text(title).font_size(f32::from(metrics.font_size) + 1.).weight(700).show(ui);
                    (!message.is_empty()).then(|| text(message).color(Color::Muted).show_id(ui))
                }).inner;
                let (choice, focus) = row().padding_top(gap).gap(gap).justify(Justify::End).wrap(true).show(ui, |ui| {
                    let mut choice = None;
                    let mut focus = None;
                    for (index, action) in actions.iter().enumerate() {
                        let mut button = button(action.label).key(index).max_width(Length::Percent(100.));
                        if Some(index) == default {
                            button = button.primary();
                        } else if action.destructive {
                            button = button.text_color(Color::Danger);
                        }
                        let (id, response) = button.show_id(ui);
                        if Some(index) == default {
                            focus = Some(id);
                        }
                        if response.clicked() {
                            choice = Some(AlertChoice::Action(index));
                        }
                    }
                    (choice, focus)
                }).inner;
                (choice, focus, description)
            });
        let (id, opened) = response.mounted?;
        let (choice, focus, description) = response.inner?;
        ModalWidget::describe(ui, id, description);
        if opened {
            ui.set_focus(focus.unwrap_or(id));
        }
        let choice = choice.or_else(|| response.dismissed().then_some(AlertChoice::Dismissed));
        if choice.is_some() {
            *open = false;
            ui.request_rebuild();
        }
        choice
    })
}
