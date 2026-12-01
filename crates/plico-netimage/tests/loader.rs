use plico_netimage::{ImageLoader, ImageOutcome};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};

type Loader = ImageLoader<usize, usize>;
const TIMEOUT: Duration = Duration::from_secs(5);

fn request(loader: &Loader, key: usize, refresh: bool) -> Receiver<ImageOutcome<usize>> {
    let (send, receive) = mpsc::channel();
    loader.request(key, refresh, move |result| {
        let _ = send.send(result);
    });
    receive
}
fn ready(rx: &Receiver<ImageOutcome<usize>>) -> (Arc<usize>, Option<Duration>) {
    let ImageOutcome::Ready { image, wait } = rx.recv_timeout(TIMEOUT).unwrap() else {
        panic!("image was not ready")
    };
    (image, wait)
}

struct Started {
    key: usize,
    refresh: bool,
    reply: Sender<Result<usize, String>>,
}
fn blocked() -> (Loader, Receiver<Started>, Arc<AtomicU64>) {
    let (starts, requests) = mpsc::channel();
    let clock = Arc::new(AtomicU64::new(0));
    let t = clock.clone();
    let loader = Loader::with_clock(
        move |&key, refresh, _| {
            let (reply, res) = mpsc::channel();
            starts
                .send(Started {
                    key,
                    refresh,
                    reply,
                })
                .unwrap();
            res.recv_timeout(TIMEOUT)
                .expect("fixture must release worker")
        },
        |_| 1,
        move || Duration::from_millis(t.load(Ordering::SeqCst)),
        128,
    );
    (loader, requests, clock)
}

#[test]
fn six_workers_prioritize_newly_queued_images_and_notify_abandoned_views() {
    let (loader, starts, time) = blocked();
    let waiting: Vec<_> = (0..6).map(|i| request(&loader, i, false)).collect();
    let mut running: HashMap<_, _> = (0..6)
        .map(|_| {
            let start = starts.recv_timeout(TIMEOUT).unwrap();
            (start.key, start.reply)
        })
        .collect();
    let gone1 = request(&loader, 7, false);
    let gone2 = request(&loader, 7, false);
    let old_but_visible = request(&loader, 8, false);
    assert!(starts.try_recv().is_err());
    time.store(2100, Ordering::SeqCst);
    loader.touch(&8);
    let newest = request(&loader, 9, false);
    running.remove(&0).unwrap().send(Ok(0)).unwrap();
    for key in [9, 8] {
        let start = starts.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(start.key, key);
        start.reply.send(Ok(key)).unwrap();
    }
    assert_eq!(*ready(&newest).0, 9);
    assert_eq!(*ready(&old_but_visible).0, 8);
    for gone in [gone1, gone2] {
        assert!(matches!(
            gone.recv_timeout(TIMEOUT).unwrap(),
            ImageOutcome::Abandoned
        ));
    }
    assert!(starts.try_recv().is_err());
    let reappeared = request(&loader, 7, false);
    let start = starts.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(start.key, 7);
    start.reply.send(Ok(7)).unwrap();
    assert_eq!(*ready(&reappeared).0, 7);
    for (key, reply) in running {
        reply.send(Ok(key)).unwrap();
    }
    for (i, result) in waiting.iter().enumerate() {
        assert_eq!(*ready(result).0, i);
    }
}

#[test]
fn failures_reach_all_waiters_and_retry_after_ten_seconds_or_explicit_refresh() {
    let (loader, starts, time) = blocked();
    let first = request(&loader, 2, false);
    let second = request(&loader, 2, false);
    let start = starts.recv_timeout(TIMEOUT).unwrap();
    assert!(starts.try_recv().is_err());
    start.reply.send(Err("offline".into())).unwrap();
    for failed in [first, second] {
        assert!(
            matches!(failed.recv_timeout(TIMEOUT).unwrap(),ImageOutcome::Failed(reason) if reason=="offline")
        );
    }
    time.store(9999, Ordering::SeqCst);
    let cached = request(&loader, 2, false);
    assert!(matches!(
        cached.recv_timeout(TIMEOUT).unwrap(),
        ImageOutcome::Failed(_)
    ));
    assert!(starts.try_recv().is_err());
    time.store(10_000, Ordering::SeqCst);
    let retry = request(&loader, 2, false);
    let start = starts.recv_timeout(TIMEOUT).unwrap();
    assert!(!start.refresh);
    start.reply.send(Err("still offline".into())).unwrap();
    assert!(matches!(
        retry.recv_timeout(TIMEOUT).unwrap(),
        ImageOutcome::Failed(_)
    ));
    let forced = request(&loader, 2, true);
    let start = starts.recv_timeout(TIMEOUT).unwrap();
    assert!(start.refresh);
    time.store(10_100, Ordering::SeqCst);
    loader.touch(&2);
    time.store(10_123, Ordering::SeqCst);
    start.reply.send(Ok(2)).unwrap();
    let (value, wait) = ready(&forced);
    assert_eq!(wait, Some(Duration::from_millis(23)));
    let (cached, wait) = ready(&request(&loader, 2, false));
    assert!(Arc::ptr_eq(&cached, &value));
    assert_eq!(wait, None);
    assert!(starts.try_recv().is_err());
}

#[test]
fn decoded_budget_evicts_oldest_offscreen_but_keeps_recent_and_current_images() {
    let calls = Arc::new(AtomicUsize::new(0));
    let clock = Arc::new(AtomicU64::new(0));
    let counter = calls.clone();
    let now = clock.clone();
    let loader = Loader::with_clock(
        move |&key, _, _| {
            counter.fetch_add(1, Ordering::SeqCst);
            Ok(key)
        },
        |_| 1,
        move || Duration::from_millis(now.load(Ordering::SeqCst)),
        2,
    );
    for key in 0..3 {
        ready(&request(&loader, key, false));
    }
    for key in 0..3 {
        assert!(ready(&request(&loader, key, false)).1.is_none());
    }
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    clock.store(3000, Ordering::SeqCst);
    loader.touch(&0);
    ready(&request(&loader, 3, false));
    assert!(ready(&request(&loader, 0, false)).1.is_none());
    assert!(ready(&request(&loader, 3, false)).1.is_none());
    assert!(ready(&request(&loader, 1, false)).1.is_some());
    assert!(ready(&request(&loader, 2, false)).1.is_some());
    assert_eq!(calls.load(Ordering::SeqCst), 6);
}

#[test]
fn forced_refresh_supersedes_earlier_inflight_fetch_for_all_subscribers() {
    let (loader, starts, _) = blocked();
    let initial = request(&loader, 42, false);
    let stale = starts.recv_timeout(TIMEOUT).unwrap();
    let current = request(&loader, 42, true);
    let fresh = starts.recv_timeout(TIMEOUT).unwrap();
    assert!(fresh.refresh);
    fresh.reply.send(Ok(99)).unwrap();
    assert_eq!(*ready(&initial).0, 99);
    assert_eq!(*ready(&current).0, 99);
    stale.reply.send(Ok(17)).unwrap();
    assert_eq!(*ready(&request(&loader, 42, false)).0, 99);
}

#[test]
fn memory_warning_keeps_newest_quarter_and_views_keep_their_arc() {
    let clock = Arc::new(AtomicU64::new(0));
    let now = clock.clone();
    let loader = Loader::with_clock(
        |&key, _, _| Ok(key),
        |_| 1,
        move || Duration::from_millis(now.load(Ordering::SeqCst)),
        128,
    );
    let mut view = None;
    for key in 0..8 {
        clock.store(key as u64, Ordering::SeqCst);
        let (image, _) = ready(&request(&loader, key, false));
        if key == 0 {
            view = Some(image);
        }
    }
    clock.store(100, Ordering::SeqCst);
    loader.touch(&1);
    loader.drop_memory();
    assert!(ready(&request(&loader, 7, false)).1.is_none());
    assert!(ready(&request(&loader, 1, false)).1.is_none());
    assert!(ready(&request(&loader, 6, false)).1.is_some());
    let reloaded = ready(&request(&loader, 0, false)).0;
    assert!(!Arc::ptr_eq(&view.unwrap(), &reloaded));
}
