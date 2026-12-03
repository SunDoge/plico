use super::{MANIFEST, error};
use crate::{IoSnafu, Result};
use ruzstd::decoding::StreamingDecoder;
use sha2::{Digest, Sha256};
use snafu::ResultExt;
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub const FILES: [&str; 5] = [
    MANIFEST,
    "LICENSE",
    "include/plico.h",
    "lib/libplico.a",
    "lib/libplico.so",
];
const MAX_ARCHIVE: u64 = 256 * 1024 * 1024;
const MAX_UNPACKED: u64 = 768 * 1024 * 1024;
const MAX_CHECKSUM: u64 = 4096;

fn checksum(mut stream: impl Read, name: &str) -> Result<String> {
    let mut text = String::new();
    stream
        .by_ref()
        .take(MAX_CHECKSUM + 1)
        .read_to_string(&mut text)
        .context(IoSnafu)?;
    let mut fields = text.split_whitespace();
    let digest = fields.next().unwrap_or_default();
    let file = fields.next().unwrap_or_default().trim_start_matches('*');
    if text.len() as u64 > MAX_CHECKSUM
        || digest.len() != 64
        || !digest.bytes().all(|byte| byte.is_ascii_hexdigit())
        || file != name
        || fields.next().is_some()
    {
        return Err(error(format!("invalid SHA-256 sidecar for {name}")));
    }
    Ok(digest.to_ascii_lowercase())
}

fn copy(mut reader: impl Read, output: &Path) -> Result<()> {
    let mut file = File::create(output).context(IoSnafu)?;
    let size = io::copy(&mut reader.by_ref().take(MAX_ARCHIVE + 1), &mut file).context(IoSnafu)?;
    if size > MAX_ARCHIVE {
        return Err(error("SDK archive exceeds the download size limit"));
    }
    Ok(())
}

pub(super) fn copy_local(source: &Path, output: &Path, name: &str) -> Result<String> {
    let mut sidecar: OsString = source.as_os_str().into();
    sidecar.push(".sha256");
    let checksum = checksum(
        File::open(&sidecar).map_err(|e| {
            error(format!(
                "could not open {}: {e}",
                Path::new(&sidecar).display()
            ))
        })?,
        name,
    )?;
    copy(File::open(source).context(IoSnafu)?, output)?;
    Ok(checksum)
}

pub(super) fn download(
    agent: &ureq::Agent,
    url: &str,
    output: &Path,
    name: &str,
) -> Result<String> {
    let mut sidecar = agent
        .get(&format!("{url}.sha256"))
        .call()
        .map_err(|e| error(format!("could not download {name}.sha256: {e}")))?;
    let checksum = checksum(sidecar.body_mut().as_reader(), name)?;
    let mut archive = agent
        .get(url)
        .call()
        .map_err(|e| error(format!("could not download {name}: {e}")))?;
    copy(archive.body_mut().as_reader(), output)?;
    Ok(checksum)
}

pub(super) fn unpack(input: &Path, expected: &str, bundle: &str, output: &Path) -> Result<()> {
    let mut digest = Sha256::new();
    io::copy(&mut File::open(input).context(IoSnafu)?, &mut digest).context(IoSnafu)?;
    if format!("{:x}", digest.finalize()) != expected {
        return Err(error("SDK archive SHA-256 mismatch"));
    }

    let decoder = StreamingDecoder::new(File::open(input).context(IoSnafu)?)
        .map_err(|e| error(format!("invalid zstd archive: {e}")))?;
    unpack_tar(decoder, bundle, output)
}

fn unpack_tar(reader: impl Read, bundle: &str, output: &Path) -> Result<()> {
    fs::create_dir(output).context(IoSnafu)?;
    fs::create_dir(output.join("lib")).context(IoSnafu)?;
    fs::create_dir(output.join("include")).context(IoSnafu)?;
    let mut archive = tar::Archive::new(reader);
    let mut remaining = MAX_UNPACKED;
    for entry in archive.entries().context(IoSnafu)? {
        let mut entry = entry.context(IoSnafu)?;
        let path = entry.path().context(IoSnafu)?;
        let name = path
            .strip_prefix(bundle)
            .ok()
            .and_then(Path::to_str)
            .ok_or_else(|| error(format!("invalid path {} in SDK archive", path.display())))?;
        let kind = entry.header().entry_type();
        if kind.is_dir() && matches!(name.trim_end_matches('/'), "" | "lib" | "include") {
            continue;
        }
        if !kind.is_file() || !FILES.contains(&name) || entry.size() > remaining {
            return Err(error(format!(
                "unexpected entry {} in SDK archive",
                path.display()
            )));
        }
        remaining -= entry.size();
        // Create only known regular files. Reject symlinks, hard links and repeated entries.
        let mut file = File::create_new(output.join(name)).context(IoSnafu)?;
        io::copy(&mut entry, &mut file).context(IoSnafu)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_must_identify_the_expected_asset() {
        let sha = "A".repeat(64);
        let sidecar = format!("{sha}  plico.tar.zst\n");
        assert_eq!(
            checksum(sidecar.as_bytes(), "plico.tar.zst").unwrap(),
            sha.to_lowercase()
        );
        assert!(checksum(sidecar.as_bytes(), "other.tar.zst").is_err());
    }

    #[test]
    fn rejects_symlinks_at_allowed_paths() {
        let temp = tempfile::tempdir().unwrap();
        let mut tar = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        tar.append_link(&mut header, "sdk/lib/libplico.so", "/tmp/outside")
            .unwrap();
        let bytes = tar.into_inner().unwrap();
        let output = temp.path().join("out");
        assert!(unpack_tar(bytes.as_slice(), "sdk", &output).is_err());
        assert!(!output.join("lib/libplico.so").exists());
    }
}
