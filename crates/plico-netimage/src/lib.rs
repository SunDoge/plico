//! Blocking HTTP image loading for background host jobs.
//! Cache behavior follows MyGO ui/netimage/netimage.go at 2b2ff53d (MIT).
mod disk;
mod loader;
pub use loader::{ImageLoadContext, ImageLoader, ImageOutcome};
mod maintenance;
mod metadata;
mod origin;
mod preload;
pub use origin::{ImageSource, LoadedImage};

use metadata::{Metadata, unix_now};

use snafu::Snafu;
use std::{fmt::Display, path::PathBuf, sync::Arc, time::Duration};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("image request was forgotten"))]
    Forgotten,
    #[snafu(display("image request failed: {source}"))]
    Request { source: ureq::Error },
    #[snafu(display("image request returned HTTP {code}"))]
    Status { code: u16 },
    #[snafu(display("image decoding failed: {message}"))]
    Decode { message: String },
}

#[derive(Clone)]
pub struct NetImageCache {
    directory: Option<PathBuf>,
    loads: Arc<maintenance::Loads>,
    max_bytes: u64,
    disk_budget: u64,
    agent: ureq::Agent,
}

impl NetImageCache {
    /// Use a dedicated cache directory, or pass None for network-only requests.
    pub fn new(directory: Option<PathBuf>) -> Self {
        Self {
            loads: maintenance::shared_loads(directory.as_deref()),
            directory,
            max_bytes: 64 << 20,
            disk_budget: 256 << 20,
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(60)))
                .build()
                .into(),
        }
    }

    pub fn with_limits(mut self, max_image_bytes: u64, disk_budget_bytes: u64) -> Self {
        self.max_bytes = max_image_bytes;
        self.disk_budget = disk_budget_bytes;
        self
    }

    /// Supply the host's HTTPS, proxy and timeout policy.
    pub fn with_agent(mut self, agent: ureq::Agent) -> Self {
        self.agent = agent;
        self
    }

    /// Move an existing file for this URL into the cache as a stale entry.
    /// It stays subject to the caller's normal decoder validation.
    pub fn import_legacy(&self, url: &str, file: &std::path::Path) {
        self.import_with_context(url, file, ImageLoadContext::default());
    }

    fn import_with_context(
        &self,
        url: &str,
        file: &std::path::Path,
        context: ImageLoadContext<'_>,
    ) {
        use std::io::Read;
        if context.cancelled() {
            return;
        }
        let Some(directory) = &self.directory else {
            return;
        };
        let gate = self.loads.gate(url);
        let _guard = gate.lock().unwrap_or_else(|e| e.into_inner());
        let path = disk::path(directory, url);
        if path.exists() {
            return;
        }
        let Ok(input) = std::fs::File::open(file) else {
            return;
        };
        let mut bytes = Vec::new();
        if input
            .take(self.max_bytes.saturating_add(1))
            .read_to_end(&mut bytes)
            .is_ok()
            && bytes.len() as u64 <= self.max_bytes
            && !context.cancelled()
            && let Ok(Some(record)) =
                disk::StagedRecord::prepare(&path, &Metadata::default(), &bytes, self.disk_budget)
        {
            self.loads.place(url, &gate, context, || {
                if matches!(record.publish(&path, self.disk_budget), Ok(true)) {
                    let _ = std::fs::remove_file(file);
                }
            });
        }
    }

    /// Revalidate expired entries, or force revalidation with refresh.
    /// An offline response or an undecodable replacement can use the last good image.
    pub fn load<T, E: Display>(
        &self,
        url: &str,
        refresh: bool,
        decode: impl Fn(&[u8]) -> Result<T, E>,
    ) -> Result<T, Error> {
        self.load_with_source(url, refresh, decode)
            .map(|loaded| loaded.image)
    }

    /// Load as above, retaining the response provenance for arrival transitions.
    pub fn load_with_source<T, E: Display>(
        &self,
        url: &str,
        refresh: bool,
        decode: impl Fn(&[u8]) -> Result<T, E>,
    ) -> Result<LoadedImage<T>, Error> {
        ImageLoadContext::default().load(self, url, refresh, decode)
    }

    fn fetch<T, E: Display>(
        &self,
        url: &str,
        refresh: bool,
        gate: &Arc<maintenance::Gate>,
        context: ImageLoadContext<'_>,
        decode: impl Fn(&[u8]) -> Result<T, E>,
        accept_for_disk: impl Fn(&[u8]) -> bool,
    ) -> Result<LoadedImage<T>, Error> {
        let _guard = gate.lock().unwrap_or_else(|e| e.into_inner());
        if context.cancelled() {
            return Err(Error::Forgotten);
        }
        let path = self.directory.as_ref().map(|p| disk::path(p, url));
        let cached = path.as_ref().and_then(|p| disk::read(p, self.max_bytes));
        let decode = |bytes: &[u8]| {
            decode(bytes).map_err(|e| Error::Decode {
                message: e.to_string(),
            })
        };
        let from_disk = |source| {
            let (_, bytes) = cached.as_ref().unwrap();
            decode(bytes)
                .inspect_err(|_| {
                    if let Some(p) = &path {
                        self.loads.place(url, gate, context, || {
                            let _ = std::fs::remove_file(p);
                        });
                    }
                })
                .map(|image| LoadedImage { image, source })
        };
        if !refresh
            && cached
                .as_ref()
                .is_some_and(|(meta, _)| meta.fresh_until > unix_now())
        {
            return from_disk(ImageSource::FreshDisk);
        }
        let mut request = self
            .agent
            .get(url)
            .config()
            .http_status_as_error(false)
            .build();
        if let Some((meta, _)) = &cached {
            for (header, value) in [
                ("If-None-Match", &meta.etag),
                ("If-Modified-Since", &meta.modified),
            ] {
                if let Some(value) = value {
                    request = request.header(header, value);
                }
            }
        }
        let mut response = match request.call() {
            Ok(response) => response,
            Err(_) if cached.is_some() => return from_disk(ImageSource::StaleDisk),
            Err(source) => return Err(Error::Request { source }),
        };
        let code = response.status().as_u16();
        let (mut meta, no_store) = Metadata::from_headers(response.headers(), unix_now());
        let store = |meta: &Metadata, bytes: &[u8]| {
            let Some(p) = &path else { return };
            if context.cancelled() {
                return;
            }
            if no_store {
                self.loads.place(url, gate, context, || {
                    let _ = std::fs::remove_file(p);
                });
            } else if accept_for_disk(bytes)
                && let Ok(Some(record)) =
                    disk::StagedRecord::prepare(p, meta, bytes, self.disk_budget)
            {
                self.loads.place(url, gate, context, || {
                    let _ = record.publish(p, self.disk_budget);
                });
            }
        };
        if code == 304
            && let Some((old, bytes)) = &cached
        {
            let image = from_disk(ImageSource::RevalidatedDisk)?;
            meta.etag = meta.etag.or_else(|| old.etag.clone());
            meta.modified = meta.modified.or_else(|| old.modified.clone());
            store(&meta, bytes);
            return Ok(image);
        }
        if code != 200 {
            return if code >= 500 && cached.is_some() {
                from_disk(ImageSource::StaleDisk)
            } else {
                Err(Error::Status { code })
            };
        }
        let bytes = match response
            .body_mut()
            .with_config()
            .limit(self.max_bytes)
            .read_to_vec()
        {
            Ok(bytes) => bytes,
            Err(_) if cached.is_some() => return from_disk(ImageSource::StaleDisk),
            Err(source) => return Err(Error::Request { source }),
        };
        match decode(&bytes) {
            Ok(image) => {
                store(&meta, &bytes);
                Ok(LoadedImage {
                    image,
                    source: ImageSource::Network,
                })
            }
            Err(_) if cached.is_some() => from_disk(ImageSource::DiskAfterInvalidDownload),
            Err(error) => Err(error),
        }
    }
}
