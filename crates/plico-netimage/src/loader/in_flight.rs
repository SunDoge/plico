use crate::{Error, LoadedImage, NetImageCache};
use std::{
    fmt::Display,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Default)]
pub(super) struct InFlight(Arc<AtomicBool>);
impl InFlight {
    pub(super) fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub(super) fn context(&self) -> ImageLoadContext<'_> {
        ImageLoadContext {
            cancelled: Some(&self.0),
        }
    }
}

/// Publication permission for a scheduled fetch. A default context is a
/// standalone load, as used by synchronous captures outside an ImageLoader.
#[derive(Clone, Copy, Default)]
pub struct ImageLoadContext<'a> {
    cancelled: Option<&'a AtomicBool>,
}
impl ImageLoadContext<'_> {
    pub fn cancelled(self) -> bool {
        self.cancelled
            .is_some_and(|flag| flag.load(Ordering::Acquire))
    }

    /// Decode an image, retaining its provenance. The URL reservation and
    /// this job's cancellation check jointly guard every disk mutation.
    pub fn load<T, E: Display>(
        self,
        cache: &NetImageCache,
        url: &str,
        refresh: bool,
        decode: impl Fn(&[u8]) -> Result<T, E>,
    ) -> Result<LoadedImage<T>, Error> {
        let gate = cache.loads.gate(url);
        cache.fetch(url, refresh, &gate, self, decode, |_| true)
    }

    pub fn import_legacy(self, cache: &NetImageCache, url: &str, path: &Path) {
        cache.import_with_context(url, path, self);
    }
}
