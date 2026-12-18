//! Ordered items and their alternative encodings, shared across clipboard and drag sessions.
//! Adapted from MyGO transfer/data.go at 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc (MIT).
#[doc(hidden)]
pub mod mime;
mod paths;
mod representation;
#[cfg(test)]
mod tests;
pub use representation::Representation;

use snafu::Snafu;
use std::sync::Arc;

pub const TEXT: &str = "text/plain";
pub const HTML: &str = "text/html";
pub const URI_LIST: &str = "text/uri-list";
pub const FILE_LIST: &str = "application/x-mygo-file-list";
pub const PNG: &str = "image/png";
pub const MARKDOWN: &str = "text/markdown";

#[derive(Clone, Debug, PartialEq, Eq, Snafu)]
pub enum Error {
    #[snafu(display("invalid transfer format"))]
    InvalidFormat,
    #[snafu(display("duplicate representation: {format}"))]
    Duplicate { format: String },
    #[snafu(display("representation unavailable"))]
    Unavailable,
    #[snafu(display("transfer provider failed: {message}"))]
    Provider { message: String },
    #[snafu(display("transfer provider panicked"))]
    ProviderPanic,
    #[snafu(display("invalid transfer URL"))]
    InvalidUrl,
    #[snafu(display("expected an absolute file path without NUL bytes"))]
    InvalidPath,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Item(Arc<[Representation]>);

impl Item {
    pub fn new(reps: impl IntoIterator<Item = Representation>) -> Result<Self, Error> {
        let mut collected = Vec::new();
        for rep in reps {
            if collected
                .iter()
                .any(|r: &Representation| r.format() == rep.format())
            {
                return Err(Error::Duplicate {
                    format: rep.format().into(),
                });
            }
            collected.push(rep);
        }
        Ok(Self(collected.into()))
    }

    pub fn formats(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(Representation::format)
    }

    pub fn read(&self, format: &str) -> Result<Arc<[u8]>, Error> {
        self.0
            .iter()
            .find(|r| r.format() == format)
            .ok_or(Error::Unavailable)?
            .read()
    }
}

/// Clones share immutable bytes and provider results. Each new session uses a fresh snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Data(Arc<[Item]>);

impl Data {
    pub fn new(items: impl IntoIterator<Item = Item>) -> Self {
        Self(items.into_iter().collect())
    }
    pub fn items(&self) -> &[Item] {
        &self.0
    }

    pub fn formats(&self) -> Vec<&str> {
        let mut formats = Vec::new();
        for name in self.items().iter().flat_map(Item::formats) {
            if !formats.contains(&name) {
                formats.push(name);
            }
        }
        formats
    }

    pub fn preferred<'a>(&self, formats: &[&'a str]) -> Option<&'a str> {
        formats
            .iter()
            .copied()
            .find(|&f| self.items().iter().any(|i| i.formats().any(|v| v == f)))
    }

    pub fn snapshot(&self) -> Self {
        Self::new(
            self.items()
                .iter()
                .map(|item| Item(item.0.iter().map(Representation::snapshot).collect())),
        )
    }

    pub fn read(&self, format: &str) -> Result<Vec<u8>, Error> {
        let separator: &[u8] = match format {
            TEXT => b"\n",
            URI_LIST | FILE_LIST => b"\r\n",
            _ => b"",
        };
        let mut output: Option<Vec<u8>> = None;
        for item in self
            .items()
            .iter()
            .filter(|item| item.formats().any(|f| f == format))
        {
            let bytes = item.read(format)?;
            if separator.is_empty() {
                return Ok(bytes.to_vec());
            }
            if let Some(bytes) = &mut output {
                bytes.extend_from_slice(separator);
            }
            output
                .get_or_insert_with(Vec::new)
                .extend_from_slice(&bytes);
        }
        output.ok_or(Error::Unavailable)
    }

    /// Freeze matching formats, preserving item boundaries and source preference order.
    pub fn materialize(&self, formats: &[&str]) -> Result<Self, Error> {
        let mut items = Vec::new();
        for item in self.items() {
            let reps = item
                .0
                .iter()
                .filter(|r| formats.contains(&r.format()))
                .map(|r| Representation::bytes(r.format(), r.read()?))
                .collect::<Result<Vec<_>, _>>()?;
            if !reps.is_empty() {
                items.push(Item(reps.into()));
            }
        }
        if items.is_empty() {
            return Err(Error::Unavailable);
        }
        Ok(Self::new(items))
    }

    pub fn text(text: &str) -> Self {
        Self::new([Item(Arc::new([Representation::bytes(
            TEXT,
            text.as_bytes(),
        )
        .expect("constant MIME type")]))])
    }
}
