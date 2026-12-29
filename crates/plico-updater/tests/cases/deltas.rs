use super::*;

fn fixture(patch: &[u8]) -> (Vec<u8>, Vec<u8>, Value) {
    let original: String = (0..1000).map(|i| format!("record:{i:04}\n")).collect();
    let expected = original
        .replace("record:0042", "record:changed")
        .into_bytes();
    let mut value = manifest(&expected);
    value["deltas"] = json!({CURRENT:asset("update.avdelta", patch)});
    (original.into_bytes(), expected, value)
}

#[test]
fn restore_both_anvix_codecs_via_a_download_mirror() {
    for patch in [
        include_bytes!("../fixtures/zstd.avdelta").as_slice(),
        include_bytes!("../fixtures/bsdiff.avdelta").as_slice(),
    ] {
        let (old, new, value) = fixture(patch);
        let primary = Feed::signed(&value);
        let mirror = Feed::default().file("update.avdelta", patch);
        let update = primary
            .updater()
            .with_fallback(mirror.clone())
            .check()
            .unwrap()
            .unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let target = installation(tmp.path(), &old);
        let staged = update.stage(&target).unwrap();
        assert_eq!(
            staged.download(),
            Download::Delta {
                bytes: patch.len() as u64
            }
        );
        assert_eq!(mirror.requested(), ["update.avdelta"]);
        assert_eq!(primary.requested(), [MANIFEST, SIG, "update.avdelta"]);
        let installed = staged.install(|| Ok(())).unwrap();
        assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), new);
        installed.rollback().unwrap();
        assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), old);
    }
}

#[test]
fn an_unavailable_patch_or_modified_base_falls_back_to_full() {
    let patch = include_bytes!("../fixtures/zstd.avdelta");
    let (_, new, value) = fixture(patch);
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let feed = Feed::signed(&value).file("notes", &new);
    for feed in [feed.clone(), feed.file("update.avdelta", patch)] {
        let update = feed.updater().check().unwrap().unwrap();
        let mut transfers = vec![];
        let staged = update
            .stage_with_progress(&target, &mut |p| {
                if p.received == 0 {
                    transfers.push(p.download);
                }
                ControlFlow::Continue(())
            })
            .unwrap();
        let full = Download::Full {
            bytes: new.len() as u64,
        };
        assert_eq!(transfers, [update.download(), full]);
        assert_eq!(staged.download(), full);
        staged.install(|| Ok(())).unwrap().rollback().unwrap();
    }
}

#[test]
fn try_all_patch_mirrors_before_starting_a_full_transfer() {
    let patch = include_bytes!("../fixtures/zstd.avdelta");
    let (old, new, value) = fixture(patch);
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), &old);
    let primary = Feed::signed(&value);
    let fallback = Feed::default().file("notes", &new);
    let update = primary
        .updater()
        .with_fallback(fallback.clone())
        .check()
        .unwrap()
        .unwrap();
    let mut attempts = Vec::new();
    let staged = update
        .stage_with_progress(&target, &mut |p| {
            if p.received == 0 {
                attempts.push((p.source_index, p.download));
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    let full = Download::Full {
        bytes: new.len() as u64,
    };
    let delta = Download::Delta {
        bytes: patch.len() as u64,
    };
    assert_eq!(attempts, [(0, delta), (1, delta), (0, full), (1, full)]);
    assert_eq!(staged.download(), full);
    assert_eq!(fallback.requested(), ["update.avdelta", "notes"]);
    staged.install(|| Ok(())).unwrap().confirm().unwrap();
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), new);
}

#[test]
fn cancellation_or_mismatched_signed_hash_does_not_request_a_full_copy() {
    let patch = include_bytes!("../fixtures/zstd.avdelta");
    let (old, new, value) = fixture(patch);
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), &old);
    let feed = Feed::signed(&value)
        .file("notes", &new)
        .file("update.avdelta", &vec![0; patch.len()]);
    let offer = feed.updater().check().unwrap().unwrap();
    assert!(matches!(offer.stage(&target), Err(Error::Integrity { .. })));
    assert!(matches!(
        offer.stage_with_progress(&target, &mut |_| ControlFlow::Break(())),
        Err(Error::Cancelled)
    ));
    assert_eq!(feed.requested(), [MANIFEST, SIG, "update.avdelta"]);
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), old);
}

#[test]
fn package_mode_requires_the_original_bytes_and_checks_reconstruction() {
    let patch = include_bytes!("../fixtures/zstd.avdelta");
    let (old, new, mut value) = fixture(patch);
    value["delta_base"] = json!("package");
    let feed = Feed::signed(&value).file("update.avdelta", patch);
    assert!(matches!(
        feed.updater().check().unwrap().unwrap().download(),
        Download::Full { .. }
    ));
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let previous = tmp.path().join("original");
    fs::write(&previous, &old).unwrap();
    let offer = feed
        .updater()
        .with_previous_package(previous)
        .check()
        .unwrap()
        .unwrap();
    let staged = offer.stage(&target).unwrap();
    assert!(matches!(staged.download(), Download::Delta { .. }));
    staged.install(|| Ok(())).unwrap().confirm().unwrap();
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), new);
}
