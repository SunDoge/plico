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
