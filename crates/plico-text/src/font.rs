use linebender_resource_handle::Blob;
use std::sync::Arc;

/// Shared application font data registered once per text context.
/// Clones retain the same font identity and backing storage.
#[derive(Clone, Debug)]
pub struct FontAsset {
    data: Blob<u8>,
    family: Option<Arc<str>>,
}
impl FontAsset {
    /// Identity-preserving shared storage for font registration.
    pub fn blob(&self) -> &Blob<u8> {
        &self.data
    }

    /// Original font bytes, shared with the registered collection.
    pub fn bytes(&self) -> &[u8] {
        self.data.as_ref()
    }
    /// Optional private family alias.
    pub fn family(&self) -> Option<&str> {
        self.family.as_deref()
    }
    /// Own an in-memory TTF/OTF file.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self {
            data: bytes.into(),
            family: None,
        }
    }
    /// Reference an embedded font without copying its bytes.
    pub fn from_static(bytes: &'static [u8]) -> Self {
        Self {
            data: Blob::new(Arc::new(bytes)),
            family: None,
        }
    }
    /// Register under a private family alias, leaving the original font untouched.
    pub fn with_family(mut self, family: impl Into<Arc<str>>) -> Self {
        self.family = Some(family.into());
        self
    }
}
