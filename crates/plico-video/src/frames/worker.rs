use super::*;
use std::{collections::VecDeque, thread};

struct Queue<T> {
    frames: VecDeque<Packet<T>>,
    context: DecodeContext,
    seek: Option<Duration>,
    active: bool,
    looping: bool,
    done: bool,
    closed: bool,
}

pub(super) struct Worker<T> {
    shared: Arc<(Mutex<Queue<T>>, Condvar)>,
}

impl<T: Send + Sync + 'static> Worker<T> {
    pub(super) fn spawn<D: FrameDecoder<Image = T>>(
        initialize: impl FnOnce() -> Option<(D, Duration)> + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Self, FramePlayerError> {
        let shared = Arc::new((
            Mutex::new(Queue {
                frames: VecDeque::with_capacity(AHEAD),
                context: DecodeContext::default(),
                seek: None,
                active: false,
                looping: false,
                done: false,
                closed: false,
            }),
            Condvar::new(),
        ));
        let thread_queue = shared.clone();
        thread::Builder::new()
            .name("plico-video-frames".into())
            .spawn(move || {
                let Some((mut decoder, start)) = initialize() else {
                    return;
                };
                let (lock, cv) = &*thread_queue;
                let mut next = start;
                loop {
                    let mut queue = cv
                        .wait_while(lock.lock().unwrap(), |q| {
                            !q.closed
                                && q.seek.is_none()
                                && (!q.active || q.done || q.frames.len() >= AHEAD)
                        })
                        .unwrap();
                    if queue.closed {
                        break;
                    }
                    let target = queue.seek.take();
                    let context = queue.context.clone();
                    let looping = queue.looping;
                    drop(queue);
                    let mut decoded = decode(&mut decoder, &context, target, &mut next);
                    if looping
                        && target.is_none()
                        && matches!(decoded, Ok(None))
                        && !context.cancelled()
                    {
                        decoded = decode(&mut decoder, &context, Some(Duration::ZERO), &mut next);
                        if let Ok(Some(frame)) = &mut decoded {
                            frame.wrapped = true;
                        }
                    }
                    let mut queue = lock.lock().unwrap();
                    if context.cancelled() || queue.closed {
                        continue;
                    }
                    let packet = match decoded {
                        Ok(Some(frame)) => Packet::Frame(frame),
                        Ok(None) => Packet::End,
                        Err(source) => Packet::Error(FramePlayerError::Decode { source }),
                    };
                    queue.done = !matches!(packet, Packet::Frame(_));
                    queue.frames.push_back(packet);
                    drop(queue);
                    wake();
                }
            })
            .map_err(|source| FramePlayerError::Worker { source })?;
        Ok(Self { shared })
    }
}

impl<T> Worker<T> {
    pub(super) fn seek(&self, target: Duration) {
        let mut q = self.shared.0.lock().unwrap();
        q.context.cancel();
        q.context = DecodeContext::default();
        q.frames.clear();
        q.seek = Some(target);
        q.done = false;
        self.shared.1.notify_one();
    }

    pub(super) fn set_loop(&self, looping: bool) {
        self.shared.0.lock().unwrap().looping = looping;
    }

    pub(super) fn active(&self, active: bool) {
        let mut q = self.shared.0.lock().unwrap();
        if q.active != active {
            q.active = active;
            self.shared.1.notify_one();
        }
    }

    pub(super) fn read(&self) -> Option<Packet<T>> {
        let packet = self.shared.0.lock().unwrap().frames.pop_front();
        if packet.is_some() {
            self.shared.1.notify_one();
        }
        packet
    }

    pub(super) fn close(&self) {
        let mut q = self.shared.0.lock().unwrap();
        q.closed = true;
        q.frames.clear();
        q.context.cancel();
        self.shared.1.notify_one();
    }
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        self.close();
    }
}

fn decode<D: FrameDecoder>(
    decoder: &mut D,
    context: &DecodeContext,
    target: Option<Duration>,
    next: &mut Duration,
) -> DecodeResult<Option<Timed<D::Image>>> {
    if let Some(target) = target {
        *next = decoder.seek(target, context)?;
    }
    let mut last = None;
    while !context.cancelled() {
        let Some(frame) = decoder.next(context)? else {
            break;
        };
        let frame = Timed {
            frame: Arc::new(frame.normalized()),
            start: *next,
            wrapped: false,
        };
        *next = frame.end();
        last = Some(frame);
        if target.is_none_or(|t| *next > t) {
            break;
        }
    }
    Ok(last)
}
