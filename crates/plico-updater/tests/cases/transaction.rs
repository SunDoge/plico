use super::*;

#[test]
fn guard_runs_after_verification_and_can_veto_without_touching_the_app() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let staged = offer.stage(&target).unwrap();
    assert!(matches!(offer.stage(&target), Err(Error::Busy)));
    let installed = staged.install(|| {
        assert_eq!(fs::read(tmp.path().join("notes.exe"))?, OLD);
        Err(io::Error::other("host still busy"))
    });
    assert!(matches!(installed, Err(Error::BeforeInstall { .. })));
    assert!(target.pending().unwrap().is_none());
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), OLD);
    drop(offer.stage(&target).unwrap());
    assert!(target.pending().unwrap().is_none());
}

#[test]
fn pending_survives_process_handoff_and_rejects_stale_handles() {
    let tmp = tempfile::tempdir().unwrap();
    let exe = tmp.path().join("notes.exe");
    let target = installation(tmp.path(), OLD);
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let stale = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    assert_eq!(fs::read(&exe).unwrap(), NEW);
    assert!(matches!(offer.stage(&target), Err(Error::Pending)));
    let next = Installation::executable(&exe).unwrap();
    let receipt = next.pending().unwrap().unwrap();
    assert_eq!(receipt.previous_version(), &Version::new(1, 0, 0));
    assert_eq!(receipt.version(), &Version::new(1, 1, 0));
    receipt.rollback().unwrap();
    assert_eq!(fs::read(&exe).unwrap(), OLD);
    assert!(matches!(stale.confirm(), Err(Error::Changed)));
    assert!(target.pending().unwrap().is_none());
    offer
        .stage(&target)
        .unwrap()
        .install(|| Ok(()))
        .unwrap()
        .confirm()
        .unwrap();
    assert!(target.pending().unwrap().is_none());
    assert_eq!(fs::read(&exe).unwrap(), NEW);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(exe.metadata().unwrap().permissions().mode() & 0o777, 0o750);
    }
}

#[test]
fn changed_installation_and_backup_are_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let path = tmp.path().join("notes.exe");
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let staged = offer.stage(&target).unwrap();
    fs::write(&path, b"external reinstall").unwrap();
    assert!(matches!(staged.install(|| Ok(())), Err(Error::Changed)));
    assert_eq!(fs::read(&path).unwrap(), b"external reinstall");
    let installed = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    fs::write(
        tmp.path().join(".notes.exe.plico-update/previous"),
        b"other",
    )
    .unwrap();
    assert!(matches!(installed.rollback(), Err(Error::Changed)));
    assert_eq!(fs::read(&path).unwrap(), NEW);
}

#[test]
fn refuse_an_edited_candidate_or_an_unrecognized_backup() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let state = tmp.path().join(".notes.exe.plico-update");
    let staged = offer.stage(&target).unwrap();
    let candidate = fs::read_dir(&state)
        .unwrap()
        .map(|entry| entry.unwrap().path().join("candidate"))
        .find(|file| file.is_file())
        .unwrap();
    fs::write(candidate, b"unexpected replacement").unwrap();
    assert!(matches!(
        staged.install(|| Ok(())),
        Err(Error::Integrity { .. })
    ));
    let staged = offer.stage(&target).unwrap();
    let backup = state.join("previous");
    fs::write(&backup, b"do not overwrite").unwrap();
    assert!(matches!(staged.install(|| Ok(())), Err(Error::Changed)));
    assert!(matches!(target.pending(), Err(Error::Changed)));
    assert_eq!(fs::read(&backup).unwrap(), b"do not overwrite");
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), OLD);
}

#[test]
fn interrupted_activation_discards_only_the_journaled_candidate() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let install = || offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    let exe = tmp.path().join("notes.exe");
    let state = tmp.path().join(".notes.exe.plico-update");
    let slot = state.join("previous");
    let journal = state.join("transaction.json");
    for candidate_in_slot in [false, true] {
        let _installed = install();
        // The publisher has persisted the receipt, but the app is still old.
        fs::write(&exe, OLD).unwrap();
        if candidate_in_slot {
            fs::write(&slot, NEW).unwrap();
        } else {
            fs::remove_file(&slot).unwrap();
        }
        assert!(target.pending().unwrap().is_none());
        assert_eq!(fs::read(&exe).unwrap(), OLD);
        assert!(!journal.exists() && !slot.exists());
    }
}

#[cfg(windows)]
#[test]
fn recover_interrupted_windows_renames() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let exe = tmp.path().join("notes.exe");
    let state = tmp.path().join(".notes.exe.plico-update");
    let slot = state.join("previous");
    let displaced = state.join("displaced");
    for finished in [false, true] {
        let _installed = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
        fs::rename(&slot, &displaced).unwrap();
        if !finished {
            fs::rename(&exe, &slot).unwrap();
        }
        let pending = target.pending().unwrap();
        assert_eq!(pending.is_some(), finished);
        if let Some(installed) = pending {
            installed.rollback().unwrap();
        }
        assert_eq!(fs::read(&exe).unwrap(), OLD);
        assert!(!displaced.exists() && !slot.exists());
    }
}

#[cfg(windows)]
#[test]
fn update_and_restore_while_the_executable_is_in_use() {
    use std::{env, process::Command};
    const CHILD: &str = "PLICO_TEST_RUNNING_IMAGE";
    let binary = env::current_exe().unwrap();
    if let Ok(role) = env::var(CHILD) {
        let target = Installation::executable(&binary).unwrap();
        if role == "previous" {
            // The host may still be alive when the new version confirms.
            let update = Feed::release().updater().check().unwrap().unwrap();
            let installed = update.stage(&target).unwrap().install(|| Ok(())).unwrap();
            drop(installed);
            target
                .begin_launch(NEXT)
                .unwrap()
                .unwrap()
                .confirm()
                .unwrap();
            assert!(target.begin_launch(NEXT).unwrap().is_none());
            assert_eq!(fs::read(&binary).unwrap(), NEW);
        } else {
            // A failed trial must restore the old program before exiting.
            assert!(matches!(
                target.begin_launch(NEXT),
                Err(Error::RolledBack { .. })
            ));
            assert_eq!(fs::read(&binary).unwrap(), OLD);
        }
        assert!(target.pending().unwrap().is_none());
        if binary
            .with_file_name(".notes.exe.plico-update")
            .join("previous")
            .exists()
        {
            let offer = Feed::release().updater().check().unwrap().unwrap();
            assert!(matches!(offer.stage(&target), Err(Error::Busy)));
        }
        return;
    }
    let bytes = fs::read(&binary).unwrap();
    for role in ["previous", "trial"] {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join("notes.exe");
        let target = if role == "previous" {
            installation(tmp.path(), &bytes)
        } else {
            let target = installation(tmp.path(), OLD);
            let update = Feed::signed(&manifest(&bytes))
                .file("notes", &bytes)
                .updater()
                .check()
                .unwrap()
                .unwrap();
            let _installed = update.stage(&target).unwrap().install(|| Ok(())).unwrap();
            drop(target.begin_launch(NEXT).unwrap().unwrap());
            target
        };
        let status = Command::new(&exe)
            .args([
                "--exact",
                "transaction::update_and_restore_while_the_executable_is_in_use",
            ])
            .env(CHILD, role)
            .status()
            .unwrap();
        assert!(status.success(), "child failed as {role}");
        assert!(target.pending().unwrap().is_none());
        assert!(!tmp.path().join(".notes.exe.plico-update/previous").exists());
        assert_eq!(
            fs::read(exe).unwrap(),
            if role == "previous" { NEW } else { OLD }
        );
    }
}

#[cfg(unix)]
#[test]
fn restart_runs_only_the_selected_executable_and_spawn_failure_rolls_back() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("notes.exe");
    let target = installation(tmp.path(), OLD);
    let bad = Feed::release().updater().check().unwrap().unwrap();
    let installed = bad.stage(&target).unwrap().install(|| Ok(())).unwrap();
    assert!(matches!(installed.restart(), Err(Error::Restart { .. })));
    assert_eq!(fs::read(&path).unwrap(), OLD);
    let script = b"#!/bin/sh\nexit 23\n";
    let ok = Feed::signed(&manifest(script))
        .file("notes", script)
        .updater()
        .check()
        .unwrap()
        .unwrap();
    let installed = ok.stage(&target).unwrap().install(|| Ok(())).unwrap();
    let status = installed.restart().unwrap().wait().unwrap();
    assert_eq!(status.code(), Some(23));
    target.pending().unwrap().unwrap().rollback().unwrap();
    assert_eq!(fs::read(&path).unwrap(), OLD);
}

#[cfg(unix)]
#[test]
fn refuse_symlinks_and_untrusted_bundle_entry_points() {
    use std::os::unix::fs::symlink;
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("original");
    fs::write(&file, OLD).unwrap();
    let link = tmp.path().join("link");
    symlink(&file, &link).unwrap();
    let offer = Feed::release().updater().check().unwrap().unwrap();
    assert!(
        offer
            .stage(&Installation::executable(&link).unwrap())
            .is_err()
    );
    assert!(Installation::bundle(tmp.path(), "../app").is_err());
    assert_eq!(fs::read(file).unwrap(), OLD);
}

#[test]
fn first_launch_distinguishes_a_crash_from_a_concurrent_startup() {
    const CHILD: &str = "PLICO_TEST_UPDATER_TRIAL";
    if let Some(path) = std::env::var_os(CHILD) {
        let target = Installation::executable(path).unwrap();
        let _trial = target.begin_launch(NEXT).unwrap().unwrap();
        assert!(matches!(target.begin_launch(NEXT), Err(Error::Busy)));
        // No destructors run, as for a startup crash.
        std::process::exit(71);
    }
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    assert!(target.begin_launch(CURRENT).unwrap().is_none());
    assert!(!tmp.path().join(".notes.exe.plico-update").exists());
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let _installed = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    assert!(target.begin_launch(CURRENT).unwrap().is_none());
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "transaction::first_launch_distinguishes_a_crash_from_a_concurrent_startup",
        ])
        .env(CHILD, tmp.path().join("notes.exe"))
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(71));
    let reopened = Installation::executable(tmp.path().join("notes.exe")).unwrap();
    assert!(matches!(
        reopened.begin_launch(NEXT),
        Err(Error::RolledBack { .. })
    ));
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), OLD);
    assert!(target.pending().unwrap().is_none());

    let _installed = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    target
        .begin_launch(NEXT)
        .unwrap()
        .unwrap()
        .confirm()
        .unwrap();
    assert!(target.begin_launch(NEXT).unwrap().is_none());
    assert_eq!(fs::read(tmp.path().join("notes.exe")).unwrap(), NEW);
}

#[test]
fn a_receipt_cannot_confirm_another_update_of_the_same_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let target = installation(tmp.path(), OLD);
    let offer = Feed::release().updater().check().unwrap().unwrap();
    let stale = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    target.pending().unwrap().unwrap().rollback().unwrap();
    let current = offer.stage(&target).unwrap().install(|| Ok(())).unwrap();
    assert!(matches!(stale.confirm(), Err(Error::Changed)));
    current.confirm().unwrap();
}
