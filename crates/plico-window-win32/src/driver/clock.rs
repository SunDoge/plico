//! One demand-driven compositor wait per loop. No wait thread until the
//! first animation, and no continuous polling for idle or hidden windows.
use super::*;
use std::{
    sync::{
        Weak,
        atomic::{AtomicU8, Ordering},
        mpsc,
    },
    thread,
    time::Instant,
};
use windows_sys::{
    Win32::{Graphics::Dwm::DwmFlush, System::LibraryLoader::*},
    w,
};

const IDLE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;
#[derive(Default)]
pub(super) struct Subscription(Arc<AtomicU8>);
struct Request {
    slot: Weak<AtomicU8>,
    wake: WakeCallback,
    period: Duration,
}
#[derive(Default)]
pub(super) struct Clock(Option<mpsc::Sender<Request>>);

impl Subscription {
    pub fn gate(&self, hidden: bool) -> FrameGate {
        if hidden {
            return FrameGate::Hidden;
        }
        match self.0.load(Ordering::Acquire) {
            WAITING => FrameGate::AwaitDisplay,
            READY => FrameGate::DisplayTick,
            _ => FrameGate::Open,
        }
    }
    pub fn consume(&self) {
        let _ = self
            .0
            .compare_exchange(READY, IDLE, Ordering::AcqRel, Ordering::Acquire);
    }
    pub fn update(
        &mut self,
        clock: &mut Clock,
        active: bool,
        rate: Option<u32>,
        frame: &WindowFrame,
        wake: &WakeCallback,
    ) {
        if !active {
            // Invalidate a queued request without issuing a cancellation wake.
            if self.0.load(Ordering::Acquire) != IDLE {
                *self = Self::default();
            }
            return;
        }
        if self
            .0
            .compare_exchange(IDLE, WAITING, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let tx = clock.0.get_or_insert_with(|| {
            let (tx, rx) = mpsc::channel();
            let _ = thread::Builder::new()
                .name("plico-compositor".into())
                .spawn(move || run(rx));
            tx
        });
        let hz = rate.filter(|&r| r > 0).unwrap_or(60_000);
        if tx
            .send(Request {
                slot: Arc::downgrade(&self.0),
                wake: frame.signal(wake.clone()),
                period: Duration::from_secs_f64(1000. / f64::from(hz)),
            })
            .is_err()
        {
            self.0.store(IDLE, Ordering::Release);
        }
    }
}

type Wait = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;

fn run(rx: mpsc::Receiver<Request>) {
    // SAFETY: look up the optional Windows 11 API only in System32. The
    // module remains loaded until the worker exits, past the last call.
    let dll = unsafe { LoadLibraryExW(w!("dcomp.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let wait = if dll.is_null() {
        None
    } else {
        // SAFETY: exact signature from dcomp.h.
        unsafe {
            GetProcAddress(dll, c"DCompositionWaitForCompositorClock".as_ptr().cast())
                .map(|ptr| std::mem::transmute::<unsafe extern "system" fn() -> isize, Wait>(ptr))
        }
    };
    let mut requests = Vec::new();
    while let Ok(first) = rx.recv() {
        requests.push(first);
        requests.extend(rx.try_iter());
        requests.retain(|r| r.slot.strong_count() > 0);
        let Some(period) = requests.iter().map(|r| r.period).min() else {
            continue;
        };
        let start = Instant::now();
        // SAFETY: zero handles with a null array waits for compositor only.
        let ok = unsafe {
            match wait {
                Some(f) => f(0, null(), 100) == WAIT_OBJECT_0,
                None => DwmFlush() >= 0,
            }
        };
        // Like GPUI, guard against immediate returns on disconnected displays.
        if !ok || start.elapsed() < Duration::from_millis(1) {
            thread::sleep(period.saturating_sub(start.elapsed()));
        }
        requests.extend(rx.try_iter());
        for request in requests.drain(..) {
            if let Some(slot) = request.slot.upgrade()
                && slot
                    .compare_exchange(WAITING, READY, Ordering::AcqRel, Ordering::Acquire)
                    .is_ok()
            {
                (request.wake)();
            }
        }
    }
    if !dll.is_null() {
        // SAFETY: balance LoadLibraryExW after the last use of wait.
        unsafe {
            FreeLibrary(dll);
        }
    }
}
