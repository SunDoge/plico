use crate::{
    BeforeInstallSnafu, ChangedSnafu, ConfigSnafu, Download, Error, IntegritySnafu, Result,
    Version,
    feed::valid_relative,
    storage::{self, Digest, Phase, Receipt, Transaction},
};
use snafu::{ResultExt, ensure};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command},
};
use tempfile::TempDir;

/// A portable installation selected by the host. The release cannot change the
/// destination or the executable used to restart the app.
#[derive(Clone, Debug)]
pub struct Installation {
    pub(crate) root: PathBuf,
    entry: Option<PathBuf>,
}

impl Installation {
    /// Install a single executable. Do not pass a system package manager's path.
    pub fn executable(path: impl AsRef<Path>) -> Result<Self> {
        Self::new(path.as_ref(), None)
    }

    /// Install a regular-file tree, e.g. a .app and `Contents/MacOS/Example`.
    pub fn bundle(root: impl AsRef<Path>, executable: &str) -> Result<Self> {
        ensure!(
            valid_relative(executable),
            ConfigSnafu {
                reason: "invalid bundle executable"
            }
        );
        Self::new(root.as_ref(), Some(executable.into()))
    }

    fn new(root: &Path, entry: Option<PathBuf>) -> Result<Self> {
        let root = std::path::absolute(root)?;
        let Some((parent, name)) = root.parent().zip(root.file_name()) else {
            return Err(Error::Config {
                reason: "installation needs a file name",
            });
        };
        let root = parent.canonicalize()?.join(name);
        #[cfg(windows)]
        ensure!(
            entry
                .as_deref()
                .unwrap_or(&root)
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")),
            ConfigSnafu {
                reason: "expected a Windows executable"
            }
        );
        Ok(Self { root, entry })
    }

    pub(crate) fn is_bundle(&self) -> bool {
        self.entry.is_some()
    }

    pub(crate) fn state_dir(&self) -> PathBuf {
        let mut name = OsString::from(".");
        name.push(self.root.file_name().expect("validated installation name"));
        name.push(".plico-update");
        self.root.with_file_name(name)
    }

    pub(crate) fn executable_at(&self, root: &Path) -> PathBuf {
        self.entry
            .as_ref()
            .map_or_else(|| root.to_owned(), |entry| root.join(entry))
    }

    pub(crate) fn snapshot(&self) -> Result<Digest> {
        ensure!(
            fs::symlink_metadata(self.executable_at(&self.root))?.is_file(),
            ChangedSnafu
        );
        storage::snapshot(&self.root, self.is_bundle())
    }

    /// Optional first-launch protection. Call once at process startup. If the
    /// last trial died before confirmation, restore the old release and return
    /// [Error::RolledBack]. In that case exit the failed process and reopen.
    pub fn begin_launch(&self, running_version: &str) -> Result<Option<FirstLaunch>> {
        let running = Version::parse(running_version).map_err(|_| Error::Config {
            reason: "invalid running version",
        })?;
        let Some((tx, mut receipt)) = self.transaction()? else {
            return Ok(None);
        };
        if receipt.version != running {
            return Ok(None);
        }
        if receipt.phase == Phase::Trial {
            tx.rollback()?;
            return Err(Error::RolledBack {
                failed: receipt.version,
                restored: receipt.from,
            });
        }
        receipt.phase = Phase::Trial;
        tx.save(&receipt)?;
        Ok(Some(FirstLaunch { tx, receipt }))
    }

    fn transaction(&self) -> Result<Option<(Transaction, Receipt)>> {
        if !self.state_dir().try_exists()? {
            return Ok(None);
        }
        let tx = Transaction::lock(self)?;
        Ok(tx.pending()?.map(|receipt| (tx, receipt)))
    }

    /// Load the last unconfirmed update, including from a new process. This never
    /// creates a state directory for an installation that has not been updated.
    pub fn pending(&self) -> Result<Option<Installed>> {
        Ok(self.transaction()?.map(|(tx, receipt)| Installed {
            install: tx.install,
            receipt,
        }))
    }
}

/// Keep this guard alive until startup succeeds. The lock distinguishes a
/// concurrent second instance from a failed first launch.
#[must_use]
pub struct FirstLaunch {
    tx: Transaction,
    receipt: Receipt,
}

impl FirstLaunch {
    pub fn confirm(self) -> Result<()> {
        ensure!(
            self.tx.pending()?.as_ref() == Some(&self.receipt),
            ChangedSnafu
        );
        self.tx.confirm(self.receipt)
    }
}

/// Dropping the value before installation cancels the update and removes the staged files.
#[must_use]
pub struct Staged {
    pub(crate) transaction: Transaction,
    pub(crate) work: TempDir,
    pub(crate) receipt: Receipt,
    pub(crate) download: Download,
}

impl Staged {
    /// The payload actually used, after any fallback to a full download.
    pub fn download(&self) -> Download {
        self.download
    }

    pub fn version(&self) -> &Version {
        &self.receipt.version
    }

    /// Give the host one final, fallible opportunity to flush data, lock
    /// sensitive state or veto the switch. No files have been replaced yet.
    pub fn install(self, before_install: impl FnOnce() -> io::Result<()>) -> Result<Installed> {
        let candidate = self.work.path().join("candidate");
        let tx = self.transaction;
        before_install().context(BeforeInstallSnafu)?;
        ensure!(
            tx.install.snapshot()? == self.receipt.original,
            ChangedSnafu
        );
        ensure!(
            storage::snapshot(&candidate, tx.install.is_bundle())? == self.receipt.updated,
            IntegritySnafu {
                reason: "staged application changed"
            }
        );
        tx.activate(&candidate, &self.receipt)?;
        Ok(Installed {
            install: tx.install,
            receipt: self.receipt,
        })
    }
}

/// The previous version remains on disk until the host explicitly confirms startup.
#[must_use]
pub struct Installed {
    install: Installation,
    receipt: Receipt,
}

impl Installed {
    pub fn version(&self) -> &Version {
        &self.receipt.version
    }

    pub fn previous_version(&self) -> &Version {
        &self.receipt.from
    }

    fn transaction(&self) -> Result<Transaction> {
        let tx = Transaction::lock(&self.install)?;
        ensure!(tx.pending()?.as_ref() == Some(&self.receipt), ChangedSnafu);
        Ok(tx)
    }

    /// Call only after a healthy start of the new version.
    pub fn confirm(self) -> Result<()> {
        self.transaction()?.confirm(self.receipt)
    }

    /// Restore the previous version, refusing to overwrite unrelated local changes.
    pub fn rollback(self) -> Result<()> {
        self.transaction()?.rollback()
    }

    /// Launch the installed executable directly, without replaying the host's
    /// arguments. Restore the previous version on spawn failure. The host owns
    /// orderly shutdown and should release any single-instance lock first.
    pub fn restart(self) -> Result<Child> {
        // The child may call begin_launch before spawn returns. Release the
        // lock after validating the receipt, and revalidate it on rollback.
        drop(self.transaction()?);
        match Command::new(self.install.executable_at(&self.install.root)).spawn() {
            Ok(child) => Ok(child),
            Err(source) => {
                self.rollback()?;
                Err(Error::Restart { source })
            }
        }
    }
}
