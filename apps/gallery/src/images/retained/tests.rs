//! Exercise the resident host's normal poll/completion/wake path without external networking.
use crate::{
    Page,
    images::{Format, ImageLoadStatus, ImageLoader, decode},
    retained_gallery::RetainedGallery,
};
use plico_renderer::{AppLifecycleEvent, FrameSource, UiEvent};
use plico_tree::TreeSource;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{Arc, mpsc},
    time::Duration,
};

#[test]
fn visible_gallery_poll_loads_local_gif_and_memory_warning_releases_decoded_cache() {
    let mut gif = Vec::new();
    image::codecs::gif::GifEncoder::new(&mut gif)
        .encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
            2,
            2,
            image::Rgba([255, 0, 0, 255]),
        )))
        .unwrap();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/test.gif", server.local_addr().unwrap());
    let (started, requests) = mpsc::channel();
    let (send, allow) = mpsc::channel();
    let timeout = Duration::from_secs(5);
    let thread = std::thread::spawn(move || {
        for _ in 0..2 {
            let (mut socket, _) = server.accept().unwrap();
            let mut head = BufReader::new(&socket);
            let mut line = String::new();
            loop {
                line.clear();
                if head.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
            }
            started.send(()).unwrap();
            allow.recv_timeout(timeout).unwrap();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                gif.len()
            )
            .unwrap();
            socket.write_all(&gif).unwrap();
        }
    });
    let cache = plico_netimage::NetImageCache::new(None);
    let mut gallery = RetainedGallery::default();
    gallery.use_image_loader(ImageLoader::new(
        move |&format, refresh, context| {
            context
                .load(&cache, &url, refresh, |bytes| decode(format, bytes))
                .map_err(|err| err.to_string())
        },
        |decoded| decoded.image.byte_len() as usize,
    ));
    let surface = gallery.images().surface.clone();
    let mut source = TreeSource::new(gallery);
    let (wake, events) = mpsc::channel();
    source.set_wake_callback(Arc::new(move || {
        let _ = wake.send(());
    }));
    source.view().images().request(Format::Gif, false);
    source.poll_async();
    assert!(requests.try_recv().is_err());
    source.update(|gallery| gallery.shell.navigation.go(Page::Images));
    for attempt in 0..2 {
        if attempt == 1 {
            source.handle_event(UiEvent::AppLifecycle(AppLifecycleEvent::MemoryWarning));
            source.view().images().request(Format::Gif, false);
        }
        source.poll_async();
        requests
            .recv_timeout(timeout)
            .expect("host scheduled HTTP worker");
        assert_eq!(surface.status(), ImageLoadStatus::Loading);
        while events.try_recv().is_ok() {}
        send.send(()).unwrap();
        events
            .recv_timeout(timeout)
            .expect("published frame wakes host");
        std::assert_matches!(
            surface.status(),
            ImageLoadStatus::Ready {
                size: [2.0, 2.0],
                frames: 1,
                ..
            }
        );
    }
    thread.join().unwrap();
}
