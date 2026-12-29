//! Optional local exercise for real Anvix artifacts. Never installs over or
//! launches either input. The test publisher signs a temporary, local feed.
use super::*;
use std::{env, path::PathBuf, time::Instant};

struct LocalRelease {
    metadata: Feed,
    archive: PathBuf,
    patch: PathBuf,
    truncate: bool,
}

impl Source for LocalRelease {
    fn open(&self, name: &str) -> io::Result<Box<dyn Read>> {
        for path in [&self.archive, &self.patch] {
            if path.file_name() == Some(name.as_ref()) {
                let input = fs::File::open(path)?;
                if self.truncate {
                    return Ok(Box::new(input.take(65_536)));
                }
                return Ok(Box::new(input));
            }
        }
        self.metadata.open(name)
    }
}

#[test]
#[ignore = "requires old and new portable executables, their Anvix delta, and the new release archive"]
fn portable_release_pair() {
    let file = |name| PathBuf::from(env::var_os(name).unwrap_or_else(|| panic!("missing {name}")));
    let old = file("OLD");
    let new = file("NEW");
    let patch = file("PATCH");
    let archive = file("ARCHIVE");
    let previous_package = env::var_os("OLD_PACKAGE").map(PathBuf::from);
    let member = env::var("MEMBER").unwrap();
    let app = env::var("APP_ID").unwrap_or_else(|_| APP.to_owned());
    let platform = env::var("RELEASE_TARGET").unwrap_or_else(|_| TARGET.to_owned());
    let from = env::var("BASE_VERSION").unwrap_or_else(|_| CURRENT.to_owned());
    let to = env::var("NEW_VERSION").unwrap_or_else(|_| NEXT.to_owned());
    let descriptor = |path: &Path| {
        asset(
            path.file_name().unwrap().to_str().unwrap(),
            &fs::read(path).unwrap(),
        )
    };
    let mut release = json!({
        "schema":1, "app":app, "target":platform, "version":to,
        "full":descriptor(&archive), "member":member,
        "executable_sha256":sha(&fs::read(&new).unwrap()),
    });
    let diff = descriptor(&patch);
    if previous_package.is_some() {
        release["delta_base"] = json!("package");
    }
    let tmp = tempfile::tempdir().unwrap();
    let exe = tmp.path().join("portable.exe");
    fs::copy(&old, &exe).unwrap();
    let target = Installation::executable(&exe).unwrap();
    for delta in [true, false] {
        if delta {
            release["deltas"] = json!({(from.clone()):diff});
        } else {
            release["deltas"] = json!({});
        }
        let source = |metadata, truncate| LocalRelease {
            metadata,
            archive: archive.clone(),
            patch: patch.clone(),
            truncate,
        };
        let start = Instant::now();
        let mut updater = Updater::new(
            &app,
            &from,
            &platform,
            signing_key().public_key().as_ref().try_into().unwrap(),
            source(Feed::signed_for(&platform, &release), true),
        )
        .unwrap()
        .with_fallback(source(Feed::default(), false));
        if let Some(base) = &previous_package {
            updater = updater.with_previous_package(base);
        }
        let offer = updater.check().unwrap().unwrap();
        let mut attempts = vec![];
        let staged = offer
            .stage_with_progress(&target, &mut |progress| {
                if progress.received == 0 {
                    attempts.push(progress.source_index);
                }
                ControlFlow::Continue(())
            })
            .unwrap();
        let download = staged.download();
        if download.bytes() > 65_536 {
            assert_eq!(attempts, [0, 1]);
        }
        assert_eq!(matches!(download, Download::Delta { .. }), delta);
        let elapsed = start.elapsed();
        assert_eq!(fs::read(&exe).unwrap(), fs::read(&old).unwrap());
        let installed = staged.install(|| Ok(())).unwrap();
        assert_eq!(installed.previous_version().to_string(), from);
        assert_eq!(installed.version().to_string(), to);
        assert_eq!(fs::read(&exe).unwrap(), fs::read(&new).unwrap());
        installed.rollback().unwrap();
        assert_eq!(fs::read(&exe).unwrap(), fs::read(&old).unwrap());
        assert!(target.pending().unwrap().is_none());
        eprintln!(
            "{platform} {from} → {to} sources {attempts:?}: {download:?} staged in {elapsed:?}, installation and rollback byte-identical"
        );
    }
}
