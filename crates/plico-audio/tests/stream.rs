//! Decoder operations are explicitly released by the test. No audio device or
//! timer controls which side of a seek an I/O operation completes on.
use plico_audio::{Decoder, Error, Result, Stream};
use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

enum Operation {
    Read(usize, Sender<Result<Vec<f32>>>),
    Seek(u64, Sender<Result<()>>),
    Closed,
}
struct DecoderProbe {
    operations: Sender<Operation>,
    channels: u16,
    rate: u32,
}

impl Decoder for DecoderProbe {
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn frame_count(&self) -> Option<u64> {
        None
    }
    fn seek_frame(&mut self, frame: u64) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        self.operations.send(Operation::Seek(frame, tx)).unwrap();
        rx.recv().unwrap()
    }
    fn read_samples(&mut self, dst: &mut [f32]) -> Result<usize> {
        let (tx, rx) = mpsc::channel();
        self.operations
            .send(Operation::Read(dst.len(), tx))
            .unwrap();
        let samples = rx.recv().unwrap()?;
        dst[..samples.len()].copy_from_slice(&samples);
        Ok(samples.len())
    }
}
impl Drop for DecoderProbe {
    fn drop(&mut self) {
        let _ = self.operations.send(Operation::Closed);
    }
}
fn setup(channels: u16) -> (Stream, Receiver<Operation>) {
    let (tx, rx) = mpsc::channel();
    (
        Stream::new(DecoderProbe {
            operations: tx,
            channels,
            rate: 8192,
        })
        .unwrap(),
        rx,
    )
}
fn next(rx: &Receiver<Operation>) -> Operation {
    rx.recv_timeout(Duration::from_secs(3)).unwrap()
}
fn read(rx: &Receiver<Operation>, channels: usize) -> Sender<Result<Vec<f32>>> {
    let Operation::Read(size, reply) = next(rx) else {
        panic!("expected read")
    };
    assert_eq!(size, 2048 * channels);
    reply
}
fn seek(rx: &Receiver<Operation>, expected: u64) -> Sender<Result<()>> {
    let Operation::Seek(frame, reply) = next(rx) else {
        panic!("expected seek")
    };
    assert_eq!(frame, expected);
    reply
}
fn until(mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !done() {
        assert!(Instant::now() < deadline);
        std::thread::yield_now();
    }
}
fn ended(stream: &Stream) {
    until(|| stream.read(&mut [0.; 2]) == (0, true));
}

#[test]
fn underrun_multichannel_and_seek_in_flight() {
    let (stream, rx) = setup(3);
    let pending = read(&rx, 3);
    assert_eq!(stream.channels(), 2);
    assert_eq!(stream.sample_rate(), 8192);
    let mut dst = [-1.; 5];
    assert_eq!(stream.read(&mut dst), (0, false));
    assert_eq!(dst, [-1.; 5]);
    pending.send(Ok(vec![0.; 6])).unwrap();
    let obsolete = read(&rx, 3);
    stream.seek_frame(70);
    assert_eq!(stream.read(&mut dst), (0, false));
    obsolete.send(Ok(vec![8.; 6])).unwrap();
    let obsolete_seek = seek(&rx, 70);
    stream.seek_frame(90);
    obsolete_seek
        .send(Err(Error::Invalid {
            reason: "obsolete seek",
        }))
        .unwrap();
    seek(&rx, 90).send(Ok(())).unwrap();
    read(&rx, 3)
        .send(Ok(vec![90., 1., 2., 91., 3., 4.]))
        .unwrap();
    let eof = read(&rx, 3);
    assert_eq!(stream.read(&mut dst), (2, false));
    assert_eq!(dst, [90., 1., 91., 3., -1.]);
    eof.send(Ok(vec![])).unwrap();
    ended(&stream);
}

#[test]
fn intro_then_seamless_loop_and_disable_during_wrap() {
    let (stream, rx) = setup(1);
    let first = read(&rx, 1);
    stream.set_loop(true, 2, Some(4));
    first.send(Ok(vec![0., 1., 2., 3., 4.])).unwrap();
    seek(&rx, 2).send(Ok(())).unwrap();
    read(&rx, 1).send(Ok(vec![2., 3., 4., 5.])).unwrap();
    let wrap = seek(&rx, 2);
    stream.set_loop(false, 0, None);
    wrap.send(Ok(())).unwrap();
    seek(&rx, 4).send(Ok(())).unwrap();
    read(&rx, 1).send(Ok(vec![4., 5.])).unwrap();
    let eof = read(&rx, 1);
    let mut dst = [-1.; 9];
    assert_eq!(stream.read(&mut dst), (8, false));
    assert_eq!(dst, [0., 1., 2., 3., 2., 3., 4., 5., -1.]);
    eof.send(Ok(vec![])).unwrap();
    ended(&stream);
}

#[test]
fn empty_loop_terminates_and_errors_can_be_followed_by_a_new_seek() {
    let (stream, rx) = setup(1);
    let first = read(&rx, 1);
    stream.set_loop(true, 0, None);
    first.send(Ok(vec![])).unwrap();
    seek(&rx, 0).send(Ok(())).unwrap();
    read(&rx, 1).send(Ok(vec![])).unwrap();
    ended(&stream);
    stream.seek_frame(12);
    seek(&rx, 12)
        .send(Err(Error::Invalid { reason: "past end" }))
        .unwrap();
    ended(&stream);
    stream.seek_frame(0);
    seek(&rx, 0).send(Ok(())).unwrap();
    read(&rx, 1)
        .send(Err(Error::Invalid {
            reason: "invalid input",
        }))
        .unwrap();
    ended(&stream);
}

#[test]
fn ring_has_four_batch_capacity_and_wakes_with_one_quarter_free() {
    let (stream, rx) = setup(1);
    for i in 0..4 {
        read(&rx, 1).send(Ok(vec![i as f32; 2048])).unwrap();
    }
    // The first 2047 consumed samples cannot make room for a decoder batch.
    let mut head = vec![-1.; 2047];
    until(|| stream.read(&mut head).0 != 0);
    assert!(head.iter().all(|x| *x == 0.));
    assert!(rx.try_recv().is_err());
    let mut one = [-1.];
    until(|| stream.read(&mut one).0 != 0);
    let fifth = read(&rx, 1);
    fifth.send(Ok(vec![4.; 2048])).unwrap();
    let mut output = vec![-1.; 8192];
    let mut filled = 0;
    until(|| {
        filled += stream.read(&mut output[filled..]).0;
        filled == 8192
    });
    for (index, batch) in output.as_chunks::<2048>().0.iter().enumerate() {
        assert!(batch.iter().all(|&x| x == (index + 1) as f32));
    }
    // Make sure the worker is blocked in actual I/O before closing twice.
    let pending = read(&rx, 1);
    stream.close();
    stream.close();
    assert_eq!(stream.read(&mut one), (0, true));
    pending.send(Ok(vec![99.])).unwrap();
    assert!(matches!(next(&rx), Operation::Closed));
}

#[test]
fn looping_to_an_unknown_eof_restarts_without_a_gap() {
    let (stream, rx) = setup(1);
    let first = read(&rx, 1);
    stream.set_loop(true, 1, None);
    first.send(Ok(vec![0., 1., 2.])).unwrap();
    read(&rx, 1).send(Ok(vec![])).unwrap();
    seek(&rx, 1).send(Ok(())).unwrap();
    read(&rx, 1).send(Ok(vec![1., 2.])).unwrap();
    let pending = read(&rx, 1);
    let mut output = [-1.; 6];
    assert_eq!(stream.read(&mut output), (5, false));
    assert_eq!(output, [0., 1., 2., 1., 2., -1.]);
    drop(stream);
    pending.send(Ok(vec![])).unwrap();
    assert!(matches!(next(&rx), Operation::Closed));
}

#[test]
fn format_metadata_cannot_reserve_unbounded_stream_memory() {
    for (rate, channels) in [(u32::MAX, 2), (48_000, u16::MAX), (0, 2), (8192, 0)] {
        let (tx, rx) = mpsc::channel();
        assert!(matches!(
            Stream::new(DecoderProbe {
                operations: tx,
                channels,
                rate
            }),
            Err(Error::Invalid { .. })
        ));
        assert!(matches!(next(&rx), Operation::Closed));
    }
    let (tx, rx) = mpsc::channel();
    let stream = Stream::new(DecoderProbe {
        operations: tx,
        channels: 64,
        rate: 768_000,
    })
    .unwrap();
    let pending = read(&rx, 64);
    assert_eq!((stream.channels(), stream.sample_rate()), (2, 768_000));
    stream.close();
    pending.send(Ok(vec![])).unwrap();
    assert!(matches!(next(&rx), Operation::Closed));
}
