use super::*;
use crate::watch::{
    hints::Pending,
    paths::Grant,
    snapshot::{Scanner, changes},
};
use notify::{
    Event, EventKind, Watcher,
    event::{DataChange, Flag, ModifyKind},
};
use std::collections::{BTreeMap, HashSet};
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

fn make_scanner(spec: Root) -> Scanner {
    let target = Grant::new(spec)
        .unwrap()
        .target(&request(".", true))
        .unwrap();
    let native = notify::RecommendedWatcher::new(
        |_| {},
        notify::Config::default().with_follow_symlinks(false),
    )
    .unwrap();
    Scanner::new(target, native, 8192)
}

#[test]
fn lost_notices_and_hint_budget_trigger_whole_tree_reconciliation() {
    let temp = tempfile::tempdir().unwrap();
    let scope = temp.path();
    let mut pending = Pending::default();
    let write = |name| {
        Event::new(EventKind::Modify(ModifyKind::Data(DataChange::Any))).add_path(scope.join(name))
    };
    for _ in 0..10 {
        assert!(pending.notice(write("a"), scope, 2));
    }
    assert!(!pending.full);
    assert_eq!(pending.paths.len(), 1);
    assert!(pending.notice(
        Event::new(EventKind::Other).set_flag(Flag::Rescan),
        scope,
        2
    ));
    assert!(pending.full);
    assert!(
        pending.writes.contains("a"),
        "preserve a known write across backend overflow"
    );
    let mut limited = Pending::default();
    limited.notice(write("a"), scope, 2);
    limited.notice(write("b"), scope, 2);
    assert!(limited.full);
    assert!(limited.paths.is_empty() && limited.writes.is_empty());
    assert!(!limited.notice(
        Event::new(EventKind::Any).add_path(scope.with_extension("other")),
        scope,
        2
    ));
}

#[test]
fn overflow_delivers_previously_unreported_changes() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir_all(temp.path().join("nested")).unwrap();
    let mut scanner = make_scanner(root(temp.path(), true));
    let mut before = scanner.scan().unwrap();
    fs::write(temp.path().join("nested").join("new"), "missed").unwrap();
    let mut hints = Pending::default();
    hints.notice(
        Event::new(EventKind::Other).set_flag(Flag::Rescan),
        temp.path(),
        128,
    );
    let (events, closed) =
        crate::watch::stream::update(&mut scanner, &mut before, &Mutex::new(hints)).unwrap();
    assert!(!closed);
    assert_eq!(events, [change("nested/new", Operation::Create, false)]);
}

fn measure(directories: usize, files: usize, repeats: usize) {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    for d in 0..directories {
        let dir = base.join(format!("branch-{d}"));
        fs::create_dir(&dir).unwrap();
        for f in 0..files {
            fs::write(dir.join(format!("file-{f}")), "base").unwrap();
        }
    }
    let probes = Arc::new(AtomicUsize::new(0));
    let mut spec = root(base, true);
    let counter = probes.clone();
    spec.ignore = Some(Arc::new(move |_, _| {
        counter.fetch_add(1, Ordering::Relaxed);
        false
    }));
    let mut scanner = make_scanner(spec);
    let mut sparse = scanner.scan().unwrap();
    let mut baseline = sparse.clone();
    let total = directories * (files + 1);
    assert_eq!(probes.swap(0, Ordering::Relaxed), total);
    let key = "branch-0/file-0";
    let writes = HashSet::from([key.to_owned()]);
    let mut sparse_times = Vec::new();
    let mut scan_times = Vec::new();
    for i in 0..repeats {
        fs::write(base.join(key), format!("change-{i}")).unwrap();
        let start = Instant::now();
        let result = scanner
            .incremental(&mut sparse, BTreeMap::from([(key.into(), false)]), &writes)
            .unwrap();
        sparse_times.push(start.elapsed());
        assert_eq!(probes.swap(0, Ordering::Relaxed), 1);
        let start = Instant::now();
        let next = scanner.scan().unwrap();
        let expected = changes(&baseline, &next, &writes);
        scan_times.push(start.elapsed());
        assert_eq!(probes.swap(0, Ordering::Relaxed), total);
        assert_eq!(result, expected);
        assert_eq!(result, [change(key, Operation::Write, false)]);
        baseline = next;
    }
    let start = Instant::now();
    scanner
        .incremental(
            &mut sparse,
            BTreeMap::from([("branch-0".into(), true)]),
            &HashSet::new(),
        )
        .unwrap();
    let branch_time = start.elapsed();
    assert_eq!(probes.swap(0, Ordering::Relaxed), files + 1);
    scanner
        .incremental(
            &mut sparse,
            BTreeMap::from([(".".into(), true)]),
            &HashSet::new(),
        )
        .unwrap();
    assert_eq!(
        probes.swap(0, Ordering::Relaxed),
        directories,
        "listing root must not descend"
    );
    sparse_times.sort();
    scan_times.sort();
    println!(
        "{directories} directories × {files} files, {repeats} updates: named write median {:?} (1 entry), directory hint {:?} ({} entries), full+diff median {:?} ({total} entries)",
        sparse_times[repeats / 2],
        branch_time,
        files + 1,
        scan_times[repeats / 2]
    );
    if repeats >= 15 {
        drop(scanner);
        let mut times = Vec::new();
        let service = Service::new(options(root(base, true))).unwrap();
        let watch = service
            .watch(
                1,
                Request {
                    debounce: Some(Duration::ZERO),
                    ..request(".", true)
                },
            )
            .unwrap();
        use std::io::{Seek, Write};
        let mut file = fs::OpenOptions::new()
            .write(true)
            .open(base.join(key))
            .unwrap();
        for i in 0..repeats {
            file.rewind().unwrap();
            let contents = format!("{i:04}");
            let start = Instant::now();
            file.write_all(contents.as_bytes()).unwrap();
            let batch = loop {
                match watch.try_recv() {
                    Ok(result) => break result.unwrap(),
                    Err(TryRecvError::Empty) if start.elapsed() < Duration::from_secs(5) => {
                        std::thread::yield_now()
                    }
                    other => panic!("missing native write: {other:?}"),
                }
            };
            times.push(start.elapsed());
            assert_eq!(batch, [change(key, Operation::Write, false)]);
        }
        times.sort();
        println!(
            "Native write syscall through delivery, zero debounce: median {:?}",
            times[repeats / 2]
        );
    }
}

#[test]
fn sparse_and_directory_hints_bound_the_work_and_match_full_snapshot_diffs() {
    measure(8, 8, 3);
}
#[test]
#[ignore = "opt-in filesystem cost measurement"]
fn measure_sparse_updates_on_four_thousand_files() {
    measure(64, 64, 15);
}

#[test]
fn overlapping_subscriptions_keep_separate_baselines_and_lifetimes() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    fs::create_dir(base.join("sub")).unwrap();
    let service = Service::new(options(root(base, true))).unwrap();
    let mut outer = service.watch(1, request(".", true)).unwrap();
    let inner = service.watch(2, request("sub", true)).unwrap();
    fs::write(base.join("sub/note"), "created").unwrap();
    assert_eq!(
        receive(&outer).unwrap(),
        [change("sub/note", Operation::Create, false)]
    );
    assert_eq!(
        receive(&inner).unwrap(),
        [change("note", Operation::Create, false)]
    );
    outer.close();
    fs::write(base.join("sub/note"), "updated").unwrap();
    assert_eq!(
        receive(&inner).unwrap(),
        [change("note", Operation::Write, false)]
    );
}

#[test]
fn coarse_parent_hint_recovers_sibling_changes_and_skips_stable_subtrees() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path();
    for path in ["a/deep", "a!", "a.", "a0", "ab"] {
        fs::create_dir_all(base.join(path)).unwrap();
    }
    fs::write(base.join("a/deep/stable"), "stable").unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut spec = root(base, true);
    let names = seen.clone();
    spec.ignore = Some(Arc::new(move |path, _| {
        names.lock().unwrap().push(path.to_owned());
        false
    }));
    let mut scanner = make_scanner(spec);
    let mut before = scanner.scan().unwrap();
    seen.lock().unwrap().clear();
    fs::remove_dir(base.join("a.")).unwrap();
    fs::write(base.join("new"), "new").unwrap();
    // One new entry names the affected directory for the missed sibling removal.
    let changes = scanner
        .incremental(
            &mut before,
            BTreeMap::from([("new".into(), false)]),
            &HashSet::new(),
        )
        .unwrap();
    assert_eq!(
        changes,
        [
            change("a.", Operation::Remove, true),
            change("new", Operation::Create, false)
        ]
    );
    assert!(
        !seen
            .lock()
            .unwrap()
            .iter()
            .any(|name| name == "a/deep/stable")
    );
    fs::create_dir_all(base.join("discovered/child")).unwrap();
    fs::write(base.join("discovered/child/file"), "child").unwrap();
    let changes = scanner
        .incremental(
            &mut before,
            BTreeMap::from([("discovered/child/file".into(), false)]),
            &HashSet::new(),
        )
        .unwrap();
    assert_eq!(
        changes,
        [
            change("discovered", Operation::Create, true),
            change("discovered/child", Operation::Create, true),
            change("discovered/child/file", Operation::Create, false)
        ]
    );
}
