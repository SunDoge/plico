use super::*;

impl App {
    pub(super) fn route_event(&mut self, event: UiEvent) -> EventResponse {
        // Renderer backends no longer intercept events; the source owns routing.
        self.source.handle_event(event)
    }
    pub(super) fn dispatch_event(&mut self, event: UiEvent) -> EventResponse {
        #[cfg(all(
            target_os = "linux",
            feature = "wgpu",
            any(feature = "clipboard", feature = "wayland")
        ))]
        if let Some(c) = &mut self.selection
            && (matches!(&event, UiEvent::Focus(false))
                || matches!(&event,UiEvent::Pointer(p) if p.phase==PointerPhase::Down))
        {
            c.cancel_paste();
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        self.observe_ime_event(&event);
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        if let Some(shell) = self.state.as_mut()
            && let Err(source) = self.source.prepare_for_input(&mut shell.tcx, &event)
        {
            crate::telemetry::report_error(
                "event preparation rejected",
                &crate::Error::Frame { source },
            );
            return EventResponse::default();
        }
        let mut response = self.route_event(event);
        #[cfg(all(
            target_os = "linux",
            feature = "wgpu",
            any(feature = "clipboard", feature = "wayland")
        ))]
        if let Some(selection) = &mut self.selection {
            selection.retain_pastes_for(|| self.source.ime_state().map(|state| state.client_id));
        }
        if let Some(request) = response.clipboard.take()
            && let Some(service) = self.services.clipboard
        {
            (service.input)(self, request, &mut response);
        }
        let effect =
            self.drain_effects() | self.poll_modal_effects() | self.poll_effect_completions();
        response.handled |= effect;
        response.request_redraw |= effect;
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        if let Some(allowed) = response.text_input {
            self.ime_requested = allowed;
            if allowed {
                self.enable_ime_if_ready();
            } else if self.ime_enabled
                && let Some(shell) = self.state.as_ref()
                && shell
                    .window()
                    .request_ime_update(ImeRequest::Disable)
                    .is_ok()
            {
                self.ime_enabled = false;
            }
        }
        if let Some(focus) = response.embedded_view_focus.take()
            && let Some(views) = &mut self.embedded_views
        {
            views.enter_view(focus);
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
        if response.request_redraw
            && let Some(shell) = self.state.as_ref()
        {
            shell.window().request_redraw();
        }
        response
    }
    #[cfg(any(feature = "clipboard", all(target_os = "linux", feature = "wayland")))]
    pub(super) fn clipboard_input(
        &mut self,
        request: ClipboardRequest,
        response: &mut EventResponse,
    ) {
        #[cfg(all(target_os = "linux", not(feature = "clipboard")))]
        let _ = response;
        match request {
            ClipboardRequest::Write(text) => {
                self.write_clipboard_content(crate::ClipboardContent {
                    text: Some(text),
                    ..Default::default()
                });
            }
            ClipboardRequest::WriteContent(content) => {
                if let crate::EffectResult::Error { message: error, .. } =
                    self.write_clipboard_content(*content)
                {
                    tracing::warn!(%error, "cannot write selection to clipboard");
                }
            }
            #[cfg(all(target_os = "linux", feature = "wgpu"))]
            ClipboardRequest::Read | ClipboardRequest::ReadIncludingEmpty
                if self.selection.is_some() =>
            {
                let client = self.source.ime_state().map(|s| s.client_id);
                #[cfg(any(feature = "clipboard", all(target_os = "linux", feature = "wayland")))]
                if let Some(c) = &mut self.selection {
                    c.paste(client, request == ClipboardRequest::ReadIncludingEmpty);
                }
            }
            #[cfg(all(target_os = "linux", not(feature = "clipboard")))]
            ClipboardRequest::Read | ClipboardRequest::ReadIncludingEmpty => {}
            #[cfg(feature = "clipboard")]
            ClipboardRequest::Read | ClipboardRequest::ReadIncludingEmpty => {
                let text = self.read_clipboard_text().unwrap_or_default();
                if !text.is_empty() || request == ClipboardRequest::ReadIncludingEmpty {
                    let pasted = self.route_event(UiEvent::Paste(text));
                    response.handled |= pasted.handled;
                    response.request_redraw |= pasted.request_redraw;
                    response.consume_key_text |= pasted.consume_key_text;
                }
            }
        }
    }
}
