//! Per-window clipboard for deterministic tests. MyGO ui/headless.go (MIT).
use super::*;
use plico_renderer::{
    ClipboardRequest,
    platform::{EffectCompletion, EffectPayload, EffectResult},
    transfer::{FILE_LIST, HTML, PNG, TEXT, URI_LIST},
};

fn plain(text: String) -> ClipboardContent {
    ClipboardContent {
        text: Some(text),
        ..Default::default()
    }
}

pub(super) fn route_event<V: HostView>(
    source: &mut Source<V>,
    clipboard: &mut Option<ClipboardContent>,
    event: UiEvent,
) -> EventResponse {
    let mut response = source.handle_event(event);
    let Some(content) = clipboard else {
        return response;
    };
    match response.clipboard.take() {
        Some(ClipboardRequest::Write(text)) => *content = plain(text),
        Some(ClipboardRequest::WriteContent(data)) => *content = *data,
        Some(request @ (ClipboardRequest::Read | ClipboardRequest::ReadIncludingEmpty)) => {
            let text = content.text.as_deref().unwrap_or_default();
            if !text.is_empty() || request == ClipboardRequest::ReadIncludingEmpty {
                let pasted = source.handle_event(UiEvent::Paste(text.to_owned()));
                response.handled |= pasted.handled;
                response.request_redraw |= pasted.request_redraw;
                response.consume_key_text |= pasted.consume_key_text;
            }
        }
        None => {}
    }
    response
}

fn formats(data: &ClipboardContent) -> Vec<String> {
    let mut names = Vec::new();
    for (mime, present) in [
        (TEXT, data.text.is_some()),
        (HTML, data.html.is_some()),
        (PNG, data.image.is_some()),
        (FILE_LIST, !data.files.is_empty()),
        (URI_LIST, !data.files.is_empty()),
    ] {
        if present {
            names.push(mime.to_owned());
        }
    }
    for mime in data.formats.keys() {
        if !names.contains(mime) {
            names.push(mime.clone());
        }
    }
    names
}

fn execute(content: &mut ClipboardContent, payload: &mut EffectPayload) -> Option<EffectResult> {
    let result = match payload {
        EffectPayload::ClipboardListFormats => EffectResult::ClipboardFormats(formats(content)),
        EffectPayload::ClipboardRead => EffectResult::ClipboardText(content.text.clone()),
        EffectPayload::ClipboardWrite { text } => {
            *content = plain(std::mem::take(text));
            EffectResult::Unit
        }
        EffectPayload::ClipboardWriteContent(data) => {
            *content = std::mem::take(data);
            EffectResult::Unit
        }
        EffectPayload::ClipboardReadContent | EffectPayload::ClipboardReadFormats { .. } => {
            let requested = match payload {
                EffectPayload::ClipboardReadFormats { formats } => formats.as_slice(),
                _ => &[],
            };
            let data = ClipboardContent {
                text: content.text.clone(),
                html: content.html.clone(),
                files: content.files.clone(),
                image: content.image.clone(),
                formats: requested
                    .iter()
                    .filter_map(|mime| Some((mime.clone(), content.formats.get(mime)?.clone())))
                    .collect(),
            };
            EffectResult::ClipboardContent(data)
        }
        _ => return None,
    };
    Some(result)
}

impl<V: HostView> Tester<V> {
    /// Contents of this window's simulated clipboard, if enabled.
    pub fn clipboard(&self) -> Option<&ClipboardContent> {
        self.clipboard.as_ref()
    }

    /// Replace the simulated clipboard, enabling it for a manually driven tester.
    pub fn set_clipboard(&mut self, data: ClipboardContent) {
        self.clipboard = Some(data);
    }

    pub(super) fn dispatch_clipboard_effects(&mut self) -> bool {
        let Some(content) = self.clipboard.as_mut() else {
            return false;
        };
        self.effects
            .extend(std::iter::from_fn(|| self.source.take_effect()));
        let mut handled = false;
        self.effects.retain_mut(|request| {
            if let Some(result) = execute(content, &mut request.payload) {
                self.source.complete_effect(EffectCompletion {
                    id: request.id,
                    op: request.payload.op(),
                    result,
                });
                handled = true;
                false
            } else {
                true
            }
        });
        handled
    }
}
