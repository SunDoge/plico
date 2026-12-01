use super::{Error, Status};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Cloneable cancellation signal. It can interrupt an active wait and remains
/// cancelled for future waits using the same signal.
#[derive(Clone, Debug, Default)]
pub struct Cancellation(Arc<(Mutex<bool>, Condvar)>);

impl Cancellation {
    pub fn cancel(&self) {
        let (flag, ready) = self.0.as_ref();
        *flag.lock().unwrap() = true;
        ready.notify_all();
    }
}

pub(super) fn until(
    cancel: &Cancellation,
    check: impl FnMut() -> Result<Status, Error>,
    every: Duration,
) -> Result<Status, Error> {
    while_pending(cancel, check, every, |s| {
        matches!(s, Status::Denied | Status::NotDetermined)
    })
}

pub(super) fn while_pending(
    cancel: &Cancellation,
    mut check: impl FnMut() -> Result<Status, Error>,
    every: Duration,
    pending: impl Fn(Status) -> bool,
) -> Result<Status, Error> {
    let (flag, ready) = cancel.0.as_ref();
    loop {
        let status = check()?;
        if !pending(status) {
            return Ok(status);
        }
        let (cancelled, _) = ready
            .wait_timeout_while(flag.lock().unwrap(), every, |cancelled| !*cancelled)
            .unwrap();
        if *cancelled {
            return Err(Error::Cancelled { status });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_rechecks_pending_and_denied_but_finishes_immediately_on_unknown_or_error() {
        let mut states = [Status::Denied, Status::NotDetermined, Status::Granted].into_iter();
        let cancel = Cancellation::default();
        assert_eq!(
            until(&cancel, || Ok(states.next().unwrap()), Duration::ZERO).unwrap(),
            Status::Granted
        );
        cancel.cancel();
        assert_eq!(
            until(&cancel, || Ok(Status::Unknown), Duration::MAX).unwrap(),
            Status::Unknown
        );
        assert!(matches!(
            until(&cancel, || Err(Error::Unsupported), Duration::MAX),
            Err(Error::Unsupported)
        ));
    }

    #[test]
    fn cancellation_wakes_a_worker_and_preserves_its_last_status() {
        let cancel = Cancellation::default();
        let worker = cancel.clone();
        let (started, ready) = std::sync::mpsc::channel();
        let join = std::thread::spawn(move || {
            until(
                &worker,
                || {
                    started.send(()).unwrap();
                    Ok(Status::Denied)
                },
                Duration::from_secs(300),
            )
        });
        ready.recv().unwrap();
        cancel.cancel();
        assert!(matches!(
            join.join().unwrap(),
            Err(Error::Cancelled {
                status: Status::Denied
            })
        ));
    }
}
