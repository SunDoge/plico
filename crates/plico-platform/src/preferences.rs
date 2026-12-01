//! Native application preferences, following MyGO plugins/preferences
//! (2b2ff53d, MIT; see the repository licenses/MyGo-MIT.txt).
use crate::app_dirs::AppDirectories;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::value::{RawValue, to_raw_value};
use snafu::Snafu;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

type Values = BTreeMap<String, Box<RawValue>>;

#[derive(Debug, Snafu)]
pub enum PreferencesError {
    #[snafu(display("cannot access preferences at {}: {source}", path.display()))]
    File { path: PathBuf, source: io::Error },
    #[snafu(display("cannot encode preference: {source}"))]
    Encode { source: serde_json::Error },
}

struct Store {
    directory: PathBuf,
    values: Mutex<Option<Values>>,
}

/// App-owned JSON settings. Clones share the same lazy snapshot across threads.
/// Each successful write merges against the latest file and replaces it atomically.
#[derive(Clone)]
pub struct Preferences(Arc<Store>);

impl Preferences {
    /// Use `preferences.json` in the application's user data directory.
    /// Construction does not touch the filesystem.
    pub fn new(dirs: &AppDirectories) -> Self {
        Self(Arc::new(Store {
            directory: dirs.data_dir.clone(),
            values: Mutex::new(None),
        }))
    }

    /// A missing, unreadable or incompatible value has no result.
    pub fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        let raw = self.read(|values| values.get(key).cloned())??;
        serde_json::from_str(raw.get()).ok()
    }

    /// List stored keys. An unreadable store is retried on the next operation.
    pub fn keys(&self) -> Vec<String> {
        self.read(|values| values.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn set<T: Serialize + ?Sized>(&self, key: &str, value: &T) -> Result<(), PreferencesError> {
        let raw = to_raw_value(value).map_err(|source| PreferencesError::Encode { source })?;
        self.edit(|values| {
            values.insert(key.to_owned(), raw);
        })
    }

    pub fn delete(&self, key: &str) -> Result<(), PreferencesError> {
        self.edit(|values| {
            values.remove(key);
        })
    }

    fn read<T>(&self, f: impl FnOnce(&Values) -> T) -> Option<T> {
        let mut cache = self.0.values.lock().expect("preferences lock");
        if cache.is_none() {
            *cache = Some(load(&self.0.directory.join("preferences.json")).ok()?);
        }
        cache.as_ref().map(f)
    }

    fn edit(&self, edit: impl FnOnce(&mut Values)) -> Result<(), PreferencesError> {
        let mut cache = self.0.values.lock().expect("preferences lock");
        let dir = &self.0.directory;
        let path = dir.join("preferences.json");
        let file_error = |source| PreferencesError::File {
            path: path.clone(),
            source,
        };
        fs::create_dir_all(dir).map_err(file_error)?;
        // Lock a stable sibling: replacing the JSON changes the identity of that file.
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(".preferences.lock"))
            .map_err(file_error)?;
        lock.lock().map_err(file_error)?;
        let mut values = load(&path).map_err(file_error)?;
        edit(&mut values);
        let bytes = serde_json::to_vec_pretty(&values)
            .map_err(|source| PreferencesError::Encode { source })?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(file_error)?;
        tmp.write_all(&bytes).map_err(file_error)?;
        tmp.persist(&path)
            .map_err(|error| file_error(error.error))?;
        *cache = Some(values);
        Ok(())
    }
}

fn load(path: &Path) -> io::Result<Values> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data).unwrap_or_default()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Values::new()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests;
