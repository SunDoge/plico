//! Natural-end notifications run on the listener's thread, outside the mixer.
use std::sync::{
    Arc, Weak,
    mpsc::{self, Sender},
};

enum Event {
    End,
    Closed,
}

/// A persistent natural-end listener. Dropping it unsubscribes from future ends.
#[must_use = "keep the subscription alive to receive playback endings"]
pub struct EndSubscription(Option<Arc<Sender<Event>>>);
impl EndSubscription {
    pub fn cancel(&mut self) {
        self.0.take();
    }
}

#[derive(Default)]
pub(super) struct EndListeners(Vec<Weak<Sender<Event>>>);
impl EndListeners {
    pub fn subscribe(
        &mut self,
        mut callback: impl FnMut() + Send + 'static,
    ) -> crate::Result<EndSubscription> {
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("plico-audio-end".into())
            .spawn(move || {
                while let Ok(Event::End) = rx.recv() {
                    callback();
                }
            })?;
        self.0.retain(|weak| weak.strong_count() > 0);
        let tx = Arc::new(tx);
        self.0.push(Arc::downgrade(&tx));
        Ok(EndSubscription(Some(tx)))
    }
    pub fn notify(&mut self) {
        self.0
            .retain(|s| s.upgrade().is_some_and(|tx| tx.send(Event::End).is_ok()));
    }
}
impl Drop for EndListeners {
    fn drop(&mut self) {
        for tx in self.0.iter().filter_map(Weak::upgrade) {
            let _ = tx.send(Event::Closed);
        }
    }
}
