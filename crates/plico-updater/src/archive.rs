//! Only extract the signed member, never the whole archive into an installation.
use crate::{ArchiveSnafu, Error, Result, feed::valid_relative};
use flate2::read::GzDecoder;
use snafu::ensure;
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

const MAX_ENTRIES: usize = 100_000;
const MAX_EXPANDED: u64 = 8 << 30;
const MAX_FILE: u64 = 1 << 30;

pub(crate) fn extract(
    path: &Path,
    name: &str,
    member: &str,
    candidate: &Path,
    bundle: bool,
) -> Result<()> {
    let file = File::open(path)?;
    let mut output = Output {
        member,
        candidate,
        bundle,
        remaining: MAX_EXPANDED,
    };
    if name.ends_with(".tar.gz") {
        let mut archive = tar::Archive::new(GzDecoder::new(file).take(MAX_EXPANDED));
        for (i, entry) in archive.entries()?.enumerate() {
            ensure!(
                i < MAX_ENTRIES,
                ArchiveSnafu {
                    reason: "too many tar entries"
                }
            );
            let mut entry = entry?;
            let ty = entry.header().entry_type();
            if ty.is_dir() {
                continue;
            }
            ensure!(
                ty.is_file(),
                ArchiveSnafu {
                    reason: "non-regular tar entry"
                }
            );
            let path = entry.path_bytes().into_owned();
            output.write(&path, entry.size(), entry.header().mode()?, &mut entry)?;
        }
    } else if name.ends_with(".zip") {
        let mut archive = zip::ZipArchive::new(file).map_err(io::Error::other)?;
        ensure!(
            archive.len() <= MAX_ENTRIES,
            ArchiveSnafu {
                reason: "too many zip entries"
            }
        );
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(io::Error::other)?;
            if entry.is_dir() {
                continue;
            }
            ensure!(
                entry.is_file() && !entry.is_symlink(),
                ArchiveSnafu {
                    reason: "non-regular zip entry"
                }
            );
            let path = entry.name_raw().to_owned();
            output.write(
                &path,
                entry.size(),
                entry.unix_mode().unwrap_or(0o644),
                &mut entry,
            )?;
        }
    } else {
        return Err(Error::Archive {
            reason: "expected a .tar.gz or .zip file",
        });
    }
    ensure!(
        candidate.try_exists()?,
        ArchiveSnafu {
            reason: "missing archive member"
        }
    );
    Ok(())
}

struct Output<'a> {
    member: &'a str,
    candidate: &'a Path,
    bundle: bool,
    remaining: u64,
}

impl Output<'_> {
    fn write(&mut self, name: &[u8], size: u64, mode: u32, input: &mut dyn Read) -> Result<()> {
        let name = std::str::from_utf8(name).map_err(|_| Error::Archive {
            reason: "non-UTF-8 archive path",
        })?;
        ensure!(
            valid_relative(name),
            ArchiveSnafu {
                reason: "invalid archive path"
            }
        );
        let target = if self.bundle {
            let Some(child) = name
                .strip_prefix(self.member)
                .and_then(|s| s.strip_prefix('/'))
            else {
                return Ok(());
            };
            self.candidate.join(child)
        } else if name == self.member {
            self.candidate.to_owned()
        } else {
            return Ok(());
        };
        ensure!(
            size <= self.remaining && size <= MAX_FILE,
            ArchiveSnafu {
                reason: "expanded archive is too large"
            }
        );
        self.remaining -= size;
        fs::create_dir_all(
            target
                .parent()
                .expect("candidate is inside scratch directory"),
        )?;
        let mut out = File::create_new(target)?;
        let written = io::copy(&mut input.take(size + 1), &mut out)?;
        ensure!(
            written == size,
            ArchiveSnafu {
                reason: "incorrect uncompressed length"
            }
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            out.set_permissions(fs::Permissions::from_mode(0o600 | mode & 0o155))?;
        }
        #[cfg(not(unix))]
        let _ = mode;
        out.sync_all()?;
        Ok(())
    }
}
