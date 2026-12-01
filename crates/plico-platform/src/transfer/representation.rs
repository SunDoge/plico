use super::Error;
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, OnceLock},
};

type Provider = dyn Fn() -> Result<Vec<u8>, Error> + Send + Sync;
type Cache = OnceLock<Result<Arc<[u8]>, Error>>;

#[derive(Clone)]
enum Source {
    Bytes(Arc<[u8]>),
    Lazy {
        provide: Arc<Provider>,
        cache: Arc<Cache>,
    },
}

#[derive(Clone)]
pub struct Representation {
    format: Arc<str>,
    source: Source,
}

// Comparing or logging offers must never evaluate a provider or disclose bytes.
impl std::fmt::Debug for Representation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Representation")
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Representation {
    fn eq(&self, other: &Self) -> bool {
        self.format == other.format
            && match (&self.source, &other.source) {
                (Source::Bytes(a), Source::Bytes(b)) => a == b,
                (Source::Lazy { cache: a, .. }, Source::Lazy { cache: b, .. }) => Arc::ptr_eq(a, b),
                _ => false,
            }
    }
}
impl Eq for Representation {}

impl Representation {
    fn new(format: &str, source: Source) -> Result<Self, Error> {
        if format.is_empty() || format.contains(['\0', '\r', '\n']) {
            return Err(Error::InvalidFormat);
        }
        Ok(Self {
            format: format.into(),
            source,
        })
    }

    pub fn bytes(format: &str, bytes: impl Into<Arc<[u8]>>) -> Result<Self, Error> {
        Self::new(format, Source::Bytes(bytes.into()))
    }

    pub fn lazy(
        format: &str,
        provide: impl Fn() -> Result<Vec<u8>, Error> + Send + Sync + 'static,
    ) -> Result<Self, Error> {
        Self::new(
            format,
            Source::Lazy {
                provide: Arc::new(provide),
                cache: Arc::default(),
            },
        )
    }

    pub fn format(&self) -> &str {
        &self.format
    }

    pub(super) fn snapshot(&self) -> Self {
        match &self.source {
            Source::Bytes(_) => self.clone(),
            Source::Lazy { provide, .. } => Self {
                format: self.format.clone(),
                source: Source::Lazy {
                    provide: provide.clone(),
                    cache: Arc::default(),
                },
            },
        }
    }

    pub(super) fn read(&self) -> Result<Arc<[u8]>, Error> {
        match &self.source {
            Source::Bytes(bytes) => Ok(bytes.clone()),
            Source::Lazy { provide, cache } => cache
                .get_or_init(|| {
                    catch_unwind(AssertUnwindSafe(|| provide()))
                        .map_err(|_| Error::ProviderPanic)?
                        .map(Arc::from)
                })
                .clone(),
        }
    }
}
