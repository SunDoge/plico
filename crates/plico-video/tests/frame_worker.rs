#![cfg(not(target_arch = "wasm32"))]

use plico_video::{
    DecodeContext, DecodeResult, FrameDecoder, FramePlayer, FramePlayerError, VideoFrame,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    time::Duration,
};

fn ms(i: u64) -> Duration {
    Duration::from_millis(i)
}
fn wait<T>(rx: &Receiver<T>) -> T {
    rx.recv_timeout(Duration::from_secs(3))
        .expect("decoder notification")
}

struct Colors {
    at: usize,
    count: usize,
    calls: Arc<AtomicUsize>,
    block: Option<Sender<()>>,
    fast_seek: bool,
    fail_at: Option<usize>,
    closed: Sender<()>,
}

impl Drop for Colors {
    fn drop(&mut self) {
        let _ = self.closed.send(());
    }
}
impl FrameDecoder for Colors {
    type Image = usize;
    fn next(&mut self, ctx: &DecodeContext) -> DecodeResult<Option<VideoFrame<usize>>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.at == 1
            && let Some(started) = self.block.take()
        {
            started.send(()).unwrap();
            ctx.wait_cancelled();
        }
        if self.fail_at == Some(self.at) {
            return Err("bad frame".into());
        }
        let at = self.at;
        self.at += 1;
        Ok((at < self.count).then_some(VideoFrame {
            image: at,
            duration: ms(100),
        }))
    }
    fn rewind(&mut self, _: &DecodeContext) -> DecodeResult<()> {
        self.at = 0;
        Ok(())
    }
    fn seek(&mut self, target: Duration, ctx: &DecodeContext) -> DecodeResult<Duration> {
        if !self.fast_seek {
            self.rewind(ctx)?;
            return Ok(ms(0));
        }
        self.at = ((target.as_millis() / 100) as usize).min(self.count.saturating_sub(1));
        Ok(ms(self.at as u64 * 100))
    }
    fn duration(&self) -> Option<Duration> {
        Some(ms(self.count as u64 * 100))
    }
}

fn decoder(count: usize) -> (Colors, Receiver<()>) {
    let (closed, rx) = mpsc::channel();
    (
        Colors {
            at: 0,
            count,
            calls: Default::default(),
            block: None,
            fast_seek: false,
            fail_at: None,
            closed,
        },
        rx,
    )
}

fn playback(dec: Colors) -> (FramePlayer<usize>, Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let p = FramePlayer::new(dec, move || {
        let _ = tx.send(());
    })
    .unwrap();
    (p, rx)
}

#[test]
fn bounded_worker_wakes_then_loop_has_no_gap() {
    let (dec, closed) = decoder(3);
    let calls = dec.calls.clone();
    let (mut p, wakes) = playback(dec);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    p.set_loop(true);
    p.advance(ms(0), true, false);
    wait(&wakes);
    wait(&wakes);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    p.advance(ms(160), true, false);
    assert_eq!(*p.image(), 1);
    wait(&wakes);
    p.advance(ms(270), true, false);
    assert_eq!(*p.image(), 2);
    wait(&wakes);
    assert_eq!(p.advance(ms(320), true, false), Some(ms(400)));
    assert_eq!(*p.image(), 0);
    assert_eq!(p.position(ms(320)), ms(20));
    p.close();
    wait(&closed);
}

#[test]
fn stale_inflight_result_cannot_overwrite_a_new_seek_even_when_paused() {
    for fast_seek in [false, true] {
        let (mut dec, closed) = decoder(12);
        let (started, hold) = mpsc::channel();
        dec.block = Some(started);
        dec.fast_seek = fast_seek;
        let (mut p, wakes) = playback(dec);
        p.advance(ms(0), true, false);
        wait(&hold);
        assert_eq!(p.advance(ms(100), true, false), None);
        assert!(p.waiting_for_frame());
        p.pause();
        p.seek(ms(730));
        wait(&wakes);
        p.advance(ms(10_000), true, false);
        assert_eq!(*p.image(), 7);
        assert_eq!(p.position(ms(20_000)), ms(730));
        assert!(!p.playing());
        assert!(!p.waiting_for_frame());
        p.close();
        wait(&closed);
    }
}

#[test]
fn closing_cancels_blocking_decode_and_releases_decoder() {
    let (mut dec, closed) = decoder(12);
    let (started, hold) = mpsc::channel();
    dec.block = Some(started);
    let (mut p, _) = playback(dec);
    p.advance(ms(0), true, false);
    wait(&hold);
    drop(p);
    wait(&closed);
}

#[test]
fn decode_errors_keep_the_last_good_picture() {
    let (empty, _) = decoder(0);
    assert!(matches!(
        FramePlayer::new(empty, || {}),
        Err(FramePlayerError::Empty)
    ));
    let (mut bad, _) = decoder(4);
    bad.fail_at = Some(2);
    let (mut p, wakes) = playback(bad);
    p.advance(ms(0), true, false);
    wait(&wakes);
    wait(&wakes);
    p.advance(ms(100), true, false);
    p.advance(ms(200), true, false);
    assert_eq!(*p.image(), 1);
    assert!(p.ended());
    assert_eq!(
        p.error().unwrap().to_string(),
        "video decoder failed: bad frame"
    );
}
