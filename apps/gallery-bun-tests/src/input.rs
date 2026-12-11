use napi_derive::napi;
use plico::Modifiers;

#[napi(string_enum = "lowercase")]
pub enum KeyModifier {
    Primary,
    Shift,
    Control,
    Alt,
    Meta,
}

impl From<KeyModifier> for Modifiers {
    fn from(modifier: KeyModifier) -> Self {
        match modifier {
            KeyModifier::Primary if cfg!(target_os = "macos") => Modifiers::META,
            KeyModifier::Primary | KeyModifier::Control => Modifiers::CONTROL,
            KeyModifier::Shift => Modifiers::SHIFT,
            KeyModifier::Alt => Modifiers::ALT,
            KeyModifier::Meta => Modifiers::META,
        }
    }
}

pub(crate) fn modifier_flags(modifiers: Option<Vec<KeyModifier>>) -> plico::Modifiers {
    modifiers
        .unwrap_or_default()
        .into_iter()
        .fold(plico::Modifiers::empty(), |flags, modifier| {
            flags | modifier.into()
        })
}

pub(crate) fn key_event(
    phase: plico::KeyPhase,
    key: String,
    modifiers: Option<Vec<KeyModifier>>,
    repeat: bool,
    code: Option<String>,
) -> plico_renderer::UiEvent {
    let mut event = plico::KeyEvent::logical(phase, key, modifier_flags(modifiers));
    if let Some(code) = code {
        event.code = code;
    }
    event.repeat = repeat;
    plico_renderer::UiEvent::Key(event)
}
