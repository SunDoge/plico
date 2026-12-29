use crate::{
    ArchiveSnafu, Error, Installation, IntegritySnafu, Result, Staged, Update,
    feed::Artifact,
    storage::{self, Phase, Receipt, Transaction},
};
use ring::digest::{Context, SHA256};
use snafu::ensure;
use std::{
    fs::{self, File},
    io::{self, Seek, Write},
    ops::ControlFlow,
    path::Path,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Download {
    Delta { bytes: u64 },
    Full { bytes: u64 },
}

impl Download {
    pub fn bytes(self) -> u64 {
        match self {
            Self::Delta { bytes } | Self::Full { bytes } => bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Progress {
    pub download: Download,
    pub received: u64,
    /// Index in the host’s configured source list, starting at zero.
    pub source_index: usize,
}

type Observer<'a> = dyn FnMut(Progress) -> ControlFlow<()> + 'a;

impl Progress {
    fn report(self, observer: &mut Observer<'_>) -> Result<()> {
        if observer(self).is_break() {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
}

impl Update {
    /// Download, verify and reconstruct the candidate next to the installation.
    pub fn stage(&self, install: &Installation) -> Result<Staged> {
        self.stage_with_progress(install, &mut |_| ControlFlow::Continue(()))
    }

    /// Return `ControlFlow::Break(())` to cancel. Each new mirror and any
    /// fallback to a full package starts with a new zero-byte progress event.
    pub fn stage_with_progress(
        &self,
        install: &Installation,
        observer: &mut Observer<'_>,
    ) -> Result<Staged> {
        let transaction = Transaction::lock(install)?;
        transaction.ensure_ready()?;
        let original = install.snapshot()?;
        let work = tempfile::Builder::new()
            .rand_bytes(16)
            .tempdir_in(&transaction.dir)?;
        let candidate = work.path().join("candidate");
        let download = self.prepare(install, &candidate, work.path(), observer)?;
        let exe = install.executable_at(&candidate);
        ensure!(
            fs::symlink_metadata(&exe)?.is_file(),
            IntegritySnafu {
                reason: "no regular executable"
            }
        );
        let updated = storage::snapshot(&candidate, install.is_bundle())?;
        let digest = if install.is_bundle() {
            storage::file_hash(&exe)?
        } else {
            updated
        };
        ensure!(
            hex::encode(digest).eq_ignore_ascii_case(self.expected_executable()),
            IntegritySnafu {
                reason: "executable SHA-256 mismatch"
            }
        );
        ensure!(
            original != updated,
            IntegritySnafu {
                reason: "identical installation"
            }
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(install.executable_at(&install.root))?
                .permissions()
                .mode()
                & 0o755;
            fs::set_permissions(&exe, fs::Permissions::from_mode(mode))?;
        }
        let receipt = Receipt {
            id: work
                .path()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            phase: Phase::Pending,
            from: self.current.clone(),
            version: self.version().clone(),
            original,
            updated,
        };
        Ok(Staged {
            transaction,
            work,
            receipt,
            download,
        })
    }

    fn prepare(
        &self,
        install: &Installation,
        candidate: &Path,
        work: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<Download> {
        let full = if self.member().is_some() {
            ensure!(
                cfg!(feature = "archives"),
                ArchiveSnafu {
                    reason: "enable the archives feature"
                }
            );
            work.join("archive")
        } else {
            ensure!(
                !install.is_bundle(),
                ArchiveSnafu {
                    reason: "bundle requires an archive"
                }
            );
            candidate.to_owned()
        };
        #[cfg(feature = "delta")]
        let package = self.package_base();
        let download = match self.delta() {
            #[cfg(feature = "delta")]
            Some(delta)
                if self.apply_delta(
                    delta,
                    package.unwrap_or(&install.root),
                    if package.is_some() { &full } else { candidate },
                    work,
                    observer,
                )? =>
            {
                // An installation patch already restored the final executable or bundle.
                if package.is_none() {
                    return Ok(self.download());
                }
                ensure!(
                    full.metadata()?.len() == self.full().bytes
                        && hex::encode(storage::file_hash(&full)?)
                            .eq_ignore_ascii_case(&self.full().sha256),
                    IntegritySnafu {
                        reason: "restored package mismatch"
                    }
                );
                self.download()
            }
            _ => {
                let download = Download::Full {
                    bytes: self.full().bytes,
                };
                self.fetch(self.full(), download, &full, observer)?;
                download
            }
        };
        #[cfg(feature = "archives")]
        if let Some(member) = self.member() {
            crate::archive::extract(
                &full,
                &self.full().name,
                member,
                candidate,
                install.is_bundle(),
            )?;
            fs::remove_file(full)?;
        }
        Ok(download)
    }

    #[cfg(feature = "delta")]
    fn apply_delta(
        &self,
        delta: &Artifact,
        base: &Path,
        output: &Path,
        work: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<bool> {
        let patch = work.join("patch");
        if let Err(err) = self.fetch(delta, self.download(), &patch, observer) {
            if matches!(err, Error::Fetch { .. }) {
                fs::remove_file(patch)?;
                return Ok(false);
            }
            return Err(err);
        }

        // Anvix validates the base and every output before publishing.
        let result = anvix_delta::apply(base, &patch, output);
        fs::remove_file(patch)?;
        match result {
            Ok(_) => Ok(true),
            Err(err) => {
                // A cache miss or changed base may fall back to the full package.
                // Do not start another transfer after a local write failure.
                if let Some(source) = err.downcast_ref::<io::Error>()
                    && !matches!(
                        source.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::UnexpectedEof
                    )
                {
                    return Err(io::Error::other(err).into());
                }
                Ok(false)
            }
        }
    }

    fn fetch(
        &self,
        asset: &Artifact,
        download: Download,
        path: &Path,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        let mut file = File::create_new(path)?;
        let mut failure = None;
        for (source_index, source) in self.mirrors() {
            let progress = Progress {
                download,
                received: 0,
                source_index,
            };
            progress.report(observer)?;
            match asset.transfer(source, &mut file, progress, observer) {
                Ok(()) => {
                    file.sync_all()?;
                    return Ok(());
                }
                // Never mix partial data, or re-read metadata from an asset mirror.
                Err(err @ Error::Integrity { .. }) => failure = Some(err),
                Err(err @ Error::Fetch { .. }) => {
                    failure.get_or_insert(err);
                }
                Err(err) => return Err(err),
            }
            file.set_len(0)?;
            file.rewind()?;
        }
        Err(failure.expect("the primary source is always configured"))
    }
}

impl Artifact {
    fn transfer(
        &self,
        source: &dyn crate::Source,
        file: &mut File,
        mut progress: Progress,
        observer: &mut Observer<'_>,
    ) -> Result<()> {
        let fetch_error = |source| Error::Fetch {
            name: self.name.clone(),
            source,
        };
        let mut input = source.open(&self.name).map_err(fetch_error)?;
        let mut hash = Context::new(&SHA256);
        let mut buffer = [0; 64 * 1024];
        loop {
            let n = match input.read(&mut buffer) {
                Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                result => result.map_err(fetch_error)?,
            };
            if n == 0 {
                break;
            }
            progress.received += n as u64;
            ensure!(
                progress.received <= self.bytes,
                IntegritySnafu {
                    reason: "asset exceeds declared size"
                }
            );
            file.write_all(&buffer[..n])?;
            hash.update(&buffer[..n]);
            progress.report(observer)?;
        }
        ensure!(
            progress.received == self.bytes,
            IntegritySnafu {
                reason: "truncated asset"
            }
        );
        ensure!(
            hex::encode(hash.finish()).eq_ignore_ascii_case(&self.sha256),
            IntegritySnafu {
                reason: "asset SHA-256 mismatch"
            }
        );
        Ok(())
    }
}
