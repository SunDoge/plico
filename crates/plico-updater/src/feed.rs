use crate::{ConfigSnafu, Download, Error, ManifestSnafu, Result, Version};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use snafu::ensure;
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::PathBuf,
    sync::Arc,
};

/// Sign this prefix followed by the exact UTF-8 manifest bytes with Ed25519.
/// The detached .sig is the 64-byte signature, without any encoding.
pub const SIGNATURE_CONTEXT: &[u8] = b"plico-updater/v1\0";
const MAX_MANIFEST: u64 = 1 << 20;

/// A release directory. The SDK supplies only single, validated file names.
/// The source controls transport and credentials, never the verification key.
pub trait Source: Send + Sync {
    fn open(&self, name: &str) -> io::Result<Box<dyn Read>>;
}

pub(crate) fn valid_name(name: &str) -> bool {
    name.len() <= 255
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Artifact {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

impl Artifact {
    fn validate(&self) -> Result<()> {
        ensure!(
            valid_name(&self.name) && self.bytes > 0 && valid_sha256(&self.sha256),
            ManifestSnafu {
                reason: "invalid asset name, size or SHA-256"
            }
        );
        Ok(())
    }
}

fn valid_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Base {
    #[default]
    Installation,
    Package,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    app: String,
    target: String,
    version: Version,
    #[serde(default)]
    notes: String,
    full: Artifact,
    member: Option<String>,
    executable_sha256: Option<String>,
    #[serde(default)]
    delta_base: Base,
    #[serde(default)]
    deltas: BTreeMap<Version, Artifact>,
}

/// Immutable release identity and transport, configured by the application.
#[derive(Clone)]
pub struct Updater {
    app: String,
    current: Version,
    target: String,
    key: [u8; 32],
    sources: Vec<Arc<dyn Source>>,
    prereleases: bool,
    limit: u64,
    previous_package: Option<PathBuf>,
}

impl Updater {
    pub fn new(
        app: &str,
        current: &str,
        target: &str,
        public_key: [u8; 32],
        source: impl Source + 'static,
    ) -> Result<Self> {
        ensure!(
            valid_name(app) && valid_name(target) && target.len() <= 200,
            ConfigSnafu {
                reason: "invalid application ID or release target"
            }
        );
        let current = Version::parse(current).map_err(|_| Error::Config {
            reason: "invalid current version",
        })?;
        Ok(Self {
            app: app.into(),
            current,
            target: target.into(),
            key: public_key,
            sources: vec![Arc::new(source)],
            prereleases: false,
            limit: 1 << 30,
            previous_package: None,
        })
    }

    /// Add another release mirror. Each mirror is held to the same signing key.
    /// A valid "up to date" answer is authoritative; a failed check tries the next source.
    pub fn with_fallback(mut self, source: impl Source + 'static) -> Self {
        self.sources.push(Arc::new(source));
        self
    }

    pub fn allow_prereleases(mut self, allow: bool) -> Self {
        self.prereleases = allow;
        self
    }

    /// Limit each download, including any full fallback. Defaults to 1 GiB.
    pub fn max_download_bytes(mut self, bytes: u64) -> Self {
        self.limit = bytes;
        self
    }

    /// For Anvix package-level patches, supply the previous archive byte-for-byte.
    /// No cache is needed for deltas built from the installed executable or bundle.
    pub fn with_previous_package(mut self, package: impl Into<PathBuf>) -> Self {
        self.previous_package = Some(package.into());
        self
    }

    /// Verify the feed before decoding release metadata or requesting any payload.
    pub fn check(&self) -> Result<Option<Update>> {
        let mut last = Error::Signature;
        for (index, source) in self.sources.iter().enumerate() {
            match self.check_source(index, source.as_ref()) {
                Ok(result) => return Ok(result),
                Err(err) => last = err,
            }
        }
        Err(last)
    }

    fn check_source(&self, index: usize, source: &dyn Source) -> Result<Option<Update>> {
        let name = format!("update-{}.json", self.target);
        let mut signed = SIGNATURE_CONTEXT.to_vec();
        Self::read_into(source, &name, MAX_MANIFEST, &mut signed)?;
        let mut signature = Vec::new();
        Self::read_into(source, &format!("{name}.sig"), 64, &mut signature)?;
        UnparsedPublicKey::new(&ED25519, self.key)
            .verify(&signed, &signature)
            .map_err(|_| Error::Signature)?;
        let manifest: Manifest = serde_json::from_slice(&signed[SIGNATURE_CONTEXT.len()..])?;
        ensure!(
            manifest.schema == 1 && manifest.app == self.app && manifest.target == self.target,
            ManifestSnafu {
                reason: "unexpected schema, application ID or release target"
            }
        );
        if !manifest.version.cmp_precedence(&self.current).is_gt()
            || !self.prereleases && !manifest.version.pre.is_empty()
        {
            return Ok(None);
        }
        manifest.full.validate()?;
        ensure!(
            manifest.full.bytes <= self.limit,
            ManifestSnafu {
                reason: "full download exceeds size limit"
            }
        );
        match (&manifest.member, &manifest.executable_sha256) {
            (None, None) => {}
            (Some(member), Some(digest)) if valid_sha256(digest) && valid_relative(member) => {}
            _ => {
                return Err(Error::Manifest {
                    reason: "archive requires member and executable_sha256 together",
                });
            }
        }
        let archive =
            manifest.full.name.ends_with(".tar.gz") || manifest.full.name.ends_with(".zip");
        ensure!(
            manifest.member.is_some() == archive,
            ManifestSnafu {
                reason: "archive format and member disagree"
            }
        );
        for delta in manifest.deltas.values() {
            delta.validate()?;
        }
        Ok(Some(Update {
            previous_package: self.previous_package.clone(),
            manifest,
            sources: self.sources.clone(),
            preferred: index,
            current: self.current.clone(),
        }))
    }

    fn read_into(source: &dyn Source, name: &str, limit: u64, bytes: &mut Vec<u8>) -> Result<()> {
        let mut stream = source.open(name).map_err(|source| Error::Fetch {
            name: name.into(),
            source,
        })?;
        let len = stream
            .by_ref()
            .take(limit + 1)
            .read_to_end(bytes)
            .map_err(|source| Error::Fetch {
                name: name.into(),
                source,
            })?;
        ensure!(
            (len as u64) <= limit,
            ManifestSnafu {
                reason: "oversized feed data"
            }
        );
        Ok(())
    }
}

/// A verified offer, bound to the source and current version used by `check`.
pub struct Update {
    manifest: Manifest,
    previous_package: Option<PathBuf>,
    sources: Vec<Arc<dyn Source>>,
    preferred: usize,
    pub(crate) current: Version,
}

impl Update {
    pub fn version(&self) -> &Version {
        &self.manifest.version
    }

    /// Index of the mirror that supplied the verified manifest (primary is zero).
    pub fn source_index(&self) -> usize {
        self.preferred
    }

    pub(crate) fn mirrors(&self) -> impl Iterator<Item = (usize, &dyn Source)> {
        // Try the chosen mirror and still-untried sources before revisiting
        // any that timed out or did not serve a valid manifest.
        (self.preferred..self.sources.len())
            .chain(0..self.preferred)
            .map(|i| (i, self.sources[i].as_ref()))
    }

    pub fn notes(&self) -> &str {
        &self.manifest.notes
    }

    pub fn download(&self) -> Download {
        if let Some(delta) = self.delta() {
            Download::Delta { bytes: delta.bytes }
        } else {
            Download::Full {
                bytes: self.full().bytes,
            }
        }
    }

    pub(crate) fn full(&self) -> &Artifact {
        &self.manifest.full
    }

    pub(crate) fn delta(&self) -> Option<&Artifact> {
        if self.manifest.delta_base == Base::Package && self.previous_package.is_none() {
            return None;
        }
        self.manifest
            .deltas
            .get(&self.current)
            .filter(|d| cfg!(feature = "delta") && d.bytes < self.full().bytes)
    }

    #[cfg(feature = "delta")]
    pub(crate) fn package_base(&self) -> Option<&std::path::Path> {
        self.previous_package
            .as_deref()
            .filter(|_| self.manifest.delta_base == Base::Package)
    }

    pub(crate) fn member(&self) -> Option<&str> {
        self.manifest.member.as_deref()
    }

    pub(crate) fn expected_executable(&self) -> &str {
        self.manifest
            .executable_sha256
            .as_deref()
            .unwrap_or(&self.full().sha256)
    }
}

pub(crate) fn valid_relative(path: &str) -> bool {
    path.len() <= 4096
        && !path.contains(['\\', ':', '<', '>', '"', '|', '?', '*'])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| {
            if part.is_empty() || part.ends_with([' ', '.']) {
                return false;
            }
            // Bundle paths must be portable, including on Windows device namespaces.
            let stem = part
                .split('.')
                .next()
                .unwrap()
                .trim_end()
                .to_ascii_uppercase();
            !matches!(
                stem.as_str(),
                "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
            ) && !["COM", "LPT"].into_iter().any(|prefix| {
                stem.strip_prefix(prefix)
                    .is_some_and(|s| s.chars().count() == 1 && "0123456789¹²³".contains(s))
            })
        })
}
