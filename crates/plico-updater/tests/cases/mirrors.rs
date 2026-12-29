use super::*;

#[test]
fn never_mix_manifest_and_signature_and_keep_the_selected_source() {
    let mut primary = Feed::release();
    primary.files.remove(SIG);
    let fallback = Feed::release();
    let offer = primary
        .updater()
        .with_fallback(fallback.clone())
        .check()
        .unwrap()
        .unwrap();
    assert_eq!(offer.source_index(), 1);
    let tmp = tempfile::tempdir().unwrap();
    let _staged = offer.stage(&installation(tmp.path(), OLD)).unwrap();
    assert_eq!(primary.requested(), [MANIFEST, SIG]);
    assert_eq!(fallback.requested(), [MANIFEST, SIG, "notes"]);

    let only_signature = Feed::default().file(SIG, fallback.files.get(SIG).unwrap());
    assert!(
        primary
            .updater()
            .with_fallback(only_signature)
            .check()
            .is_err()
    );
}

#[test]
fn try_unvisited_mirrors_before_sources_that_failed_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let target = installation(dir.path(), OLD);
    for primary in [Feed::default(), Feed::release().file(SIG, b"invalid")] {
        let metadata = Feed::signed(&manifest(NEW));
        let assets = Feed::default().file("notes", NEW);
        let offer = primary
            .updater()
            .with_fallback(metadata.clone())
            .with_fallback(assets.clone())
            .check()
            .unwrap()
            .unwrap();
        assert_eq!(offer.source_index(), 1);
        let _staged = offer.stage(&target).unwrap();
        assert!(!primary.requested().iter().any(|name| name == "notes"));
        assert_eq!(metadata.requested(), [MANIFEST, SIG, "notes"]);
        assert_eq!(assets.requested(), ["notes"]);
    }
}

#[test]
fn invalid_signature_cannot_change_the_key_and_current_is_authoritative() {
    let primary = Feed::release().file(SIG, &[0; 64]);
    let fallback = Feed::release().file(SIG, &[1; 64]);
    assert!(matches!(
        primary.updater().with_fallback(fallback).check(),
        Err(Error::Signature)
    ));
    let mut release = manifest(NEW);
    release["version"] = json!(CURRENT);
    let fallback = Feed::release();
    assert!(
        Feed::signed(&release)
            .updater()
            .with_fallback(fallback.clone())
            .check()
            .unwrap()
            .is_none()
    );
    assert!(fallback.requested().is_empty());
}

#[test]
fn retry_asset_from_zero_against_the_original_signed_digest() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let bad = vec![b'!'; NEW.len()];
    let primary = Feed::release().file("notes", b"short");
    let stale = Feed::signed(&manifest(&bad)).file("notes", &bad);
    let fallback = Feed::default().file("notes", NEW);
    let offer = primary
        .updater()
        .with_fallback(stale.clone())
        .with_fallback(fallback.clone())
        .check()
        .unwrap()
        .unwrap();
    let mut starts = Vec::new();
    let staged = offer
        .stage_with_progress(&target, &mut |p| {
            if p.received == 0 {
                starts.push(p.source_index);
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(starts, [0, 1, 2]);
    assert_eq!(stale.requested(), ["notes"]);
    assert_eq!(fallback.requested(), ["notes"]);
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), OLD);
    staged.install(|| Ok(())).unwrap().confirm().unwrap();
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), NEW);
}

#[test]
fn bad_downloads_or_cancellation_never_reach_installation() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    for bytes in [vec![0; NEW.len()], vec![0; NEW.len() + 1], vec![]] {
        let update = Feed::release()
            .file("notes", &bytes)
            .updater()
            .check()
            .unwrap()
            .unwrap();
        assert!(matches!(
            update.stage(&target),
            Err(Error::Integrity { .. })
        ));
    }
    let mirror = Feed::release();
    let update = Feed::release()
        .updater()
        .with_fallback(mirror.clone())
        .check()
        .unwrap()
        .unwrap();
    let result = update.stage_with_progress(&target, &mut |p| {
        if p.received > 0 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(mirror.requested().is_empty());
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), OLD);
    assert!(target.pending().unwrap().is_none());
}

#[test]
fn recover_midstream_without_resuming_from_another_mirror() {
    struct Dropout;
    impl Read for Dropout {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::ConnectionReset.into())
        }
    }
    struct Unreliable(Feed);
    impl Source for Unreliable {
        fn open(&self, name: &str) -> io::Result<Box<dyn Read>> {
            if name == "notes" {
                return Ok(Box::new(Cursor::new(&NEW[..4]).chain(Dropout)));
            }
            self.0.open(name)
        }
    }
    let primary = Unreliable(Feed::release());
    let update = Updater::new(
        APP,
        CURRENT,
        TARGET,
        signing_key().public_key().as_ref().try_into().unwrap(),
        primary,
    )
    .unwrap()
    .with_fallback(Feed::default().file("notes", NEW))
    .check()
    .unwrap()
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let target = installation(dir.path(), OLD);
    let mut events = Vec::new();
    let staged = update
        .stage_with_progress(&target, &mut |p| {
            events.push((p.source_index, p.received));
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(events, [(0, 0), (0, 4), (1, 0), (1, NEW.len() as u64)]);
    drop(staged);
    assert_eq!(fs::read(dir.path().join("notes.exe")).unwrap(), OLD);
}

#[test]
fn no_valid_feed_means_no_download_even_if_the_mirror_has_an_asset() {
    let first = Feed::release().file(SIG, b"bad");
    let next = Feed::default().file("notes", NEW);
    assert!(first.updater().with_fallback(next.clone()).check().is_err());
    assert_eq!(next.requested(), [MANIFEST]);
}
