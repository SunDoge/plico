use plico_renderer::WakeCallback;
use std::sync::Mutex;

/// A host queue drained as one batch. Wake on the first insertion, following
/// MyGO's main-thread dispatch in 79450a1d.
pub(crate) struct WakeQueue<T> {
    pending: Mutex<Vec<T>>,
    wake: WakeCallback,
}

impl<T> WakeQueue<T> {
    pub(crate) fn new(wake: WakeCallback) -> Self {
        Self {
            pending: Mutex::new(Vec::new()),
            wake,
        }
    }

    pub(crate) fn push(&self, value: T) {
        let first = self.pending.lock().is_ok_and(|mut pending| {
            let first = pending.is_empty();
            pending.push(value);
            first
        });
        if first {
            (self.wake)();
        }
    }

    pub(crate) fn drain(&self) -> Vec<T> {
        self.pending
            .lock()
            .map(|mut pending| std::mem::take(&mut *pending))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        thread,
    };

    #[test]
    fn bursts_wake_once_and_draining_rearms_the_queue() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let queue = WakeQueue::new(Arc::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
        }));
        thread::scope(|scope| {
            for producer in 0..4 {
                let queue = &queue;
                scope.spawn(move || {
                    for index in 0..256 {
                        queue.push((producer, index));
                    }
                });
            }
        });
        assert_eq!(wakes.load(Ordering::Relaxed), 1);
        let delivered = queue.drain();
        assert_eq!(delivered.len(), 1024);
        for producer in 0..4 {
            assert!(
                delivered
                    .iter()
                    .filter(|&&(id, _)| id == producer)
                    .map(|&(_, index)| index)
                    .eq(0..256)
            );
        }
        assert!(queue.drain().is_empty());
        queue.push((3, 256));
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
        assert_eq!(queue.drain(), vec![(3, 256)]);
    }

    #[test]
    fn wake_can_drain_synchronously() {
        let queue = Arc::new_cyclic(|queue: &std::sync::Weak<WakeQueue<u32>>| {
            let queue = queue.clone();
            WakeQueue::new(Arc::new(move || {
                assert_eq!(queue.upgrade().unwrap().drain(), vec![17]);
            }))
        });
        queue.push(17);
        assert!(queue.drain().is_empty());
    }
}
