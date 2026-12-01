use crate::{NetImageCache, maintenance::Gate};
use std::sync::Arc;

pub(crate) struct Preload {
    cache: NetImageCache,
    url: String,
    gate: Arc<Gate>,
}
impl Preload {
    pub(crate) fn reserve(cache: &NetImageCache, url: &str) -> Option<Self> {
        cache.directory.as_ref()?;
        let gate = cache.loads.reserve(url).ok()?;
        Some(Self {
            cache: cache.clone(),
            url: url.into(),
            gate,
        })
    }

    pub(crate) fn run(self) {
        if self.cache.loads.current(&self.url, &self.gate) {
            let _ = self.cache.fetch(
                &self.url,
                false,
                &self.gate,
                crate::ImageLoadContext::default(),
                |_| Ok::<(), std::convert::Infallible>(()),
                is_picture,
            );
        }
    }
}

fn is_picture(bytes: &[u8]) -> bool {
    imagesize::blob_size(bytes).is_ok()
        || bytes[..bytes.len().min(4096)]
            .windows(4)
            .any(|tag| tag == b"<svg")
}
