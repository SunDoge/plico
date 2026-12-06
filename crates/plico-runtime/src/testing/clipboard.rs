//! Per-window clipboard for deterministic tests. MyGO ui/headless.go (MIT).
use super::*;
use plico_renderer::{
    ClipboardRequest,
    platform::{EffectCompletion, EffectPayload, EffectResult},
    transfer::{FILE_LIST, HTML, PNG, TEXT, URI_LIST},
};

/// Independent in-memory clipboard for a scripted window.
#[derive(Default)]
pub struct TestClipboard {
    content: ClipboardContent,
    owned: bool,
}

impl TestClipboard {
    /// Dispatch one script command with this clipboard available to the input handler.
    pub fn dispatch(
        &mut self,
        source: &mut impl FrameSource,
        text: &mut TextContext,
        command: &Command,
        modifiers: Modifiers,
    ) -> Result<(), Error> {
        dispatch_with_pointer_modifiers(source, text, command, modifiers, &mut Some(self))
    }

    pub fn content(&self) -> &ClipboardContent {
        &self.content
    }

    /// Simulate an external clipboard owner writing data.
    pub fn replace(&mut self, content: ClipboardContent) {
        *self = Self {
            content,
            owned: false,
        };
    }

    /// Complete a clipboard effect without an OS clipboard.
    pub fn complete_effect(
        &mut self,
        request: &mut plico_renderer::EffectRequest,
    ) -> Option<EffectCompletion> {
        let result = execute(self, &mut request.payload)?;
        Some(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result,
        })
    }

    fn write(&mut self, content: ClipboardContent) {
        if content.is_empty() {
            self.clear_if_owned();
        } else {
            self.content = content;
            self.owned = true;
        }
    }
    fn clear_if_owned(&mut self) {
        if self.owned {
            *self = Self::default();
        }
    }
}

fn plain(text: String) -> ClipboardContent {
    ClipboardContent {
        text: Some(text),
        ..Default::default()
    }
}

pub(super) fn route_event(
    source: &mut impl FrameSource,
    clipboard: &mut Option<&mut TestClipboard>,
    event: UiEvent,
) -> EventResponse {
    let mut response = source.handle_event(event);
    let Some(clipboard) = clipboard else {
        return response;
    };
    match response.clipboard.take() {
        Some(ClipboardRequest::Write(text)) => clipboard.write(plain(text)),
        Some(ClipboardRequest::WriteContent(data)) => clipboard.write(*data),
        Some(request @ (ClipboardRequest::Read | ClipboardRequest::ReadIncludingEmpty)) => {
            let text = clipboard.content.text.as_deref().unwrap_or_default();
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

fn execute(clipboard: &mut TestClipboard, payload: &mut EffectPayload) -> Option<EffectResult> {
    let content = &clipboard.content;
    let result = match payload {
        EffectPayload::ClipboardClearIfOwned => {
            clipboard.clear_if_owned();
            EffectResult::Unit
        }
        EffectPayload::ClipboardListFormats => EffectResult::ClipboardFormats(formats(content)),
        EffectPayload::ClipboardRead => EffectResult::ClipboardText(content.text.clone()),
        EffectPayload::ClipboardWrite { text } => {
            clipboard.write(plain(std::mem::take(text)));
            EffectResult::Unit
        }
        EffectPayload::ClipboardWriteContent(data) => {
            clipboard.write(std::mem::take(data));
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
        self.clipboard.as_ref().map(|c| &c.content)
    }

    /// Simulate another client replacing the clipboard, enabling it for a manually driven tester.
    pub fn set_clipboard(&mut self, data: ClipboardContent) {
        self.clipboard
            .get_or_insert_with(Default::default)
            .replace(data);
    }

    pub(super) fn dispatch_clipboard_effects(&mut self) -> bool {
        let Some(content) = self.clipboard.as_mut() else {
            return false;
        };
        self.effects
            .extend(std::iter::from_fn(|| self.source.take_effect()));
        let mut handled = false;
        self.effects.retain_mut(|request| {
            if let Some(completion) = content.complete_effect(request) {
                self.source.complete_effect(completion);
                handled = true;
                false
            } else {
                true
            }
        });
        handled
    }
}
