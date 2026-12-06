//! Exercise MyGO's disk-only preload on a saturated queue with a virtual clock.
use plico_netimage::{ImageLoader, ImageOutcome, NetImageCache};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};
const TIMEOUT: Duration = Duration::from_secs(5);

#[test]
fn speculative_requests_share_workers_and_leave_only_valid_encoded_files() {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.local_addr().unwrap());
    let clock = Arc::new(AtomicU64::new(0));
    let (started, starts) = mpsc::channel();
    let now = clock.clone();
    let loader = ImageLoader::with_clock(
        move |key: &usize, _, _| {
            let (release, wait) = mpsc::channel();
            started.send((*key, release)).unwrap();
            wait.recv_timeout(TIMEOUT * 3).unwrap();
            Ok(*key)
        },
        |_| 1,
        move || Duration::from_millis(now.load(Ordering::SeqCst)),
        64,
    );
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned()));
    let paths = Arc::new(Mutex::new(Vec::new()));

    // Hold all six workers, then queue a visible request before speculative work.
    let mut releases = Vec::new();
    for i in 0..6 {
        loader.request(i, false, |_| ());
    }
    for _ in 0..6 {
        releases.push(starts.recv_timeout(TIMEOUT).unwrap().1);
    }
    let (done, complete) = mpsc::channel();
    loader.request(6, false, move |out| {
        done.send(matches!(out, ImageOutcome::Ready { .. }))
            .unwrap()
    });
    let urls = ["good", "bad", "discard"].map(|path| format!("{base}/{path}"));
    loader.preload(&cache, urls.iter().map(String::as_str));
    loader.preload(&cache, [urls[0].as_str(), urls[1].as_str()]);
    cache.forget(&urls[2]).unwrap();
    // Visible marker is still live, speculative jobs stay eligible even after 2s.
    clock.store(3000, Ordering::SeqCst);
    loader.touch(&6);
    releases.pop().unwrap().send(()).unwrap();
    // The HTTP listener is deliberately not serving yet. The visible request
    // must start even though the newer preloads would block this worker.
    let (marker, release) = starts.recv_timeout(TIMEOUT).unwrap();
    assert_eq!(marker, 6);
    let recorded = paths.clone();
    let (served, server_done) = mpsc::channel();
    let thread = std::thread::spawn(move || {
        // Serve exactly two expected requests; a cancelled request or an
        // accidental duplicate leaves the recorded paths or cache incorrect.
        for socket in server.incoming().take(2) {
            let mut socket = socket.unwrap();
            let mut lines = BufReader::new(&socket).lines();
            let request = lines.next().unwrap().unwrap();
            let path = request.split_whitespace().nth(1).unwrap();
            while !lines.next().unwrap().unwrap().is_empty() {}
            recorded.lock().unwrap().push(path.to_owned());
            let body = if path == "/good" {
                "<svg width='10' height='10'/>"
            } else {
                "<html>sign in</html>"
            };
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
        served.send(()).unwrap();
    });
    release.send(()).unwrap();
    assert!(complete.recv_timeout(TIMEOUT).unwrap());
    server_done.recv_timeout(TIMEOUT).unwrap();
    thread.join().unwrap();
    for release in releases {
        release.send(()).unwrap();
    }
    assert_eq!(*paths.lock().unwrap(), ["/bad", "/good"]);
    let later = cache
        .load_with_source(&urls[0], false, |body| Ok::<_, &str>(body.to_vec()))
        .unwrap();
    assert_eq!(later.source, plico_netimage::ImageSource::FreshDisk);
    assert!(later.image.starts_with(b"<svg"));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}
