use plico_netimage::{Error, NetImageCache};
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

struct Server {
    url: String,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Server {
    fn new(replies: Vec<(&'static str, &'static str, &'static str)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/image", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let recorded = Arc::clone(&requests);
        let shutdown = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let mut replies = VecDeque::from(replies);
            for socket in listener.incoming() {
                let mut socket = socket.unwrap();
                if shutdown.load(Ordering::Acquire) {
                    break;
                }
                let mut headers = Vec::new();
                for line in BufReader::new(&socket).lines() {
                    let line = line.unwrap();
                    if line.is_empty() {
                        break;
                    }
                    headers.push(line.to_ascii_lowercase());
                }
                recorded.lock().unwrap().push(headers.join("\n"));
                let (status, hdr, data) =
                    replies
                        .pop_front()
                        .unwrap_or(("418 Unexpected request", "", ""));
                write!(socket, "HTTP/1.1 {status}\r\n{hdr}Content-Length: {}\r\nConnection: close\r\n\r\n{data}", data.len()).unwrap();
            }
        });
        Self {
            url,
            requests,
            stop,
            thread: Some(thread),
        }
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let addr = self
            .url
            .strip_prefix("http://")
            .unwrap()
            .strip_suffix("/image")
            .unwrap();
        let _ = TcpStream::connect(addr);
        self.thread.take().unwrap().join().unwrap();
    }
}
fn picture(bytes: &[u8]) -> Result<String, &'static str> {
    std::str::from_utf8(bytes)
        .ok()
        .filter(|v| v.starts_with("pic:"))
        .map(str::to_owned)
        .ok_or("invalid picture")
}
#[test]
fn disk_hits_and_refresh_use_both_validators_and_update_304_freshness() {
    let server = Server::new(vec![
        (
            "200 OK",
            "Cache-Control: max-age=3600\r\nETag: \"v1\"\r\nLast-Modified: Sun, 06 Nov 1994 08:49:37 GMT\r\n",
            "pic:A",
        ),
        (
            "304 Not Modified",
            "Cache-Control: max-age=3600\r\nCache-Control: NO-CACHE\r\n",
            "",
        ),
        (
            "304 Not Modified",
            "Expires: Thu, 01 Jan 2099 00:00:00 GMT\r\n",
            "",
        ),
    ]);
    let temp = tempfile::tempdir().unwrap();
    let open = || NetImageCache::new(Some(temp.path().to_owned()));
    for refresh in [false, false, true, false, false] {
        assert_eq!(open().load(&server.url, refresh, picture).unwrap(), "pic:A");
    }
    let requests = server.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    for req in &requests[1..] {
        assert!(req.contains("if-none-match: \"v1\""));
        assert!(req.contains("if-modified-since: sun, 06 nov 1994 08:49:37 gmt"));
    }
}
#[test]
fn stale_survives_offline_server_errors_oversize_and_captive_portals_but_not_404() {
    let server = Server::new(vec![
        ("200 OK", "Expires: 0\r\n", "pic:A"),
        ("500 Server error", "", ""),
        ("200 OK", "", "<html>"),
        ("200 OK", "", "pic:0123456789"),
        ("404 Not Found", "", ""),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned())).with_limits(8, 8192);
    for _ in 0..4 {
        assert_eq!(cache.load(&server.url, false, picture).unwrap(), "pic:A");
    }
    assert!(matches!(
        cache.load(&server.url, false, picture),
        Err(Error::Status { code: 404 })
    ));
    let url = server.url.clone();
    drop(server);
    assert_eq!(cache.load(&url, false, picture).unwrap(), "pic:A");
}
#[test]
fn no_store_and_byte_limits_are_enforced_before_persisting() {
    let server = Server::new(vec![
        ("200 OK", "Cache-Control: max-age=0\r\n", "pic:A"),
        (
            "200 OK",
            "Cache-Control: max-age=3600\r\nCache-Control: No-Store\r\n",
            "pic:B",
        ),
        ("200 OK", "", "pic:oversize"),
        ("200 OK", "", "pic:C"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned())).with_limits(8, 8192);
    assert_eq!(cache.load(&server.url, false, picture).unwrap(), "pic:A");
    assert_eq!(cache.load(&server.url, false, picture).unwrap(), "pic:B");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(cache.load(&server.url, false, picture).is_err());
    assert_eq!(cache.load(&server.url, false, picture).unwrap(), "pic:C");
}

#[test]
fn simultaneous_readers_of_one_cache_share_the_network_request() {
    let dir = tempfile::tempdir().unwrap();
    let server = Server::new(vec![("200 OK", "", "pic:A")]);
    let cache = NetImageCache::new(Some(dir.path().to_owned()));
    let barrier = std::sync::Barrier::new(8);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                barrier.wait();
                assert_eq!(cache.load(&server.url, false, picture).unwrap(), "pic:A");
            });
        }
    });
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}

#[test]
fn quota_prunes_old_records_and_legacy_files_survive_an_offline_upgrade() {
    let first = Server::new(vec![("200 OK", "", "pic:A")]);
    let second = Server::new(vec![("200 OK", "", "pic:B")]);
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned())).with_limits(32, 105);
    for server in [&first, &second] {
        assert!(cache.load(&server.url, false, picture).is_ok());
    }
    let unrelated = dir.path().join("old.webp");
    std::fs::write(&unrelated, b"pic:legacy").unwrap();
    let url = second.url.clone() + "/legacy";
    drop(second);
    cache.import_legacy(&url, &unrelated);
    assert!(!unrelated.exists());
    assert_eq!(cache.load(&url, false, picture).unwrap(), "pic:legacy");
    let total: u64 = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    assert!(total <= 105);
}

#[test]
fn forgetting_or_clearing_in_flight_downloads_and_revalidations_keeps_newer_entries() {
    for clear_all in [false, true] {
        for revalidate in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut replies = vec![];
            if revalidate {
                replies.push((
                    "200 OK",
                    "ETag: \"old\"\r\nCache-Control: no-cache\r\n",
                    "pic:old",
                ));
                replies.push(("304 Not Modified", "", ""));
            } else {
                replies.push(("200 OK", "", "pic:old"));
            }
            replies.push(("200 OK", "", "pic:new"));
            let server = Server::new(replies);
            let open = || NetImageCache::new(Some(dir.path().to_owned()));
            let cache = open();
            let old = open();
            if revalidate {
                old.load(&server.url, false, picture).unwrap();
            }
            let unrelated = dir.path().join("user.pimg");
            std::fs::write(&unrelated, "keep").unwrap();
            let started = std::sync::Barrier::new(2);
            let finish = std::sync::Barrier::new(2);
            std::thread::scope(|scope| {
                let pending = scope.spawn(|| {
                    old.load(&server.url, false, |bytes| {
                        started.wait();
                        finish.wait();
                        picture(bytes)
                    })
                });
                started.wait();
                if clear_all {
                    cache.clear().unwrap();
                } else {
                    cache.forget(&server.url).unwrap();
                }
                let new_result = cache.load(&server.url, false, picture);
                finish.wait();
                assert_eq!(new_result.unwrap(), "pic:new");
                assert_eq!(pending.join().unwrap().unwrap(), "pic:old");
            });
            assert_eq!(open().load(&server.url, false, picture).unwrap(), "pic:new");
            assert!(unrelated.is_file());
        }
    }
}

#[test]
fn completion_provenance_matches_disk_and_download_fade_cutoff() {
    use plico_netimage::ImageSource::{
        DiskAfterInvalidDownload, FreshDisk, Network, RevalidatedDisk, StaleDisk,
    };
    use std::time::Duration;
    let server = Server::new(vec![
        ("200 OK", "Cache-Control: max-age=3600\r\n", "pic:one"),
        ("304 Not Modified", "Cache-Control: no-cache\r\n", ""),
        ("200 OK", "", "<html>"),
        ("503 Offline", "", ""),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned()));
    for (refresh, expected, immediate_fade) in [
        (false, Network, true),
        (false, FreshDisk, false),
        (true, RevalidatedDisk, false),
        (false, DiskAfterInvalidDownload, true),
        (false, StaleDisk, false),
    ] {
        let result = cache
            .load_with_source(&server.url, refresh, picture)
            .unwrap();
        assert_eq!(result.image, "pic:one");
        assert_eq!(result.source, expected);
        assert_eq!(
            result.source.should_fade(Duration::from_micros(49_999)),
            immediate_fade
        );
        assert!(result.source.should_fade(Duration::from_millis(50)));
    }
}

#[test]
fn decoded_and_encoded_cache_maintenance_refetches_all_thumbnail_sizes_together() {
    use plico_netimage::{ImageLoader, ImageOutcome};
    use std::time::Duration;
    let server = Server::new(vec![
        ("200 OK", "", "pic:A"),
        ("200 OK", "", "pic:B"),
        ("200 OK", "", "pic:C"),
    ]);
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned()));
    let disk = cache.clone();
    let loader = ImageLoader::new(
        move |(url, size): &(String, u32), refresh, context| {
            context
                .load(&disk, url, refresh, |bytes| {
                    picture(bytes).map(|picture| format!("{picture}@{size}"))
                })
                .map(|loaded| loaded.image)
                .map_err(|e| e.to_string())
        },
        String::len,
    );
    let get = |size| {
        let (send, recv) = std::sync::mpsc::channel();
        loader.request((server.url.clone(), size), false, move |out| {
            send.send(out).unwrap()
        });
        let ImageOutcome::Ready { image, .. } = recv.recv_timeout(Duration::from_secs(5)).unwrap()
        else {
            panic!("expected image");
        };
        image
    };
    let before = get(32);
    assert_eq!(before.as_str(), "pic:A@32");
    assert_eq!(get(64).as_str(), "pic:A@64");
    loader.forget(&cache, &server.url, |key| &key.0).unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert_eq!(get(64).as_str(), "pic:B@64");
    assert_eq!(get(32).as_str(), "pic:B@32");
    assert_eq!(before.as_str(), "pic:A@32");
    loader.clear(&cache).unwrap();
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert_eq!(get(32).as_str(), "pic:C@32");
    assert_eq!(server.requests.lock().unwrap().len(), 3);
}

#[test]
fn cancelling_one_job_leaves_independent_requests_on_that_worker_unaffected() {
    use plico_netimage::{ImageLoader, ImageOutcome};
    use std::{sync::mpsc, time::Duration};
    let timeout = Duration::from_secs(5);
    let server = Server::new(vec![("200 OK", "", "pic:independent")]);
    let dir = tempfile::tempdir().unwrap();
    let cache = NetImageCache::new(Some(dir.path().to_owned()));
    let disk = cache.clone();
    let (started, waiting) = mpsc::channel();
    let (observed, results) = mpsc::channel();
    let loader = ImageLoader::new(
        move |url: &String, _, context| {
            let (release, signal) = mpsc::channel();
            started.send(release).unwrap();
            signal.recv_timeout(timeout).unwrap();
            let cancelled = matches!(
                context.load(&disk, url, false, picture),
                Err(Error::Forgotten)
            );
            let independent = disk.load(url, false, picture).unwrap();
            observed.send((cancelled, independent.clone())).unwrap();
            Ok(independent)
        },
        String::len,
    );
    let (notify, result) = mpsc::channel();
    loader.request(server.url.clone(), false, move |r| notify.send(r).unwrap());
    let release = waiting.recv_timeout(timeout).unwrap();
    loader.forget(&cache, &server.url, String::as_str).unwrap();
    assert!(matches!(
        result.recv_timeout(timeout).unwrap(),
        ImageOutcome::Abandoned
    ));
    release.send(()).unwrap();
    assert_eq!(
        results.recv_timeout(timeout).unwrap(),
        (true, "pic:independent".into())
    );
    assert_eq!(
        cache.load(&server.url, false, picture).unwrap(),
        "pic:independent"
    );
    assert_eq!(server.requests.lock().unwrap().len(), 1);
}
