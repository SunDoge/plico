//! Exercise the resident host's normal poll/completion/wake path without external networking.
use super::*;
use plico_desktop::HostView;
use plico_renderer::{AppLifecycleEvent, Widget, image_surface::ImageSurface};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::mpsc,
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
    let mut host = GalleryHost::new(crate::Gallery::default());
    host.loader = ImageLoader::new(
        move |&format, refresh, context| {
            context
                .load(&cache, &url, refresh, |bytes| decode(format, bytes))
                .map_err(|err| err.to_string())
        },
        |decoded| decoded.image.byte_len() as usize,
    );
    let surface = host.app.images.surface.clone();
    let mut widget = ImageSurface::new(surface.clone());
    let (wake, events) = mpsc::channel();
    widget.set_wake_callback(Arc::new(move || {
        let _ = wake.send(());
    }));
    host.app.images.request(Format::Gif, false);
    host.poll_updates();
    assert!(requests.try_recv().is_err());
    host.app.router.go(crate::Page::Images);
    for attempt in 0..2 {
        if attempt == 1 {
            host.on_app_lifecycle(AppLifecycleEvent::MemoryWarning);
            host.app.images.request(Format::Gif, false);
        }
        host.poll_updates();
        requests
            .recv_timeout(timeout)
            .expect("host scheduled HTTP worker");
        assert_eq!(surface.status(), ImageLoadStatus::Loading);
        while events.try_recv().is_ok() {}
        send.send(()).unwrap();
        events
            .recv_timeout(timeout)
            .expect("published frame wakes host");
        assert!(matches!(
            surface.status(),
            ImageLoadStatus::Ready {
                size: [2.0, 2.0],
                frames: 1,
                ..
            }
        ));
    }
    thread.join().unwrap();
}
