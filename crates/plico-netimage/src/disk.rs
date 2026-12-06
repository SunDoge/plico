//! Store the HTTP metadata and its validated image in a single atomic record.
use crate::Metadata;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const META_LIMIT: u64 = 64 * 1024;
const EXT: &str = "pimg";

pub(crate) fn path(directory: &Path, url: &str) -> PathBuf {
    directory.join(format!("{:x}.{EXT}", Sha256::digest(url.as_bytes())))
}

pub(super) fn is_record(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == EXT)
        && path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(crate) fn read(path: &Path, limit: u64) -> Option<(Metadata, Vec<u8>)> {
    let mut file = File::open(path).ok()?;
    let mut prefix = [0; 4];
    file.read_exact(&mut prefix).ok()?;
    let length = u64::from(u32::from_le_bytes(prefix));
    if length > META_LIMIT || file.metadata().ok()?.len().saturating_sub(4 + length) > limit {
        return None;
    }
    let mut metadata = vec![0; length as usize];
    file.read_exact(&mut metadata).ok()?;
    let metadata = serde_json::from_slice(&metadata).ok()?;
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= limit).then_some((metadata, bytes))
}

pub(crate) enum StagedRecord {
    Remove,
    Replace(tempfile::NamedTempFile),
}

impl StagedRecord {
    /// Prepare the bytes before taking the cache directory's publication lock.
    pub(crate) fn prepare(
        path: &Path,
        metadata: &Metadata,
        bytes: &[u8],
        budget: u64,
    ) -> io::Result<Option<Self>> {
        let json = serde_json::to_vec(metadata)?;
        if json.len() as u64 > META_LIMIT {
            return Ok(None);
        }
        if 4 + json.len() as u64 + bytes.len() as u64 > budget {
            return Ok(Some(Self::Remove));
        }
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(&(json.len() as u32).to_le_bytes())?;
        file.write_all(&json)?;
        file.write_all(bytes)?;
        Ok(Some(Self::Replace(file)))
    }

    /// Publish only while the URL reservation still belongs to this load.
    pub(crate) fn publish(self, path: &Path, budget: u64) -> io::Result<bool> {
        match self {
            Self::Remove => {
                let _ = fs::remove_file(path);
                Ok(false)
            }
            Self::Replace(file) => {
                file.persist(path)?;
                prune(path.parent().unwrap(), path, budget)?;
                Ok(true)
            }
        }
    }
}

fn prune(dir: &Path, keep: &Path, budget: u64) -> io::Result<()> {
    let mut entries = Vec::new();
    let mut total = 0u64;
    for entry in fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if !is_record(&path) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        if path != keep {
            entries.push((meta.modified().ok(), path, meta.len()));
        }
        total = total.saturating_add(meta.len());
    }
    if total > budget {
        entries.sort_unstable();
        for (_, path, size) in entries {
            if fs::remove_file(path).is_ok() {
                total -= size;
                if total <= budget {
                    break;
                }
            }
        }
    }
    Ok(())
}
