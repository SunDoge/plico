//! Image loading and cache state shared by the Gallery page and capture tools.
pub(crate) mod retained;
use plico_netimage::{ImageLoadContext, ImageLoader, ImageOutcome, LoadedImage};
use plico_renderer::{
    animated_image::{AnimatedImage, AnimationLimits},
    image_surface::{ImageLoadStatus, ImageSurfaceState},
};
use std::{
    sync::{Arc, Mutex, OnceLock},
    time::Instant,
};
const WEBP: &str = "https://www.gstatic.com/webp/animated/1.webp";
const GIF: &str = "https://www.gstatic.com/webp/animated/1.gif";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    WebP,
    Gif,
}
impl Format {
    pub fn url(self) -> &'static str {
        match self {
            Self::WebP => WEBP,
            Self::Gif => GIF,
        }
    }
    fn file(self) -> &'static str {
        match self {
            Self::WebP => "google-animation-v1.webp",
            Self::Gif => "google-animation-v1.gif",
        }
    }
}
#[derive(Clone, PartialEq)]
struct Job {
    format: Format,
    ticket: u64,
    refresh: bool,
}
struct Inner {
    format: Format,
    pending: Option<Job>,
}
#[derive(Clone)]
pub struct Images {
    pub surface: ImageSurfaceState,
    inner: Arc<Mutex<Inner>>,
}
impl std::fmt::Debug for Images {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Images").field(&self.surface).finish()
    }
}
impl PartialEq for Images {
    /// Surface state and queue content, not allocation identity: a
    /// serialized state restored into a fresh host must compare equal to
    /// the live one (the persisted snapshot contract).
    /// A poisoned queue compares unequal rather than panicking.
    fn eq(&self, other: &Self) -> bool {
        if self.surface != other.surface {
            return false;
        }
        if Arc::ptr_eq(&self.inner, &other.inner) {
            return !self.inner.is_poisoned();
        }
        let (format, pending) = {
            let Ok(a) = self.inner.lock() else {
                return false;
            };
            (a.format, a.pending.clone())
        };
        let Ok(b) = other.inner.lock() else {
            return false;
        };
        format == b.format && pending == b.pending
    }
}
impl Default for Images {
    fn default() -> Self {
        Self {
            surface: ImageSurfaceState::default(),
            inner: Arc::new(Mutex::new(Inner {
                format: Format::WebP,
                pending: None,
            })),
        }
    }
}
impl Images {
    pub fn request(&self, format: Format, refresh: bool) {
        let ticket = self.surface.begin_loading();
        let mut inner = self.inner.lock().unwrap();
        inner.format = format;
        inner.pending = Some(Job {
            format,
            ticket,
            refresh,
        });
    }
    /// Invoked only by the resident host, never from a UI declaration.
    /// Verification tools may block outside the UI/event loop and pre-load a resource.
    pub fn load_for_capture(&self, format: Format) -> Result<(), String> {
        let ticket = self.surface.begin_loading();
        self.inner.lock().unwrap().format = format;
        let start = Instant::now();
        match load(format, false, ImageLoadContext::default()) {
            Ok(image) => {
                self.surface.complete_with_fade(
                    ticket,
                    Ok(image.image),
                    image.source.should_fade(start.elapsed()),
                );
                Ok(())
            }
            Err(error) => {
                self.surface.complete(ticket, Err(error.clone()));
                Err(error)
            }
        }
    }
    fn poll_requests(&self, loader: &AnimationLoader) {
        let (key, pending) = {
            let mut inner = self.inner.lock().unwrap();
            (inner.format, inner.pending.take())
        };
        let Some(job) = pending else {
            loader.touch(&key);
            return;
        };
        let surface = self.surface.clone();
        loader.request(job.format, job.refresh, move |outcome| match outcome {
            ImageOutcome::Ready { image, wait } => {
                let fade = wait.is_some_and(|delay| image.source.should_fade(delay));
                surface.complete_with_fade(job.ticket, Ok(image.image.clone()), fade);
            }
            ImageOutcome::Failed(error) => {
                surface.complete(job.ticket, Err(error));
            }
            ImageOutcome::Abandoned => {
                surface.abandon(job.ticket);
            }
        });
    }
}
const MAX_BYTES: u64 = 8 * 1024 * 1024;
fn decode(format: Format, bytes: &[u8]) -> Result<Arc<AnimatedImage>, String> {
    let limits = AnimationLimits::default();
    match format {
        Format::WebP => AnimatedImage::decode_webp(bytes, limits),
        Format::Gif => AnimatedImage::decode_gif(bytes, limits),
    }
    .map(Arc::new)
    .map_err(|e| e.to_string())
}
fn load(
    format: Format,
    refresh: bool,
    context: ImageLoadContext<'_>,
) -> Result<LoadedImage<Arc<AnimatedImage>>, String> {
    static CACHE: OnceLock<plico_netimage::NetImageCache> = OnceLock::new();
    let directory = directories::ProjectDirs::from("dev", "plico", "gallery")
        .map(|p| p.cache_dir().join("images"));
    let cache = CACHE.get_or_init(|| {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(25)))
            .https_only(true)
            .build()
            .into();
        plico_netimage::NetImageCache::new(directory.clone())
            .with_limits(MAX_BYTES, 256 << 20)
            .with_agent(agent)
    });
    // Import the previous filename-based cache as stale so an offline upgrade
    // still opens an existing image. A successful request will revalidate it.
    if let Some(path) = directory.map(|p| p.join(format.file()))
        && path.is_file()
    {
        context.import_legacy(cache, format.url(), &path);
    }
    context
        .load(cache, format.url(), refresh, |bytes| decode(format, bytes))
        .map_err(|e| e.to_string())
}
pub(crate) type AnimationLoader = ImageLoader<Format, LoadedImage<Arc<AnimatedImage>>>;

fn animation_loader() -> &'static AnimationLoader {
    static LOADER: OnceLock<AnimationLoader> = OnceLock::new();
    LOADER.get_or_init(|| {
        ImageLoader::new(
            |format, refresh, context| load(*format, refresh, context),
            |decoded| usize::try_from(decoded.image.byte_len()).unwrap_or(usize::MAX),
        )
    })
}
