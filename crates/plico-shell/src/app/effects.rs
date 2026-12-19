use super::*;
use crate::{EffectErrorCode, EffectPayload, EffectResult};

impl App {
    /// Run a modal effect (dialog) future to completion on the event loop.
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

    pub(super) fn drain_effects(&mut self) -> bool {
        let mut handled = false;
        while let Some(request) = self.source.take_effect() {
            handled = true;
            let id = request.id;
            let op = request.payload.op();
            #[cfg(all(target_os = "linux", feature = "wgpu"))]
            if self.defer_clipboard_read(&request) {
                continue;
            }
            let result = match request.payload {
                EffectPayload::Haptic { .. } => EffectResult::Unit,
                EffectPayload::ClipboardClearIfOwned => self.clear_owned_clipboard(),
                EffectPayload::ClipboardListFormats => match self.available_clipboard_formats() {
                    Ok(formats) => EffectResult::ClipboardFormats(formats),
                    Err(message) => EffectResult::Error {
                        code: EffectErrorCode::PlatformFailure,
                        message,
                    },
                },
                EffectPayload::ClipboardRead => {
                    EffectResult::ClipboardText(self.read_clipboard_text())
                }
                EffectPayload::ClipboardWrite { text } => {
                    self.write_clipboard_content(crate::ClipboardContent {
                        text: Some(text),
                        ..Default::default()
                    })
                }
                EffectPayload::ClipboardReadContent => {
                    EffectResult::ClipboardContent(self.read_clipboard_content(&[]))
                }
                EffectPayload::ClipboardReadFormats { formats } => {
                    EffectResult::ClipboardContent(self.read_clipboard_content(&formats))
                }
                EffectPayload::ClipboardWriteContent(content) => {
                    self.write_clipboard_content(content)
                }
                EffectPayload::WindowCreate(request) => {
                    self.pending_windows.push(PendingWindowEffect {
                        id,
                        op,
                        options: request.options,
                    });
                    continue;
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
                EffectPayload::AppDirsResolve(directories) => {
                    EffectResult::AppDirectories(directories)
                }
                #[cfg(all(target_os = "linux", feature = "wgpu"))]
                payload @ (EffectPayload::DialogOpen(_)
                | EffectPayload::DialogSave(_)
                | EffectPayload::DialogPickDirectory(_))
                    if let Some((parent, dialogs)) = self
                        .native_host
                        .as_ref()
                        .and_then(|s| Some((s.dialog_parent.clone()?, s.dialogs.clone()))) =>
                {
                    use crate::system::wayland_dialog::FileDialog;
                    let dialog = match payload {
                        EffectPayload::DialogOpen(request) => FileDialog::Open(request),
                        EffectPayload::DialogSave(request) => FileDialog::Save(request),
                        EffectPayload::DialogPickDirectory(request) => {
                            FileDialog::Directory(request)
                        }
                        _ => unreachable!(),
                    };
                    self.push_modal_effect(id, op, move |_| {
                        dialog.run(parent, move |request| dialogs.show_file(request))
                    });
                    continue;
                }
                EffectPayload::DialogOpen(request) => {
                    self.push_modal_effect(id, op, move |parent| {
                        let future = crate::system::open_dialog(parent, request);
                        async move { EffectResult::DialogPaths(future.await) }
                    });
                    continue;
                }
                EffectPayload::DialogSave(request) => {
                    self.push_modal_effect(id, op, move |parent| {
                        let future = crate::system::save_dialog(parent, request);
                        async move { EffectResult::DialogPaths(future.await) }
                    });
                    continue;
                }
                EffectPayload::DialogPickDirectory(request) => {
                    self.push_modal_effect(id, op, move |parent| {
                        let future = crate::system::pick_directory(parent, request);
                        async move { EffectResult::DialogPaths(future.await) }
                    });
                    continue;
                }
                #[cfg(all(target_os = "linux", feature = "wgpu"))]
                EffectPayload::DialogMessage(request)
                    if let Some((parent, dialogs)) = self
                        .native_host
                        .as_ref()
                        .and_then(|s| Some((s.dialog_parent.clone()?, s.dialogs.clone()))) =>
                {
                    self.push_modal_effect(id, op, move |_| {
                        super::wayland_message::show(parent, request, dialogs)
                    });
                    continue;
                }
                EffectPayload::DialogMessage(request) => {
                    self.push_modal_effect(id, op, move |parent| {
                        let future = crate::system::message_dialog(parent, request);
                        async move { EffectResult::DialogMessage(future.await) }
                    });
                    continue;
                }
                EffectPayload::NotificationShow(request) if request.title.trim().is_empty() => {
                    EffectResult::Error {
                        code: EffectErrorCode::InvalidRequest,
                        message: "notification title must not be empty".into(),
                    }
                }
                EffectPayload::NotificationShow(request) => {
                    let app_name = self.window_options.title.clone();
                    let completion_tx = self.effect_completion_tx.clone();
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
                    continue;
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
                    continue;
                }
                EffectPayload::Invalid { message, .. } => EffectResult::Error {
                    code: EffectErrorCode::InvalidRequest,
                    message,
                },
            };
            self.source
                .complete_effect(crate::EffectCompletion { id, op, result });
        }
        handled
    }

    #[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
    pub(super) fn complete_menu(&mut self, id: crate::EffectId, result: EffectResult) {
        self.source.complete_effect(crate::EffectCompletion {
            id,
            op: crate::effect::builtin::CONTEXT_MENU_SHOW,
            result,
        });
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        if let Some(shell) = &self.state {
            shell.window().request_redraw();
        }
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

    pub(super) fn poll_effect_completions(&mut self) -> bool {
        let mut changed = false;
        while let Ok(completion) = self.effect_completion_rx.try_recv() {
            changed = true;
            self.source.complete_effect(completion);
        }
        changed
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
    pub(super) fn fail_initial_frame(&mut self, error: crate::Error) {
        *self
            .startup_error
            .lock()
            .expect("startup error mutex poisoned") = Some(error);
        self.application_exit_requested = true;
    }
}
