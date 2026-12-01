mod modes;
mod scan;
use super::*;
use std::fs;
use std::path::Path;
use std::sync::mpsc::TryRecvError;
use std::time::Instant;

fn root(path: &Path, recursive: bool) -> Root {
    Root {
        path: path.to_owned(),
        recursive,
        ignore: None,
    }
}
fn options(root: Root) -> Options {
    Options {
        roots: HashMap::from([("work".into(), root)]),
        ..Default::default()
    }
}
fn request(path: &str, recursive: bool) -> Request {
    Request {
        root: "work".into(),
        path: path.into(),
        recursive,
        debounce: None,
    }
}
fn receive(sub: &Subscription) -> Result<Vec<Change>, WatchError> {
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match sub.try_recv() {
            Ok(batch) => return batch,
            Err(TryRecvError::Disconnected) => panic!("early end of watch"),
            Err(_) => {
                assert!(Instant::now() < until, "missing filesystem event");
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}
fn change(path: &str, operation: Operation, is_dir: bool) -> Change {
    Change {
        path: path.into(),
        operation,
        is_dir,
    }
}

#[test]
fn validates_aliases_paths_recursion_and_independent_quotas() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::create_dir(dir.join("sub")).unwrap();
    fs::write(dir.join("note"), "1").unwrap();
    let mut opts = options(root(dir, false));
    opts.per_client = 1;
    opts.total = 2;
    opts.allow = Some(Arc::new(|client, request| {
        client != 7 && request.path != "secret"
    }));
    let service = Service::new(opts).unwrap();
    for bad in ["..", "/abs", "a/..", "a/./b", "a//b", "a/", "a\\b", "sub"] {
        assert_eq!(
            service.watch(1, request(bad, false)).err(),
            Some(WatchError::Denied),
            "{bad}"
        );
    }
    assert_eq!(
        service.watch(7, request(".", false)).err(),
        Some(WatchError::Denied)
    );
    assert_eq!(
        service.watch(1, request("note", true)).err(),
        Some(WatchError::Denied)
    );
    assert_eq!(
        service.watch(1, request("missing", false)).err(),
        Some(WatchError::NotFound)
    );
    assert_eq!(
        service
            .watch(
                1,
                Request {
                    root: "other".into(),
                    ..request(".", false)
                }
            )
            .err(),
        Some(WatchError::Denied)
    );
    assert_eq!(
        service
            .watch(
                1,
                Request {
                    debounce: Some(Duration::from_secs(61)),
                    ..request(".", false)
                }
            )
            .err(),
        Some(WatchError::Limit)
    );
    let mut first = service.watch(1, request("", false)).unwrap();
    assert_eq!(
        service.watch(1, request(".", false)).err(),
        Some(WatchError::Limit)
    );
    let second = service.watch(2, request("note", false)).unwrap();
    assert_eq!(
        service.watch(3, request(".", false)).err(),
        Some(WatchError::Limit)
    );
    first.close();
    first.close();
    assert!(first.next().is_none());
    let _third = service.watch(3, request(".", false)).unwrap();
    drop(second);
}

#[test]
fn filters_configured_root_relative_paths_and_coalesces_recursive_changes() {
    let temp = tempfile::tempdir().unwrap();
    let sub = temp.path().join("docs");
    fs::create_dir_all(sub.join("one/deep")).unwrap();
    fs::create_dir(sub.join("ignored")).unwrap();
    let mut spec = root(temp.path(), true);
    spec.ignore = Some(Arc::new(|path, dir| dir && path == "docs/ignored"));
    let service = Service::new(options(spec)).unwrap();
    let watch = service.watch(12, request("docs", true)).unwrap();
    fs::write(sub.join("ignored/private"), "unused").unwrap();
    fs::write(sub.join("temp"), "unused").unwrap();
    fs::remove_file(sub.join("temp")).unwrap();
    fs::write(sub.join("one/deep/file"), "first").unwrap();
    fs::write(sub.join("one/deep/file"), "second").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change("one/deep/file", Operation::Create, false)]
    );
    fs::rename(sub.join("one"), sub.join("two")).unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change("two", Operation::Rename("one".into()), true)]
    );
    fs::write(sub.join("two/deep/file"), "after move").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change("two/deep/file", Operation::Write, false)]
    );
}

#[test]
fn file_watch_survives_atomic_save_removal_and_recreation() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("note");
    fs::write(&path, "a").unwrap();
    let service = Service::new(options(root(&path, false))).unwrap();
    let watch = service.watch(1, request(".", false)).unwrap();
    let replacement = temp.path().join("tmp");
    fs::write(&replacement, "b").unwrap();
    fs::rename(&replacement, &path).unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Write, false)]
    );
    fs::remove_file(&path).unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Remove, false)]
    );
    fs::write(&path, "restored").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Create, false)]
    );
}

#[test]
fn directory_replacement_closes_stream_and_cannot_reopen_pinned_grant() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("data");
    fs::create_dir(&path).unwrap();
    let service = Service::new(options(root(&path, true))).unwrap();
    let mut watch = service.watch(1, request(".", true)).unwrap();
    fs::rename(&path, temp.path().join("old")).unwrap();
    fs::create_dir(&path).unwrap();
    fs::write(path.join("private"), "replacement").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Remove, true)]
    );
    assert!(watch.next().is_none());
    assert_eq!(
        service.watch(1, request(".", false)).err(),
        Some(WatchError::Io)
    );
}

#[test]
fn dynamic_roots_are_per_client_and_quota_is_released_after_limit() {
    let temp = tempfile::tempdir().unwrap();
    let spec = root(temp.path(), true);
    let service = Service::new(Options {
        resolve: Some(Arc::new(move |client, alias| {
            (client == 1 && alias == "work").then(|| spec.clone())
        })),
        per_client: 1,
        max_entries: 1,
        ..Default::default()
    })
    .unwrap();
    assert_eq!(
        service.watch(2, request(".", false)).err(),
        Some(WatchError::Denied)
    );
    let mut watch = service.watch(1, request(".", false)).unwrap();
    fs::write(temp.path().join("over-limit"), "x").unwrap();
    assert_eq!(receive(&watch), Err(WatchError::Limit));
    assert!(watch.next().is_none());
    assert_eq!(
        service.watch(1, request(".", false)).err(),
        Some(WatchError::Limit)
    );
    fs::remove_file(temp.path().join("over-limit")).unwrap();
    assert!(service.watch(1, request(".", false)).is_ok());
}

#[cfg(unix)]
#[test]
fn symlinks_do_not_traverse_another_root_and_invalid_utf8_is_explicit() {
    use std::os::unix::{ffi::OsStringExt, fs::symlink};
    let temp = tempfile::tempdir().unwrap();
    let external = tempfile::tempdir().unwrap();
    symlink(external.path(), temp.path().join("escape")).unwrap();
    fs::write(external.path().join("secret"), "secret").unwrap();
    let service = Service::new(options(root(temp.path(), true))).unwrap();
    assert_eq!(
        service.watch(1, request("escape", true)).err(),
        Some(WatchError::Denied)
    );
    assert_eq!(
        service.watch(1, request("escape/secret", false)).err(),
        Some(WatchError::Denied)
    );
    let watch = service.watch(1, request(".", true)).unwrap();
    fs::write(external.path().join("new"), "private").unwrap();
    fs::write(temp.path().join("ok"), "public").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change("ok", Operation::Create, false)]
    );
    fs::write(
        temp.path().join(std::ffi::OsString::from_vec(vec![255])),
        "bad",
    )
    .unwrap();
    assert_eq!(receive(&watch), Err(WatchError::PathEncoding));
}

#[cfg(target_os = "linux")]
#[test]
fn a_native_write_with_the_original_size_and_timestamp_is_still_a_write() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("note");
    fs::write(&path, "a").unwrap();
    let original = fs::metadata(&path).unwrap().modified().unwrap();
    let service = Service::new(options(root(&path, false))).unwrap();
    let watch = service.watch(1, request(".", false)).unwrap();
    fs::write(&path, "b").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(original)
        .unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change(".", Operation::Write, false)]
    );
}

#[test]
fn closing_discards_backlogged_changes_and_releases_the_slot() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("root");
    fs::create_dir(&dir).unwrap();
    let service = Service::new(Options {
        per_client: 1,
        ..options(root(&dir, false))
    })
    .unwrap();
    let mut subscription = service.watch(1, request(".", false)).unwrap();
    // Separate quiet periods let the bounded output queue fill before close.
    for name in ["a", "b", "c"] {
        fs::write(dir.join(name), "content").unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    let (done, closed) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        subscription.close();
        done.send(()).unwrap();
    });
    closed.recv_timeout(Duration::from_secs(3)).unwrap();
    let next = service.watch(1, request(".", false)).unwrap();
    fs::write(dir.join("after"), "new").unwrap();
    assert_eq!(
        receive(&next).unwrap(),
        [change("after", Operation::Create, false)]
    );
}

#[test]
fn a_shallow_subscription_reports_directory_entries_only() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("old")).unwrap();
    let service = Service::new(options(root(temp.path(), true))).unwrap();
    let watch = service.watch(1, request(".", false)).unwrap();
    fs::write(temp.path().join("old/invisible"), "contents").unwrap();
    fs::create_dir(temp.path().join("new")).unwrap();
    fs::write(temp.path().join("new/invisible"), "contents").unwrap();
    assert_eq!(
        receive(&watch).unwrap(),
        [change("new", Operation::Create, true)]
    );
}
