use crate::Key;
/// Portable logical identity; never serialize arena handles across reloads.
#[cfg_attr(
    feature = "archive",
    derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)
)]
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "archive", rkyv(
 serialize_bounds(__S: rkyv::ser::Writer + rkyv::ser::Allocator, __S::Error: rkyv::rancor::Source),
 deserialize_bounds(__D::Error: rkyv::rancor::Source),
 bytecheck(bounds(__C: rkyv::validation::ArchiveContext, __C::Error: rkyv::rancor::Source))
))]
pub enum PathKey {
    Named(String),
    Number(u64),
    Auto(u32),
    Generated(u64),
    Scoped {
        scope: u64,
        #[cfg_attr(feature = "archive", rkyv(omit_bounds))]
        key: Box<PathKey>,
    },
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
