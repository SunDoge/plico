//! Plico modal dialogs for Wayland sessions without a usable GTK.
mod files;

use super::Desktop;
use crate::system::wayland_dialog::FileDialog;
use crate::{
    EffectErrorCode, EffectResult, MessageDialogButtons as Buttons, MessageDialogLevel,
    MessageDialogRequest,
};
use plico_renderer::{
    FrameSource, KeyEvent, KeyPhase, PointerPhase, UiEvent, WindowMetrics, WindowOptions,
    platform::WindowResourceKey as Key,
};
use plico_tree::prelude::*;
use std::{cell::RefCell, collections::VecDeque, rc::Rc, time::Duration};
use tokio::sync::oneshot;

struct Request {
    content: Content,
    reply: oneshot::Sender<EffectResult>,
}

enum Content {
    Message(MessageDialogRequest),
    Files(FileDialog),
}

type Answer = Rc<RefCell<Option<EffectResult>>>;

#[derive(Clone, Default)]
pub(in crate::app) struct Queue(Rc<RefCell<VecDeque<Request>>>);

impl Queue {
    pub(in crate::app) fn show(
        &self,
        message: MessageDialogRequest,
    ) -> oneshot::Receiver<EffectResult> {
        self.enqueue(Content::Message(message))
    }

    pub(in crate::app) fn show_file(&self, request: FileDialog) -> oneshot::Receiver<EffectResult> {
        self.enqueue(Content::Files(request))
    }

    fn enqueue(&self, content: Content) -> oneshot::Receiver<EffectResult> {
        let (reply, receive) = oneshot::channel();
        self.0.borrow_mut().push_back(Request { content, reply });
        receive
    }

    fn next(&self) -> Option<Request> {
        let mut requests = self.0.borrow_mut();
        requests.retain(|request| !request.reply.is_closed());
        requests.pop_front()
    }
}

pub(super) struct Active {
    key: Key,
    answer: Answer,
    reply: oneshot::Sender<EffectResult>,
    dismiss_message: Option<&'static str>,
}

pub(super) fn filter_parent_event(event: UiEvent) -> Option<UiEvent> {
    match event {
        UiEvent::AppLifecycle(_)
        | UiEvent::WindowMetrics(_)
        | UiEvent::Focus(_)
        | UiEvent::ModifiersChanged(_) => Some(event),
        UiEvent::Key(ref key) if key.synthetic && key.phase == KeyPhase::Up => Some(event),
        UiEvent::Pointer(pointer)
            if matches!(pointer.phase, PointerPhase::Leave | PointerPhase::Cancel) =>
        {
            Some(event)
        }
        UiEvent::TabletPad(event) => event.through_modal().map(UiEvent::TabletPad),
        _ => None,
    }
}

#[test]
fn modal_parent_receives_tablet_pad_cancellation() {
    use plico_renderer::{TabletPadControl::*, TabletPadEvent};
    let event = |control| UiEvent::TabletPad(TabletPadEvent { device: 0, control });
    assert_eq!(
        filter_parent_event(event(Button {
            index: 0,
            pressed: true
        })),
        None
    );
    assert_eq!(
        filter_parent_event(event(Button {
            index: 0,
            pressed: false
        })),
        Some(event(ButtonCancelled { index: 0 })),
    );
    assert_eq!(
        filter_parent_event(event(Focus(false))),
        Some(event(Focus(false)))
    );
}

impl Desktop {
    pub(super) fn poll_dialogs(&mut self) {
        let finished = self
            .dialogs
            .iter()
            .filter_map(|(&owner, running)| {
                let answer = running.answer.borrow_mut().take();
                (answer.is_some() || running.reply.is_closed()).then_some((owner, answer))
            })
            .collect::<Vec<_>>();
        for (owner, answer) in finished {
            self.finish_dialog(owner, answer);
        }
        let ready = self
            .apps
            .iter()
            .filter_map(|(&owner, app)| {
                let services = app.native_linux.as_ref()?;
                if services.modal_child {
                    return None;
                }
                services
                    .dialogs
                    .next()
                    .map(|request| (owner, request, app.window_metrics))
            })
            .collect::<Vec<_>>();
        for (owner, request, metrics) in ready {
            self.open_dialog(owner, request, metrics);
        }
    }

    fn open_dialog(&mut self, owner: Key, request: Request, metrics: WindowMetrics) {
        let Request { content, reply } = request;
        let key = self.reserve();
        let answer = Answer::default();
        let dark = metrics.color_scheme == Some(plico_renderer::ColorScheme::Dark);
        let (mut options, source, dismiss_message): (_, Box<dyn FrameSource>, _) = match content {
            Content::Message(message) => {
                let dismiss = if message.buttons == Buttons::YesNo {
                    "no"
                } else {
                    "cancel"
                };
                let severity = match message.level {
                    MessageDialogLevel::Info => "Information",
                    MessageDialogLevel::Warning => "Warning",
                    MessageDialogLevel::Error => "Error",
                };
                let title = message
                    .title
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| severity.into());
                let options = WindowOptions::new()
                    .title(title.clone())
                    .initial_inner_size(440, 240)
                    .resizable(false);
                let source = TreeSource::new(Message {
                    title,
                    body: message.message,
                    buttons: message.buttons,
                    answer: answer.clone(),
                    dismiss,
                    dark,
                });
                (options, Box::new(source), Some(dismiss))
            }
            Content::Files(request) => {
                let (options, view) = files::Picker::new(request, answer.clone(), dark);
                (options, Box::new(TreeSource::new(view)), None)
            }
        };
        options.app_id = self
            .apps
            .get(&owner)
            .and_then(|app| app.window_options.app_id.clone());
        if let Err(error) = self.driver.open_modal(key, owner, options.clone()) {
            self.release(key);
            let _ = reply.send(EffectResult::Error {
                code: EffectErrorCode::PlatformFailure,
                message: format!("Could not open Wayland dialog: {error}"),
            });
            return;
        }
        self.dismiss_related(owner);
        let owner_services = self
            .apps
            .get_mut(&owner)
            .and_then(|app| app.native_linux.as_mut());
        if let Some(services) = owner_services {
            services.modal_child = true;
        }
        self.attach(key, source, options);
        self.dialogs.insert(
            owner,
            Active {
                key,
                answer,
                reply,
                dismiss_message,
            },
        );
    }

    pub(super) fn close_dialog_window(&mut self, key: Key) -> bool {
        if let Some((owner, dismiss)) = self.dialogs.iter().find_map(|(&owner, active)| {
            (active.key == key).then_some((owner, active.dismiss_message))
        }) {
            self.finish_dialog(
                owner,
                dismiss.map(|value| EffectResult::DialogMessage(value.into())),
            );
            true
        } else {
            false
        }
    }

    pub(super) fn finish_dialog(&mut self, owner: Key, answer: Option<EffectResult>) {
        let Some(active) = self.dialogs.remove(&owner) else {
            return;
        };
        if let Some(mut app) = self.apps.remove(&active.key) {
            app.source.set_gpu_context(None);
        }
        self.driver.remove(active.key);
        self.release(active.key);
        if let Some(services) = self
            .apps
            .get_mut(&owner)
            .and_then(|app| app.native_linux.as_mut())
        {
            services.modal_child = false;
        }
        let _ = active.reply.send(answer.unwrap_or_else(|| {
            if active.dismiss_message.is_some() {
                EffectResult::DialogMessage("cancel".into())
            } else {
                EffectResult::DialogPaths(None)
            }
        }));
        self.driver.request_redraw(owner);
    }
}

struct Message {
    title: String,
    body: String,
    buttons: Buttons,
    answer: Answer,
    dismiss: &'static str,
    dark: bool,
}

impl Message {
    fn choices(&self) -> &'static [(&'static str, &'static str)] {
        match self.buttons {
            Buttons::Ok => &[("OK", "ok")],
            Buttons::OkCancel => &[("Cancel", "cancel"), ("OK", "ok")],
            Buttons::YesNo => &[("No", "no"), ("Yes", "yes")],
            Buttons::YesNoCancel => &[("Cancel", "cancel"), ("No", "no"), ("Yes", "yes")],
        }
    }
}

impl TreeView for Message {
    fn theme(&self) -> Theme {
        if self.dark {
            Theme::dark()
        } else {
            Theme::light()
        }
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        let choices = self.choices();
        column().size_full().padding(20.).gap(14.).show(ui, |ui| {
            text(&self.title)
                .font_size(18.)
                .weight(600)
                .aria_heading(1)
                .show(ui);
            scroll().width_full().grow(1.).show(ui, |ui| {
                text(&self.body)
                    .wrap(true)
                    .break_all(true)
                    .selectable(true)
                    .show(ui);
            });
            row()
                .width_full()
                .justify(Justify::End)
                .gap(8.)
                .show(ui, |ui| {
                    for (index, &(label, answer)) in choices.iter().enumerate() {
                        let primary = index + 1 == choices.len();
                        let button = button(label).key(answer);
                        let button = if primary { button.primary() } else { button };
                        if button.show(ui).clicked() {
                            *self.answer.borrow_mut() =
                                Some(EffectResult::DialogMessage(answer.into()));
                        }
                    }
                });
        });
    }

    fn on_unhandled_key(&mut self, key: &KeyEvent, _: Duration) -> bool {
        if key.phase != KeyPhase::Down || key.repeat {
            return false;
        }
        let answer = match key.key.as_str() {
            "Enter" => self.choices().last().unwrap().1,
            "Escape" => self.dismiss,
            _ => return false,
        };
        *self.answer.borrow_mut() = Some(EffectResult::DialogMessage(answer.into()));
        true
    }
}
