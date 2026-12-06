#![cfg(all(
    feature = "gstreamer",
    any(target_os = "linux", target_os = "macos", target_os = "windows")
))]

use plico_video::{GstreamerOptions, GstreamerPlayer, GstreamerSnapshot, GstreamerState::*};
use std::{
    sync::{
        Arc, Weak,
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

const CLIP: &[u8] = include_bytes!("../web/rgb.webm");

#[test]
#[ignore = "requires GStreamer playback and WAV plugins"]
fn audio_only_input_reports_a_missing_video_stream() {
    let mut wav = b"RIFF\x26\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x02\0\0\0".to_vec();
    wav.extend_from_slice(&[0, 0]);
    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_bytes(
        &wav,
        GstreamerOptions {
            autoplay: false,
            audio_output: false,
            ..Default::default()
        },
        move || {
            let _ = wake.try_send(());
        },
    )
    .unwrap();
    let snapshot = wait_for(&player, &wakes, |snapshot| snapshot.state == Failed);
    assert_eq!(
        snapshot.error.as_deref(),
        Some("The media contains no playable video stream")
    );
    assert!(!snapshot.wants_playback);
    player.close();
}

fn wait_for(
    player: &GstreamerPlayer,
    wakes: &Receiver<()>,
    predicate: impl Fn(&GstreamerSnapshot) -> bool,
) -> GstreamerSnapshot {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        let snapshot = player.snapshot();
        if predicate(&snapshot) {
            return snapshot;
        }
        assert_ne!(snapshot.state, Failed, "{:?}", snapshot.error);
        if wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .is_err()
        {
            let latest = player.snapshot();
            assert!(
                predicate(&latest),
                "no matching update: {:?} at {:?}, frame {:?}, first RGBA {:?}, error {:?}",
                latest.state,
                latest.position,
                latest.frame.as_ref().and_then(|frame| frame.timestamp),
                latest
                    .frame
                    .as_ref()
                    .and_then(|frame| frame.image.pixels().get(..4)),
                latest.error,
            );
            return latest;
        }
    }
}

fn color(snapshot: &GstreamerSnapshot) -> Option<usize> {
    let frame = snapshot.frame.as_ref()?;
    assert_eq!(frame.image.dimensions(), [64, 48]);
    let [r, g, b, a] = frame.image.pixels()[0..4].try_into().ok()?;
    assert_eq!(a, 255);
    [r, g, b].into_iter().position(|channel| channel > 150)
}

#[test]
#[ignore = "requires GStreamer playback, WebM, VP9 and Opus plugins"]
fn playing_reuses_the_picture_already_delivered_at_preroll() {
    let (wake, wakes) = mpsc::sync_channel(1);
    let (updates, received) = mpsc::channel();
    let player = Arc::new_cyclic(|player: &Weak<GstreamerPlayer>| {
        let player = player.clone();
        GstreamerPlayer::open_bytes(
            CLIP,
            GstreamerOptions {
                autoplay: false,
                audio_output: false,
                ..Default::default()
            },
            move || {
                if let Some(player) = player.upgrade()
                    && let Some(frame) = player.snapshot().frame
                {
                    let _ = updates.send((frame.timestamp, frame.image.pixel_blob().id()));
                }
                let _ = wake.try_send(());
            },
        )
        .unwrap()
    });

    let initial = wait_for(&player, &wakes, |snapshot| {
        snapshot.state == Paused && snapshot.seekable && color(snapshot) == Some(0)
    })
    .frame
    .unwrap();
    player.play();
    wait_for(&player, &wakes, |snapshot| color(snapshot) == Some(1));

    let initial_id = initial.image.pixel_blob().id();
    let observed: Vec<_> = received.try_iter().collect();
    assert!(
        observed
            .iter()
            .any(|(timestamp, _)| *timestamp > initial.timestamp)
    );
    assert!(
        observed
            .iter()
            .all(|&(timestamp, id)| timestamp != initial.timestamp || id == initial_id),
        "preroll at {:?} was delivered as multiple bitmaps: {observed:?}",
        initial.timestamp,
    );

    player.pause();
    wait_for(&player, &wakes, |snapshot| snapshot.state == Paused);
    player.seek(Duration::ZERO);
    let seeked = wait_for(&player, &wakes, |snapshot| {
        snapshot.state == Paused && color(snapshot) == Some(0)
    });
    let seeked = seeked.frame.unwrap();
    assert_eq!(seeked.timestamp, initial.timestamp);
    assert_ne!(seeked.image.pixel_blob().id(), initial_id);
}

#[test]
#[ignore = "requires GStreamer playback, WebM, VP9 and Opus plugins"]
fn plays_pauses_seeks_and_replays_real_video() {
    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_bytes(
        CLIP,
        GstreamerOptions {
            autoplay: false,
            audio_output: false,
            ..Default::default()
        },
        move || {
            let _ = wake.try_send(());
        },
    )
    .unwrap();
    let start = wait_for(&player, &wakes, |s| {
        s.state == Paused && s.seekable && color(s) == Some(0)
    });
    assert!(start.duration.unwrap() > Duration::from_millis(1400));

    player.seek(Duration::from_millis(550));
    player.seek(Duration::from_millis(1150));
    let seeked = wait_for(&player, &wakes, |s| {
        s.state == Paused && color(s) == Some(2)
    });
    assert!(seeked.position >= Duration::from_secs(1));
    assert!(seeked.frame.unwrap().timestamp.unwrap() >= Duration::from_secs(1));
    player.play();
    wait_for(&player, &wakes, |s| s.state == Ended);

    player.play();
    wait_for(&player, &wakes, |s| {
        s.state == Playing && color(s) == Some(0)
    });
    player.pause();
    wait_for(&player, &wakes, |s| s.state == Paused && !s.wants_playback);
    player.set_loop(true);
    player.seek(Duration::from_millis(1200));
    wait_for(&player, &wakes, |s| {
        s.state == Paused && color(s) == Some(2)
    });
    player.play();
    wait_for(&player, &wakes, |s| {
        s.state == Playing && color(s) == Some(0)
    });
    player.close();
}

#[test]
#[ignore = "requires FFmpeg with libx264 and GStreamer MP4, H.264 and AAC plugins"]
fn opens_and_seeks_owned_h264_aac_mp4() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("rgb.webm");
    let mp4 = dir.path().join("rgb.mp4");
    std::fs::write(&source, CLIP).unwrap();
    let encoded = std::process::Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-i"])
        .arg(&source)
        .args([
            "-map", "0:v:0", "-map", "0:a:0", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a",
            "aac",
        ])
        .arg(&mp4)
        .output()
        .expect("FFmpeg is required to generate the MP4 fixture");
    assert!(
        encoded.status.success(),
        "{}",
        String::from_utf8_lossy(&encoded.stderr)
    );

    let (wake, wakes) = mpsc::sync_channel(1);
    let bytes: Arc<[u8]> = std::fs::read(mp4).unwrap().into();
    let source = Arc::downgrade(&bytes);
    let player = GstreamerPlayer::open_owned_bytes(
        bytes,
        GstreamerOptions {
            autoplay: false,
            audio_output: false,
            ..Default::default()
        },
        move || {
            let _ = wake.try_send(());
        },
    )
    .unwrap();
    wait_for(&player, &wakes, |s| {
        s.state == Paused && s.seekable && color(s) == Some(0)
    });
    assert!(source.strong_count() > 0);
    player.seek(Duration::from_millis(1150));
    wait_for(&player, &wakes, |s| {
        s.state == Paused && color(s) == Some(2)
    });
    player.play();
    wait_for(&player, &wakes, |s| s.state == Ended);
    player.close();
    assert_eq!(source.strong_count(), 0);
}

#[test]
#[ignore = "requires GStreamer playback, WebM, VP9 and Opus plugins"]
fn file_path_escapes_spaces_and_missing_media_reports_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("color bars.webm");
    std::fs::write(&path, CLIP).unwrap();
    let options = GstreamerOptions {
        autoplay: false,
        audio_output: false,
        ..Default::default()
    };
    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_path(&path, options, move || {
        let _ = wake.try_send(());
    })
    .unwrap();
    wait_for(&player, &wakes, |s| {
        s.state == Paused && color(s) == Some(0)
    });
    player.close();
    std::fs::remove_file(&path).unwrap();

    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_path(&path, options, move || {
        let _ = wake.try_send(());
    })
    .unwrap();
    let error = wait_for(&player, &wakes, |s| s.state == Failed);
    assert!(error.error.is_some());
    player.close();
}

#[test]
#[ignore = "requires GStreamer HTTP and WebM playback plugins"]
fn opens_and_seeks_video_from_an_http_url() {
    use std::{
        io::{self, BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
    };
    fn respond(mut client: TcpStream) -> io::Result<()> {
        client.set_read_timeout(Some(Duration::from_secs(3)))?;
        let mut request = BufReader::new(&client);
        let mut line = String::new();
        request.read_line(&mut line)?;
        let head = line.starts_with("HEAD ");
        let mut range = None;
        loop {
            line.clear();
            if request.read_line(&mut line)? == 0 || line == "\r\n" {
                break;
            }
            if let Some(bytes) = line.to_ascii_lowercase().strip_prefix("range: bytes=")
                && let Some((start, end)) = bytes.trim().split_once('-')
                && let Ok(start) = start.parse::<usize>()
            {
                let end = end
                    .parse::<usize>()
                    .unwrap_or(CLIP.len() - 1)
                    .min(CLIP.len() - 1);
                range = Some((start, end));
            }
        }
        let body = if let Some((start, end)) = range {
            let Some(body) = CLIP.get(start..=end) else {
                return write!(
                    client,
                    "HTTP/1.1 416 Range Not Satisfiable\r\nConnection: close\r\n\r\n"
                );
            };
            write!(
                client,
                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{end}/{}\r\n",
                CLIP.len()
            )?;
            body
        } else {
            write!(client, "HTTP/1.1 200 OK\r\n")?;
            CLIP
        };
        write!(
            client,
            "Content-Type: video/webm\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )?;
        if !head {
            client.write_all(body)?;
        }
        Ok(())
    }
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopping) = mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        loop {
            match listener.accept() {
                Ok((client, _)) => {
                    // A seek can close the previous request while the server responds.
                    let _ = respond(client);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    if stopping.recv_timeout(Duration::from_millis(2))
                        != Err(mpsc::RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
                Err(error) => panic!("{error}"),
            }
        }
    });
    let (wake, wakes) = mpsc::sync_channel(1);
    let player = GstreamerPlayer::open_url(
        &format!("http://{address}/clip.webm"),
        GstreamerOptions {
            autoplay: false,
            audio_output: false,
            ..Default::default()
        },
        move || {
            let _ = wake.try_send(());
        },
    )
    .unwrap();
    wait_for(&player, &wakes, |s| {
        s.state == Paused && color(s) == Some(0)
    });
    player.seek(Duration::from_millis(1150));
    wait_for(&player, &wakes, |s| {
        s.state == Paused && color(s) == Some(2)
    });
    player.close();
    drop(stop);
    server.join().unwrap();
}

#[cfg(feature = "gstreamer-wgpu")]
#[path = "gstreamer_playback/gpu.rs"]
mod gpu;
