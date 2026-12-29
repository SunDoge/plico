//! All transaction paths are derived from a host-owned installation, never from the feed.
use crate::{Error, Installation, Result, Version};
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use snafu::ensure;
use std::{
    fs::{self, File, TryLockError},
    io::{self, Read},
    path::{Path, PathBuf},
};

pub(crate) type Digest = [u8; 32];
const MAX_RECEIPT: u64 = 4096;

/// Missing and dangling links have different meanings in update state.
fn metadata(path: &Path) -> Result<Option<fs::Metadata>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err.into()),
    }
}

pub(crate) fn finish(context: Context) -> Digest {
    context
        .finish()
        .as_ref()
        .try_into()
        .expect("SHA-256 digest length")
}

pub(crate) fn file_hash(path: &Path) -> io::Result<Digest> {
    let mut hash = Context::new(&SHA256);
    let mut input = File::open(path)?;
    let mut buffer = [0; 64 * 1024];
    loop {
        let n = input.read(&mut buffer)?;
        if n == 0 {
            return Ok(finish(hash));
        }
        hash.update(&buffer[..n]);
    }
}

// Detect edits between staging and activation, including changes to a bundle's
// resources. This local snapshot is independent of Anvix's patch format.
pub(crate) fn snapshot(path: &Path, bundle: bool) -> Result<Digest> {
    let ty = fs::symlink_metadata(path)?.file_type();
    if !bundle && ty.is_file() {
        return Ok(file_hash(path)?);
    }
    if !bundle || !ty.is_dir() {
        return Err(Error::Changed);
    }
    let mut hash = Context::new(&SHA256);
    let mut pending = vec![path.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let mut entries = fs::read_dir(&dir)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let file = entry.path();
            let relative = file.strip_prefix(path).map_err(|_| Error::Changed)?;
            hash.update(relative.as_os_str().as_encoded_bytes());
            hash.update(&[0]);
            let kind = entry.file_type()?;
            if kind.is_dir() {
                hash.update(b"d");
                pending.push(file);
            } else if kind.is_file() {
                hash.update(b"f");
                hash.update(&file_hash(&file)?);
            } else {
                return Err(Error::Changed);
            }
        }
    }
    Ok(finish(hash))
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Receipt {
    // This is only an identifier. No on-disk paths come from the journal.
    pub id: String,
    pub phase: Phase,
    pub from: Version,
    pub version: Version,
    pub original: Digest,
    pub updated: Digest,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Phase {
    Pending,
    Trial,
    Confirmed,
}

struct Lock(File);

impl Drop for Lock {
    fn drop(&mut self) {
        // An unrelated concurrent process launch can briefly inherit this
        // descriptor before exec. Release the lock before closing our copy.
        let _ = self.0.unlock();
    }
}

/// Hold one OS file lock from the first base read through activation. Keep
/// the lock file at a stable name: unlinking it could create a second lock.
pub(crate) struct Transaction {
    _lock: Lock,
    pub dir: PathBuf,
    pub install: Installation,
}

impl Transaction {
    pub fn lock(install: &Installation) -> Result<Self> {
        let dir = install.state_dir();
        let builder = &mut fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(builder, 0o700);
        if let Err(e) = builder.create(&dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e.into());
        }
        let meta = fs::symlink_metadata(&dir)?;
        ensure!(meta.is_dir(), crate::ChangedSnafu);
        #[cfg(unix)]
        ensure!(
            std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o077 == 0,
            crate::ChangedSnafu
        );
        let lock_path = dir.join("lock");
        ensure!(
            metadata(&lock_path)?.is_none_or(|meta| meta.is_file()),
            crate::ChangedSnafu
        );
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock_path)?;
        lock.try_lock().map_err(|e| match e {
            TryLockError::WouldBlock => Error::Busy,
            TryLockError::Error(source) => Error::Io { source },
        })?;
        Ok(Self {
            _lock: Lock(lock),
            dir,
            install: install.clone(),
        })
    }

    fn slot(&self) -> PathBuf {
        self.dir.join("previous")
    }

    fn journal(&self) -> PathBuf {
        self.dir.join("transaction.json")
    }

    pub fn ensure_ready(&self) -> Result<()> {
        ensure!(self.pending()?.is_none(), crate::PendingSnafu);
        // Windows may still have a confirmed, running image to retire.
        ensure!(metadata(&self.journal())?.is_none(), crate::BusySnafu);
        Ok(())
    }

    /// The receipt is durable before either path is changed. Never clean up
    /// an unrecognized backup, even after a crash or an external reinstall.
    pub fn pending(&self) -> Result<Option<Receipt>> {
        let journal = self.journal();
        let Some(meta) = metadata(&journal)? else {
            ensure!(metadata(&self.slot())?.is_none(), crate::ChangedSnafu);
            return Ok(None);
        };
        ensure!(
            meta.is_file() && meta.len() <= MAX_RECEIPT,
            crate::ChangedSnafu
        );
        let receipt: Receipt = serde_json::from_reader(File::open(journal)?)?;
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        self.finish_interrupted_swap(&receipt)?;
        let current = self.install.snapshot()?;
        let slot = self.slot();
        match metadata(&slot)? {
            None => {
                // Interrupted before the first rename or after confirmation.
                ensure!(
                    current == receipt.original || current == receipt.updated,
                    crate::ChangedSnafu
                );
                fs::remove_file(self.journal())?;
                Ok(None)
            }
            Some(_) => {
                let previous = snapshot(&slot, self.install.is_bundle())?;
                if current == receipt.original && previous == receipt.updated {
                    // No activation, or rollback completed before cleanup.
                    self.clear()?;
                    return Ok(None);
                }
                ensure!(
                    current == receipt.updated && previous == receipt.original,
                    crate::ChangedSnafu
                );
                if receipt.phase == Phase::Confirmed {
                    self.clear()?;
                    return Ok(None);
                }
                Ok(Some(receipt))
            }
        }
    }

    pub fn save(&self, receipt: &Receipt) -> Result<()> {
        let mut journal = tempfile::NamedTempFile::new_in(&self.dir)?;
        serde_json::to_writer(&mut journal, receipt)?;
        ensure!(
            journal.as_file().metadata()?.len() <= MAX_RECEIPT,
            crate::ManifestSnafu {
                reason: "version information exceeds receipt limit"
            }
        );
        journal.as_file().sync_all()?;
        if receipt.phase == Phase::Pending {
            journal.persist_noclobber(self.journal())
        } else {
            journal.persist(self.journal())
        }
        .map_err(|e| e.error)?;
        Ok(())
    }

    pub fn activate(&self, candidate: &Path, receipt: &Receipt) -> Result<()> {
        ensure!(metadata(&self.slot())?.is_none(), crate::ChangedSnafu);
        self.save(receipt)?;
        fs::rename(candidate, self.slot())?;
        self.swap()
    }

    pub fn confirm(&self, mut receipt: Receipt) -> Result<()> {
        // A completed trial must never look like a crash just because the
        // previous process still has its executable mapped.
        receipt.phase = Phase::Confirmed;
        self.save(&receipt)?;
        self.clear()
    }

    fn clear(&self) -> Result<()> {
        if self.install.is_bundle() {
            fs::remove_dir_all(self.slot())?;
        } else if let Err(error) = fs::remove_file(self.slot()) {
            // ACCESS_DENIED, SHARING_VIOLATION and LOCK_VIOLATION. Keep the
            // receipt so the next launch can verify the file before removal.
            #[cfg(windows)]
            if matches!(error.raw_os_error(), Some(5 | 32 | 33)) {
                return Ok(());
            }
            return Err(error.into());
        }
        fs::remove_file(self.journal())?;
        Ok(())
    }

    pub fn rollback(&self) -> Result<()> {
        self.swap()?;
        self.clear()
    }

    // Exchange rather than removing the original first. Unsupported file
    // systems fail with the installed path intact.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn swap(&self) -> Result<()> {
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        renameat_with(
            CWD,
            &self.install.root,
            CWD,
            self.slot(),
            RenameFlags::EXCHANGE,
        )
        .map_err(io::Error::from)?;
        Ok(())
    }

    // Windows permits moving a running executable aside, but not overwriting
    // it. Keep the displaced file until its replacement is in place.
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn swap(&self) -> Result<()> {
        let displaced = self.dir.join("displaced");
        let root = &self.install.root;
        ensure!(metadata(&displaced)?.is_none(), crate::ChangedSnafu);
        fs::rename(root, &displaced)?;
        if let Err(err) = fs::rename(self.slot(), root) {
            fs::rename(&displaced, root)?;
            return Err(err.into());
        }
        fs::rename(displaced, self.slot())?;
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn finish_interrupted_swap(&self, receipt: &Receipt) -> Result<()> {
        let displaced = self.dir.join("displaced");
        if metadata(&displaced)?.is_some() {
            let digest = snapshot(&displaced, self.install.is_bundle())?;
            ensure!(
                digest == receipt.original || digest == receipt.updated,
                crate::ChangedSnafu
            );
            let target = if metadata(&self.install.root)?.is_none() {
                self.install.root.clone()
            } else {
                self.slot()
            };
            ensure!(metadata(&target)?.is_none(), crate::ChangedSnafu);
            fs::rename(displaced, target)?;
        }
        Ok(())
    }
}
