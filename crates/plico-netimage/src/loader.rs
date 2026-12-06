//! Bounded decoded-image scheduling. MyGO ui/netimage/netimage.go, MIT, 2b2ff53d.
mod in_flight;
pub use in_flight::ImageLoadContext;
mod queue;
use crate::{NetImageCache, preload::Preload};
use queue::{Queue, Work};
use std::{
    hash::Hash,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const WORKERS: usize = 6;
const RECENT: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(10);
const MEMORY_BUDGET: usize = 128 << 20;

/// One completion per request. Ready values are shared between waiting views.
pub enum ImageOutcome<T> {
    Ready {
        image: Arc<T>,
        /// Time from the last visible request to delivery. None on a decoded cache hit.
        wait: Option<Duration>,
    },
    Failed(String),
    /// This image was forgotten, cleared, or no longer visible when its job started.
    Abandoned,
}

impl<T> Clone for ImageOutcome<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Ready { image, wait } => Self::Ready {
                image: image.clone(),
                wait: *wait,
            },
            Self::Failed(message) => Self::Failed(message.clone()),
            Self::Abandoned => Self::Abandoned,
        }
    }
}

type Notify<T> = Box<dyn FnOnce(ImageOutcome<T>) + Send>;
type Fetch<K, T> = dyn Fn(&K, bool, ImageLoadContext<'_>) -> Result<T, String> + Send + Sync;

struct Shared<K, T> {
    queue: Mutex<Queue<K, T>>,
    fetch: Box<Fetch<K, T>>,
    bytes: fn(&T) -> usize,
    now: Box<dyn Fn() -> Duration + Send + Sync>,
    budget: usize,
}

/// A host-owned loader for one family of decoded images. Clone to share the same
/// six worker slots, decoded memory budget and failure cooldown across windows.
pub struct ImageLoader<K, T>(Arc<Shared<K, T>>);

impl<K, T> Clone for ImageLoader<K, T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<K, T> ImageLoader<K, T>
where
    K: Clone + Eq + Hash + Send + 'static,
    T: Send + Sync + 'static,
{
    /// The fetch callback runs off the UI thread. Include URL and decode options in the key.
    /// Use `context.load(cache, url, refresh, decode)` for work belonging to
    /// the request, so invalidation also guards its disk writes.
    pub fn new(
        fetch: impl Fn(&K, bool, ImageLoadContext<'_>) -> Result<T, String> + Send + Sync + 'static,
        bytes: fn(&T) -> usize,
    ) -> Self {
        let start = Instant::now();
        Self::with_clock(fetch, bytes, move || start.elapsed(), MEMORY_BUDGET)
    }

    /// Supply a monotonic clock and decoded byte budget.
    pub fn with_clock(
        fetch: impl Fn(&K, bool, ImageLoadContext<'_>) -> Result<T, String> + Send + Sync + 'static,
        bytes: fn(&T) -> usize,
        now: impl Fn() -> Duration + Send + Sync + 'static,
        budget: usize,
    ) -> Self {
        Self(Arc::new(Shared {
            queue: Mutex::default(),
            fetch: Box::new(fetch),
            bytes,
            now: Box::new(now),
            budget,
        }))
    }

    /// Respond to host memory pressure by dropping the least recently used
    /// images until at most a quarter of the previously cached bytes remain.
    /// Visible views retain their own Arc and continue painting.
    pub fn drop_memory(&self) {
        self.0.queue.lock().unwrap().drop_memory();
    }

    /// Forget all decoded sizes of this URL and its encoded disk entry. Pass
    /// the same URL projection used by the fetch callback, e.g. `|key| &key.url`.
    pub fn forget(
        &self,
        cache: &NetImageCache,
        url: &str,
        url_of: impl Fn(&K) -> &str,
    ) -> std::io::Result<()> {
        self.invalidate(|key| url_of(key) == url, || cache.forget(url))
    }

    /// Clear decoded images, queued requests and disk entries. Existing view
    /// handles remain valid, and pending observers receive Abandoned once.
    pub fn clear(&self, cache: &NetImageCache) -> std::io::Result<()> {
        self.invalidate(|_| true, || cache.clear())
    }

    fn invalidate(
        &self,
        matches: impl Fn(&K) -> bool,
        remove_disk: impl FnOnce() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let mut queue = self.0.queue.lock().unwrap();
        let waiters = queue.invalidate(matches);
        let result = remove_disk();
        drop(queue);
        notify_all(waiters, ImageOutcome::Abandoned);
        result
    }

    /// Record that a mounted view still needs a previously requested key.
    /// This keeps queued work eligible and protects recently visible pixels during eviction.
    pub fn touch(&self, key: &K) {
        let mut queue = self.0.queue.lock().unwrap();
        if let Some(entry) = queue.entries.get_mut(key) {
            entry.used = (self.0.now)();
        }
    }

    /// Notify this caller once, outside internal locks. Cache hits may call back
    /// synchronously. A forced refresh bypasses cached pixels and the failure cooldown.
    pub fn request(
        &self,
        key: K,
        refresh: bool,
        notify: impl FnOnce(ImageOutcome<T>) + Send + 'static,
    ) {
        let mut queue = self.0.queue.lock().unwrap();
        let now = (self.0.now)();
        if let Some(result) = queue.cached(&key, refresh, now) {
            drop(queue);
            notify(result);
            return;
        }
        let queued = queue.subscribe(key, refresh, now, Box::new(notify));
        if queued {
            self.start_worker(queue);
        }
    }

    /// Warm encoded files for upcoming URLs on the same six workers as visible images.
    /// Queued visible requests take priority. No pixels are decoded, retained,
    /// or delivered to a view.
    pub fn preload<'a>(&self, cache: &NetImageCache, urls: impl IntoIterator<Item = &'a str>) {
        for url in urls {
            if let Some(job) = Preload::reserve(cache, url) {
                let mut queue = self.0.queue.lock().unwrap();
                queue.preload(job);
                self.start_worker(queue);
            }
        }
    }

    fn start_worker(&self, mut queue: std::sync::MutexGuard<'_, Queue<K, T>>) {
        if queue.running < WORKERS {
            queue.running += 1;
            drop(queue);
            let loader = self.clone();
            std::thread::spawn(move || loader.worker());
        }
    }

    fn worker(&self) {
        loop {
            let work = {
                let mut queue = self.0.queue.lock().unwrap();
                let Some(work) = queue.next((self.0.now)()) else {
                    queue.running -= 1;
                    return;
                };
                work
            };
            match work {
                Work::Preload(job) => job.run(),
                Work::Abandon(waiters) => notify_all(waiters, ImageOutcome::Abandoned),
                Work::Load(job) => {
                    let result = catch_unwind(AssertUnwindSafe(|| {
                        let image = (self.0.fetch)(&job.key, job.refresh, job.in_flight.context())?;
                        let bytes = (self.0.bytes)(&image);
                        Ok((Arc::new(image), bytes))
                    }))
                    .unwrap_or_else(|_| {
                        Err("image loader panicked while fetching or decoding".into())
                    });
                    let done = self.0.queue.lock().unwrap().finish(
                        job,
                        result,
                        (self.0.now)(),
                        self.0.budget,
                    );
                    if let Some((waiters, outcome)) = done {
                        notify_all(waiters, outcome);
                    }
                }
            }
        }
    }
}

fn notify_all<T>(waiters: Vec<Notify<T>>, outcome: ImageOutcome<T>) {
    for notify in waiters {
        // A failing observer must not strand the remaining views or worker slots.
        if catch_unwind(AssertUnwindSafe(|| notify(outcome.clone()))).is_err() {
            eprintln!("network image completion callback panicked");
        }
    }
}
