#[cfg(feature = "delta")]
use plico_updater::Download;
use plico_updater::{Error, Installation, SIGNATURE_CONTEXT, Source, Updater, Version};
use ring::{
    digest::{SHA256, digest},
    signature::{Ed25519KeyPair, KeyPair},
};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{self, Cursor, Read},
    ops::ControlFlow,
    path::Path,
    sync::{Arc, Mutex},
};

#[cfg(feature = "archives")]
#[path = "cases/archives.rs"]
mod archives;
#[cfg(feature = "delta")]
#[path = "cases/deltas.rs"]
mod deltas;
#[path = "cases/mirrors.rs"]
mod mirrors;
#[cfg(all(feature = "delta", feature = "archives"))]
#[path = "cases/portable.rs"]
mod portable;
#[path = "cases/transaction.rs"]
mod transaction;

const APP: &str = "org.example.notes";
const TARGET: &str = "linux-x86_64";
const CURRENT: &str = "1.0.0";
const NEXT: &str = "1.1.0";
const MANIFEST: &str = "update-linux-x86_64.json";
const SIG: &str = "update-linux-x86_64.json.sig";
const OLD: &[u8] = b"installed application";
const NEW: &[u8] = b"verified new application";

fn signing_key() -> Ed25519KeyPair {
    // Synthetic test releases only. The SDK never needs a signing key.
    Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap()
}

fn signature(bytes: &[u8]) -> Vec<u8> {
    signing_key()
        .sign(&[SIGNATURE_CONTEXT, bytes].concat())
        .as_ref()
        .to_vec()
}

fn sha(bytes: &[u8]) -> String {
    hex::encode(digest(&SHA256, bytes))
}

fn asset(name: &str, bytes: &[u8]) -> Value {
    json!({"name":name, "bytes":bytes.len(), "sha256":sha(bytes)})
}

fn manifest(bytes: &[u8]) -> Value {
    json!({"schema":1,"app":APP,"target":TARGET,"version":NEXT,"notes":"Improved search",
        "full":asset("notes",bytes)})
}

#[derive(Clone, Default)]
struct Feed {
    files: HashMap<String, Vec<u8>>,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Feed {
    fn signed(value: &Value) -> Self {
        Self::signed_for(TARGET, value)
    }

    fn signed_for(target: &str, value: &Value) -> Self {
        let bytes = serde_json::to_vec(value).unwrap();
        let name = format!("update-{target}.json");
        Self::default()
            .file(&name, &bytes)
            .file(&format!("{name}.sig"), &signature(&bytes))
    }

    fn release() -> Self {
        Self::signed(&manifest(NEW)).file("notes", NEW)
    }

    fn file(mut self, name: &str, data: &[u8]) -> Self {
        self.files.insert(name.to_owned(), data.to_vec());
        self
    }

    fn updater(&self) -> Updater {
        Updater::new(
            APP,
            CURRENT,
            TARGET,
            signing_key().public_key().as_ref().try_into().unwrap(),
            self.clone(),
        )
        .unwrap()
    }

    fn requested(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Source for Feed {
    fn open(&self, name: &str) -> io::Result<Box<dyn Read>> {
        self.requests.lock().unwrap().push(name.to_owned());
        let bytes = self.files.get(name).ok_or(io::ErrorKind::NotFound)?;
        Ok(Box::new(Cursor::new(bytes.clone())))
    }
}

fn installation(dir: &Path, bytes: &[u8]) -> Installation {
    let exe = dir.join("notes.exe");
    fs::write(&exe, bytes).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o750)).unwrap();
    }
    Installation::executable(exe).unwrap()
}

#[test]
fn check_validates_the_signature_before_parsing_or_fetching() {
    let feed = Feed::release().file(MANIFEST, b"{");
    assert!(matches!(feed.updater().check(), Err(Error::Signature)));
    assert_eq!(feed.requested(), [MANIFEST, SIG]);
    let feed = Feed::release().file(MANIFEST, &vec![0; (1 << 20) + 1]);
    assert!(matches!(
        feed.updater().check(),
        Err(Error::Manifest { .. })
    ));
    assert_eq!(feed.requested(), [MANIFEST]);

    let mut release = manifest(NEW);
    for (field, value) in [
        ("app", json!("other")),
        ("target", json!("darwin-arm64")),
        ("schema", json!(2)),
        ("full", asset("../wrong", NEW)),
        ("full", asset("https://other.invalid/app", NEW)),
    ] {
        let old = release[field].take();
        release[field] = value;
        assert!(matches!(
            Feed::signed(&release).updater().check(),
            Err(Error::Manifest { .. })
        ));
        release[field] = old;
    }
    assert!(matches!(
        Feed::release().updater().max_download_bytes(1).check(),
        Err(Error::Manifest { .. })
    ));
}

#[test]
fn check_respects_semver_precedence_and_release_policy() {
    let mut release = manifest(NEW);
    for version in ["0.9.0", "1.0.0", "1.0.0+repack", "2.0.0-beta.3"] {
        release["version"] = json!(version);
        assert!(Feed::signed(&release).updater().check().unwrap().is_none());
    }
    let offer = Feed::signed(&release)
        .updater()
        .allow_prereleases(true)
        .check()
        .unwrap()
        .unwrap();
    assert_eq!(offer.version().to_string(), "2.0.0-beta.3");
    assert_eq!(offer.notes(), "Improved search");
}

#[cfg(feature = "https")]
#[test]
fn https_requires_an_explicit_directory_and_rejects_path_injection() {
    use plico_updater::Https;
    for url in [
        "http://example.org/",
        "https://example.org/a",
        "https://user@example.org/",
        "file:///tmp/",
        "https://example.org/?token=secret",
    ] {
        assert!(Https::new(url).is_err());
    }
    assert!(Https::github("org/repo/subdir").is_err());
    let source = Https::github("org/repo").unwrap();
    assert!(source.open("../index.html").is_err());
    assert!(source.open("https://example.org/").is_err());
}
