use super::{Data, Error, Item, Representation, TEXT, URI_LIST};
use url::Url;

impl Data {
    /// Advertise one absolute URL as both a URI list and plain text.
    pub fn url(raw: &str) -> Result<Self, Error> {
        if raw.contains(['\r', '\n', '\0']) || Url::parse(raw).is_err() {
            return Err(Error::InvalidUrl);
        }
        Ok(Self::new([Item::new([
            Representation::bytes(URI_LIST, raw.as_bytes())?,
            Representation::bytes(TEXT, raw.as_bytes())?,
        ])?]))
    }

    pub fn urls(&self) -> Result<Vec<String>, Error> {
        Ok(String::from_utf8_lossy(&self.read(URI_LIST)?)
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_owned)
            .collect())
    }

    #[cfg(any(unix, windows))]
    pub fn from_paths(
        paths: impl IntoIterator<Item = impl AsRef<std::path::Path>>,
    ) -> Result<Self, Error> {
        let mut items = Vec::new();
        for path in paths {
            let path = path.as_ref();
            if path.as_os_str().as_encoded_bytes().contains(&0) {
                return Err(Error::InvalidPath);
            }
            let url = Url::from_file_path(path).map_err(|_| Error::InvalidPath)?;
            let bytes = url.as_str().as_bytes();
            items.push(Item::new([
                Representation::bytes(super::FILE_LIST, bytes)?,
                Representation::bytes(URI_LIST, bytes)?,
            ])?);
        }
        Ok(Self::new(items))
    }

    #[cfg(any(unix, windows))]
    pub fn files(&self) -> Result<Vec<std::path::PathBuf>, Error> {
        let bytes = match self.read(super::FILE_LIST) {
            Err(Error::Unavailable) => self.read(URI_LIST)?,
            result => result?,
        };
        Ok(String::from_utf8_lossy(&bytes)
            .lines()
            .map(str::trim)
            .filter_map(local_path)
            .collect())
    }
}

#[cfg(any(unix, windows))]
fn local_path(line: &str) -> Option<std::path::PathBuf> {
    let url = Url::parse(line).ok()?;
    if url.scheme() != "file" || url.host_str().is_some() {
        return None;
    }
    let path = url.to_file_path().ok()?;
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let Component::Prefix(prefix) = path.components().next()? else {
            return None;
        };
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
            return None;
        }
    }
    (path.is_absolute() && !path.as_os_str().as_encoded_bytes().contains(&0)).then_some(path)
}
