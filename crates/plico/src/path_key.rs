use crate::Key;
/// Portable logical identity; never serialize arena handles across reloads.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PathKey {
    Named(String),
    Number(u64),
    Auto(u32),
    Generated(u64),
    Scoped { scope: u64, key: Box<PathKey> },
}
impl From<Key> for PathKey {
    fn from(key: Key) -> Self {
        match key {
            Key::Static(s) => Self::Named(s.into()),
            Key::Number(n) => Self::Number(n),
            Key::Auto(n) => Self::Auto(n),
            Key::Generated(n) => Self::Generated(n),
        }
    }
}
