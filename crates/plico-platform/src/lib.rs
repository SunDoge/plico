//! Platform contracts shared by Plico hosts.
pub mod app_dirs;
#[cfg(not(target_arch = "wasm32"))]
pub mod background;
mod builder;
pub mod effect;
mod effect_protocol;
pub mod embedded_view;
#[cfg(all(feature = "preferences", not(target_arch = "wasm32")))]
pub mod preferences;
mod resource;
pub mod transfer;
pub use resource::ResourceKey;
pub mod window;
pub mod window_lifecycle;

/// Parse links that a Plico host may delegate to the system browser or mail client.
pub fn allowed_external_url(raw: &str) -> Option<url::Url> {
    if raw.contains('\\') || raw.chars().any(char::is_control) {
        return None;
    }
    let url = url::Url::parse(raw).ok()?;
    matches!(url.scheme(), "http" | "https" | "mailto").then_some(url)
}

/// Link destinations allowed in HTML or Markdown exchanged between documents.
pub fn document_link(value: &str) -> Option<&str> {
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        return None;
    }
    if let Some((prefix, _)) = value.split_once(':')
        && !prefix.contains(['/', '?', '#'])
        && !["http", "https", "mailto"]
            .iter()
            .any(|scheme| prefix.eq_ignore_ascii_case(scheme))
    {
        return None;
    }
    Some(value)
}
