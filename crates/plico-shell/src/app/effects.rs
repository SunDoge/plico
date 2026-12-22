use super::*;
#[cfg(feature = "dialogs")]
use crate::system::{Dialog, FileDialog};
use crate::{EffectErrorCode, EffectPayload, EffectResult};

impl App {
    /// Run a modal effect (dialog) future to completion on the event loop.
    #[cfg(feature = "dialogs")]
    pub(super) fn push_modal_effect<F, T>(
        &mut self,
        id: crate::EffectId,
        op: crate::EffectOp,
        run: F,
    ) where
        F: FnOnce(Option<&dyn crate::system::Window>) -> T,
        T: Future<Output = crate::EffectResult> + 'static,
    {
        #[cfg(any(
            target_os = "linux",
            all(any(target_os = "windows", target_os = "macos"), not(feature = "wgpu"))
        ))]
        let parent = None;
        #[cfg(all(any(target_os = "windows", target_os = "macos"), feature = "wgpu"))]
        let parent = self
            .native_host
            .as_ref()
            .and_then(|services| services.dialog_parent.as_ref())
            .map(|p| p as &dyn crate::system::Window);
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        let parent = self.state.as_ref().map(|shell| &**shell.window());
        let future = run(parent);
        self.pending_modal_effects.push(Box::pin(async move {
            crate::EffectCompletion {
                id,
                op,
                result: future.await,
            }
        }));
        if let Some(wake) = &self.wake_callback {
            wake();
        }
    }

    #[cfg(feature = "dialogs")]
    fn push_dialog(&mut self, id: crate::EffectId, op: crate::EffectOp, dialog: Dialog) {
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        if let Some(host) = &self.native_host
            && let Some(parent) = host.dialog_parent.clone()
        {
            let queue = host.dialogs.clone();
            return self.push_modal_effect(id, op, move |_| {
                super::wayland_message::show(parent, dialog, queue)
            });
        }
        match dialog {
            Dialog::Files(request) => self.push_modal_effect(id, op, move |parent| {
                let future = request.show(parent);
                async move { EffectResult::DialogPaths(future.await) }
            }),
            Dialog::Message(request) => self.push_modal_effect(id, op, move |parent| {
                let future = crate::system::message_dialog(parent, request);
                async move { EffectResult::DialogMessage(future.await) }
            }),
        }
    }

    fn submit_service(
        &mut self,
        handler: Option<services::Submit>,
        request: crate::EffectRequest,
    ) -> Option<EffectResult> {
        match handler {
            Some(submit) => submit(self, request),
            None => Some(EffectResult::Error {
                code: EffectErrorCode::Unsupported,
                message: format!(
                    "No desktop service registered for {:?}",
                    request.payload.op()
                ),
            }),
        }
    }

    #[cfg(any(feature = "clipboard", all(target_os = "linux", feature = "wayland")))]
    pub(super) fn clipboard_effect(
        &mut self,
        request: crate::EffectRequest,
    ) -> Option<EffectResult> {
        #[cfg(all(target_os = "linux", feature = "wgpu"))]
        if self.defer_clipboard_read(&request) {
            return None;
        }

        Some(match request.payload {
            #[cfg(all(target_os = "linux", not(feature = "clipboard")))]
            EffectPayload::ClipboardRead
            | EffectPayload::ClipboardReadContent
            | EffectPayload::ClipboardReadFormats { .. } => Self::clipboard_unavailable(),
            EffectPayload::ClipboardClearIfOwned => self.clear_owned_clipboard(),
            EffectPayload::ClipboardListFormats => match self.available_clipboard_formats() {
                Ok(formats) => EffectResult::ClipboardFormats(formats),
                Err(message) => EffectResult::Error {
                    code: EffectErrorCode::PlatformFailure,
                    message,
                },
            },
            #[cfg(feature = "clipboard")]
            EffectPayload::ClipboardRead => EffectResult::ClipboardText(self.read_clipboard_text()),
            EffectPayload::ClipboardWrite { text } => {
                self.write_clipboard_content(crate::ClipboardContent {
                    text: Some(text),
                    ..Default::default()
                })
            }
            #[cfg(feature = "clipboard")]
            EffectPayload::ClipboardReadContent => {
                EffectResult::ClipboardContent(self.read_clipboard_content(&[]))
            }
            #[cfg(feature = "clipboard")]
            EffectPayload::ClipboardReadFormats { formats } => {
                EffectResult::ClipboardContent(self.read_clipboard_content(&formats))
            }
            EffectPayload::ClipboardWriteContent(content) => self.write_clipboard_content(content),
            _ => unreachable!("mismatched clipboard effect"),
        })
    }

    #[cfg(feature = "open-url")]
    pub(super) fn url_effect(&mut self, request: crate::EffectRequest) -> Option<EffectResult> {
        Some(match request.payload {
            EffectPayload::OpenUrl { url } => match allowed_external_url(&url) {
                Some(url) => match open::that_detached(url.as_str()) {
                    Ok(()) => EffectResult::Unit,
                    Err(error) => EffectResult::Error {
                        code: EffectErrorCode::PlatformFailure,
                        message: error.to_string(),
                    },
                },
                None => EffectResult::Error {
                    code: EffectErrorCode::InvalidRequest,
                    message: "refused unsafe external URL".into(),
                },
            },
            _ => unreachable!("mismatched url effect"),
        })
    }

    #[cfg(feature = "dialogs")]
    pub(super) fn dialog_effect(&mut self, request: crate::EffectRequest) -> Option<EffectResult> {
        let id = request.id;
        let op = request.payload.op();

        let dialog = match request.payload {
            EffectPayload::DialogOpen(r) => Dialog::Files(FileDialog::open(r)),
            EffectPayload::DialogSave(r) => Dialog::Files(FileDialog::save(r)),
            EffectPayload::DialogPickDirectory(r) => Dialog::Files(FileDialog::directory(r)),
            EffectPayload::DialogMessage(r) => Dialog::Message(r),
            _ => unreachable!("mismatched dialog effect"),
        };
        self.push_dialog(id, op, dialog);
        None
    }

    #[cfg(feature = "notifications")]
    pub(super) fn notification_effect(
        &mut self,
        request: crate::EffectRequest,
    ) -> Option<EffectResult> {
        let id = request.id;
        let op = request.payload.op();

        Some(match request.payload {
            EffectPayload::NotificationShow(request) if request.title.trim().is_empty() => {
                EffectResult::Error {
                    code: EffectErrorCode::InvalidRequest,
                    message: "notification title must not be empty".into(),
                }
            }
            EffectPayload::NotificationShow(request) => {
                let app_name = self.window_options.title.clone();
                let completion_tx = self.effect_sender();
                let wake = self.wake_callback.clone();
                std::thread::spawn(move || {
                    let result = match crate::system::show_notification(&app_name, request) {
                        Ok(()) => EffectResult::Unit,
                        Err(message) => EffectResult::Error {
                            code: EffectErrorCode::PlatformFailure,
                            message,
                        },
                    };
                    if completion_tx
                        .send(crate::EffectCompletion { id, op, result })
                        .is_ok()
                        && let Some(wake) = wake
                    {
                        wake();
                    }
                });
                return None;
            }
            _ => unreachable!("mismatched notification effect"),
        })
    }

    pub(super) fn drain_effects(&mut self) -> bool {
        let mut handled = false;
        while let Some(request) = self.source.take_effect() {
            handled = true;
            let id = request.id;
            let op = request.payload.op();
            if let Some(result) = self.dispatch_effect(request) {
                self.source
                    .complete_effect(crate::EffectCompletion { id, op, result });
            }
        }
        handled
    }

    fn dispatch_effect(&mut self, request: crate::EffectRequest) -> Option<EffectResult> {
        let id = request.id;
        let op = request.payload.op();
        Some(match request.payload {
            EffectPayload::Haptic { .. } => EffectResult::Unit,
            EffectPayload::ClipboardClearIfOwned
            | EffectPayload::ClipboardListFormats
            | EffectPayload::ClipboardRead
            | EffectPayload::ClipboardWrite { .. }
            | EffectPayload::ClipboardReadContent
            | EffectPayload::ClipboardReadFormats { .. }
            | EffectPayload::ClipboardWriteContent(_) => {
                return self.submit_service(self.services.clipboard.map(|c| c.submit), request);
            }
            EffectPayload::WindowCreate(request) => {
                self.pending_windows.push(PendingWindowEffect {
                    id,
                    op,
                    options: request.options,
                });
                return None;
            }
            EffectPayload::WindowControl { window_id, command } => {
                match window_id {
                    #[cfg(all(
                        any(target_os = "linux", target_os = "windows", target_os = "macos"),
                        feature = "wgpu"
                    ))]
                    id if self.native_host.is_some()
                        && id.unwrap_or(self.window_key) == self.window_key
                        && command == WindowCommand::StartDragging =>
                    {
                        self.arm_window_drag();
                    }
                    Some(window_id) => self.pending_window_commands.push((window_id, command)),
                    #[cfg(all(
                        any(target_os = "linux", target_os = "windows", target_os = "macos"),
                        feature = "wgpu"
                    ))]
                    None if self.native_host.is_some()
                        || self.lifecycle.presence() == WindowPresence::SurfaceReleased =>
                    {
                        self.pending_window_commands
                            .push((self.window_key, command))
                    }
                    None if command == WindowCommand::Show => {
                        self.pending_window_commands
                            .push((self.window_key, command));
                    }
                    None => apply_window_command(self, command),
                }
                EffectResult::Unit
            }
            EffectPayload::OpenUrl { .. } => {
                return self.submit_service(self.services.open_url, request);
            }
            EffectPayload::AppDirsResolve(directories) => EffectResult::AppDirectories(directories),
            EffectPayload::DialogOpen(_)
            | EffectPayload::DialogSave(_)
            | EffectPayload::DialogPickDirectory(_)
            | EffectPayload::DialogMessage(_) => {
                return self.submit_service(self.services.dialogs, request);
            }
            EffectPayload::NotificationShow(_) => {
                return self.submit_service(self.services.notifications, request);
            }
            EffectPayload::ApplicationExit => {
                self.application_exit_requested = true;
                EffectResult::Unit
            }
            EffectPayload::ApplicationRelaunch => {
                self.application_relaunch_requested = true;
                EffectResult::Unit
            }
            payload @ (EffectPayload::ContextMenuShow(_) | EffectPayload::Extension { .. }) => {
                self.pending_extension_effects.push(crate::EffectRequest {
                    id,
                    scope: request.scope,
                    payload,
                });
                return None;
            }
            EffectPayload::Invalid { message, .. } => EffectResult::Error {
                code: EffectErrorCode::InvalidRequest,
                message,
            },
        })
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub(super) fn complete_menu(&mut self, id: crate::EffectId, result: EffectResult) {
        self.source.complete_effect(crate::EffectCompletion {
            id,
            op: crate::effect::builtin::CONTEXT_MENU_SHOW,
            result,
        });
    }

    pub(super) fn poll_modal_effects(&mut self) -> bool {
        let Some(wake) = self.wake_callback.clone() else {
            return false;
        };
        let waker = Waker::from(Arc::new(CallbackWaker(wake)));
        let mut context = Context::from_waker(&waker);
        let mut changed = false;
        while let Poll::Ready(Some(completion)) =
            Pin::new(&mut self.pending_modal_effects).poll_next(&mut context)
        {
            changed = true;
            self.source.complete_effect(completion);
        }
        changed
    }

    #[cfg(any(
        test,
        feature = "notifications",
        all(
            target_os = "linux",
            feature = "wgpu",
            any(feature = "clipboard", feature = "wayland")
        )
    ))]
    pub(super) fn effect_sender(&self) -> Sender<crate::EffectCompletion> {
        self.effect_completions
            .get_or_init(std::sync::mpsc::channel)
            .0
            .clone()
    }

    pub(super) fn poll_effect_completions(&mut self) -> bool {
        let mut changed = false;
        let Some((_, receiver)) = self.effect_completions.get() else {
            return false;
        };
        while let Ok(completion) = receiver.try_recv() {
            changed = true;
            self.source.complete_effect(completion);
        }
        changed
    }
}
