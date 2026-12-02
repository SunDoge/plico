use plico_netimage::{ImageLoader, ImageOutcome, NetImageCache};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(5);
type Key = (&'static str, u16);
type Loader = ImageLoader<Key, usize>;

fn ask(loader: &Loader, url: &'static str, size: u16) -> mpsc::Receiver<ImageOutcome<usize>> {
    let (send, recv) = mpsc::channel();
    loader.request((url, size), false, move |out| {
        let _ = send.send(out);
    });
    recv
}
fn ready(receiver: mpsc::Receiver<ImageOutcome<usize>>) -> Arc<usize> {
    let ImageOutcome::Ready { image, .. } = receiver.recv_timeout(TIMEOUT).unwrap() else {
        panic!("expected image")
    };
    image
}

#[test]
fn forget_invalidates_every_size_and_failure_for_one_url_and_clear_discards_all() {
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let loader = ImageLoader::new(
        move |&(_, size), _, _| {
            let n = calls.fetch_add(1, Ordering::SeqCst);
            if size == 13 {
                return Err(n.to_string());
            }
            Ok(n)
        },
        |_| 1,
    );
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned()));
    let a = ready(ask(&loader, "one", 32));
    let b = ready(ask(&loader, "one", 64));
    let c = ready(ask(&loader, "two", 32));
    let fail = || {
        let ImageOutcome::Failed(n) = ask(&loader, "one", 13).recv_timeout(TIMEOUT).unwrap() else {
            panic!("expected failure")
        };
        n
    };
    let failed = fail();
    assert_eq!(failed, fail());
    loader.forget(&cache, "one", |k| k.0).unwrap();
    assert!(!Arc::ptr_eq(&a, &ready(ask(&loader, "one", 32))));
    assert!(!Arc::ptr_eq(&b, &ready(ask(&loader, "one", 64))));
    assert!(Arc::ptr_eq(&c, &ready(ask(&loader, "two", 32))));
    assert_ne!(failed, fail());
    loader.clear(&cache).unwrap();
    assert!(!Arc::ptr_eq(&c, &ready(ask(&loader, "two", 32))));
}

#[test]
fn invalidated_workers_and_queued_sizes_cannot_publish_or_hit_the_network_late() {
    for clear in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let cache = NetImageCache::new(Some(dir.path().to_owned()));
        let disk = cache.clone();
        let (start, starts) = mpsc::channel();
        let loader = ImageLoader::new(
            move |&(url, size): &Key, _, context| {
                let (release, wait) = mpsc::channel();
                let (result, observed) = mpsc::channel();
                start.send((release, observed)).unwrap();
                wait.recv_timeout(TIMEOUT).unwrap();
                let late = context.load(&disk, url, false, |_| Ok::<_, &str>(usize::from(size)));
                result
                    .send(matches!(late, Err(plico_netimage::Error::Forgotten)))
                    .unwrap();
                late.map(|loaded| loaded.image).map_err(|e| e.to_string())
            },
            |_| 1,
        );
        let waiting: Vec<_> = (0..9)
            .map(|size| ask(&loader, "http://127.0.0.1:1/image", size))
            .collect();
        let running: Vec<_> = (0..6)
            .map(|_| starts.recv_timeout(TIMEOUT).unwrap())
            .collect();
        if clear {
            loader.clear(&cache).unwrap();
        } else {
            loader
                .forget(&cache, "http://127.0.0.1:1/image", |k| k.0)
                .unwrap();
        }
        for observer in waiting {
            assert!(matches!(
                observer.recv_timeout(TIMEOUT).unwrap(),
                ImageOutcome::Abandoned
            ));
        }
        for (release, result) in running {
            release.send(()).unwrap();
            assert!(result.recv_timeout(TIMEOUT).unwrap());
        }
        assert!(starts.try_recv().is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
