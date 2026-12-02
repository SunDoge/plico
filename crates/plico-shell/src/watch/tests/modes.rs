use super::*;
use crate::watch::{
    coarse::Coarse,
    hints::Pending,
    mode::{Backend, backend},
    paths::Grant,
    snapshot::Scanner,
};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn only_an_unsupported_backend_may_fall_back_to_polling() {
    let interval = Duration::from_millis(10);
    assert_eq!(
        backend(WatchMode::Poll(Duration::ZERO), || -> Result<(), _> {
            panic!("opened native backend")
        }),
        Ok(Backend::Poll(Duration::from_secs(1)))
    );
    assert_eq!(
        backend(WatchMode::NativeOrPoll(interval), || Ok(4)),
        Ok(Backend::Native(4))
    );
    for mode in [
        WatchMode::HintsOnly,
        WatchMode::Native,
        WatchMode::NativeOrPoll(Duration::ZERO),
    ] {
        assert_eq!(
            backend(mode, || Err::<(), _>(WatchError::Unsupported)),
            Err(WatchError::Unsupported)
        );
    }
    assert_eq!(
        backend(WatchMode::NativeOrPoll(interval), || Err::<(), _>(
            WatchError::Unsupported
        )),
        Ok(Backend::Poll(interval))
    );
    assert_eq!(
        backend(WatchMode::NativeOrPoll(interval), || Err::<(), _>(
            WatchError::Denied
        )),
        Err(WatchError::Denied)
    );
}

#[test]
fn forced_poll_detects_recursive_changes_and_close_interrupts_wait() {
    let storage = tempfile::tempdir().unwrap();
    let dir = storage.path();
    fs::create_dir(dir.join("sub")).unwrap();
    let service = Service::new(options(root(dir, true))).unwrap();
    let mut slow = service
        .watch_with_mode(
            1,
            request(".", true),
            WatchMode::Poll(Duration::from_secs(300)),
        )
        .unwrap();
    let poll = service
        .watch_with_mode(
            2,
            request(".", true),
            WatchMode::Poll(Duration::from_millis(10)),
        )
        .unwrap();
    fs::write(dir.join("sub/a"), "hello").unwrap();
    assert_eq!(
        receive(&poll).unwrap(),
        [change("sub/a", Operation::Create, false)]
    );
    let start = Instant::now();
    slow.close();
    slow.close();
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(slow.next().is_none());
    fs::rename(dir.join("sub/a"), dir.join("sub/b")).unwrap();
    assert_eq!(
        receive(&poll).unwrap(),
        [change("sub/b", Operation::Rename("sub/a".into()), false)]
    );
    fs::write(dir.join("sub/b"), "modified").unwrap();
    assert_eq!(
        receive(&poll).unwrap(),
        [change("sub/b", Operation::Write, false)]
    );
    fs::remove_file(dir.join("sub/b")).unwrap();
    assert_eq!(
        receive(&poll).unwrap(),
        [change("sub/b", Operation::Remove, false)]
    );
}

#[test]
fn hints_bound_directories_and_report_only_covering_paths() {
    let storage = tempfile::tempdir().unwrap();
    let dir = storage.path();
    for sub in ["a/b", "ignored/nested", "x"] {
        fs::create_dir_all(dir.join(sub)).unwrap();
    }
    for i in 0..30 {
        fs::write(dir.join("a/b").join(i.to_string()), "x").unwrap();
    }
    let files_visited = Arc::new(AtomicUsize::new(0));
    let visits = files_visited.clone();
    let mut spec = root(dir, true);
    spec.ignore = Some(Arc::new(move |key, is_dir| {
        if !is_dir {
            visits.fetch_add(1, Ordering::Relaxed);
        }
        key == "ignored"
    }));
    let mut opts = options(spec);
    opts.max_entries = 4;
    let service = Service::new(opts).unwrap();
    let mut watch = service
        .watch_with_mode(1, request(".", true), WatchMode::HintsOnly)
        .unwrap();
    fs::write(dir.join("ignored/nested/private"), "no").unwrap();
    fs::write(dir.join("a/b/3"), "yes").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change("a/b", Operation::Hint, true)]
    );
    assert_eq!(files_visited.load(Ordering::Relaxed), 0);
    fs::create_dir(dir.join("x/over")).unwrap();
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        assert_eq!(
            receive(&watch).unwrap(),
            [change("x", Operation::Hint, true)]
        );
    } else {
        assert_eq!(receive(&watch), Err(WatchError::Limit));
        assert!(watch.next().is_none());
    }
}

#[test]
fn dynamic_enrollment_file_scope_and_independent_precise_subscription() {
    let storage = tempfile::tempdir().unwrap();
    let dir = storage.path();
    fs::write(dir.join("file"), "0").unwrap();
    let service = Service::new(options(root(dir, true))).unwrap();
    let mut tree = service
        .watch_with_mode(1, request(".", true), WatchMode::HintsOnly)
        .unwrap();
    let mut file = service
        .watch_with_mode(2, request("file", false), WatchMode::HintsOnly)
        .unwrap();
    let precise = service.watch(3, request("file", false)).unwrap();
    fs::create_dir_all(dir.join("new/deeper")).unwrap();
    assert_eq!(
        receive(&tree).unwrap(),
        [change(".", Operation::Hint, true)]
    );
    fs::write(dir.join("new/deeper/name"), "x").unwrap();
    assert_eq!(
        receive(&tree).unwrap(),
        [change("new/deeper", Operation::Hint, true)]
    );
    assert!(matches!(file.try_recv(), Err(TryRecvError::Empty)));
    fs::write(dir.join("file"), "1").unwrap();
    assert_eq!(
        receive(&file).unwrap(),
        [change(".", Operation::Hint, false)]
    );
    assert_eq!(
        receive(&precise).unwrap(),
        [change(".", Operation::Write, false)]
    );
    file.close();
    tree.close();
    fs::remove_file(dir.join("file")).unwrap();
    assert_eq!(
        receive(&precise).unwrap(),
        [change(".", Operation::Remove, false)]
    );
}

#[test]
fn lost_notices_reenroll_and_root_hint_covers_descendants() {
    let storage = tempfile::tempdir().unwrap();
    let dir = storage.path();
    fs::create_dir_all(dir.join("a/b")).unwrap();
    let target = Grant::new(root(dir, true))
        .unwrap()
        .target(&request(".", true))
        .unwrap();
    let mut scanner = Scanner::new(target, notify::NullWatcher, 32);
    let mut coarse = Coarse::new(32, false);
    coarse.enroll(&mut scanner).unwrap();
    let pending = Mutex::new(Pending {
        full: true,
        ..Default::default()
    });
    fs::create_dir(dir.join("a/b/new")).unwrap();
    assert_eq!(
        coarse.update(&mut scanner, &pending).unwrap(),
        (vec![change(".", Operation::Hint, true)], false)
    );
    assert!(scanner.enrolled.contains_key(&dir.join("a/b/new")));
    for key in ["a/b/new/file", "a/b/x", "a/another"] {
        pending.lock().unwrap().paths.insert(key.into(), false);
    }
    assert_eq!(
        coarse.update(&mut scanner, &pending).unwrap(),
        (vec![change("a", Operation::Hint, true)], false)
    );
}

#[cfg(unix)]
#[test]
fn hints_never_follow_a_replaced_directory_and_finish_on_root_loss() {
    use std::os::unix::fs::symlink;
    let holder = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    let dir = holder.path().join("work");
    fs::create_dir_all(dir.join("child")).unwrap();
    let mut opts = options(root(&dir, true));
    opts.allow = Some(Arc::new(|client, _| client == 1));
    let service = Service::new(opts).unwrap();
    for mode in [WatchMode::HintsOnly, WatchMode::Poll(Duration::ZERO)] {
        assert_eq!(
            service.watch_with_mode(2, request(".", true), mode).err(),
            Some(WatchError::Denied)
        );
    }
    let mut watch = service
        .watch_with_mode(1, request(".", true), WatchMode::HintsOnly)
        .unwrap();
    fs::rename(dir.join("child"), external.path().join("old")).unwrap();
    symlink(external.path(), dir.join("child")).unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Hint, true)]
    );
    fs::write(external.path().join("old/private"), "hidden").unwrap();
    fs::write(external.path().join("other"), "hidden").unwrap();
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(watch.try_recv(), Err(TryRecvError::Empty));
    fs::rename(&dir, holder.path().join("gone")).unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Remove, true)]
    );
    assert!(watch.next().is_none());
}

#[test]
fn a_native_subtree_tracks_one_root_and_filters_ancestors() {
    let storage = tempfile::tempdir().unwrap();
    let mut spec = root(storage.path(), true);
    spec.ignore = Some(Arc::new(|key, _| key == "a/ignored"));
    let target = Grant::new(spec)
        .unwrap()
        .target(&request(".", true))
        .unwrap();
    let mut scanner = Scanner::new(target, notify::NullWatcher, 1);
    let mut coarse = Coarse::new(1, true);
    coarse.enroll(&mut scanner).unwrap();
    let pending = Mutex::new(Pending::default());
    for path in ["a/ignored/sub/secret", "a/public/x", "a/public/sub/y"] {
        pending.lock().unwrap().paths.insert(path.into(), false);
    }
    assert_eq!(
        coarse.update(&mut scanner, &pending).unwrap(),
        (vec![change("a/public", Operation::Hint, true)], false)
    );
    assert_eq!(scanner.enrolled.len(), 1);
}
