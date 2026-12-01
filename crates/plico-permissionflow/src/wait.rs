use super::{Error, Status};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Cloneable cancellation signal. It can interrupt an active wait and remains
/// cancelled for future waits using the same signal.
#[derive(Clone, Debug, Default)]
pub struct Cancellation {
    signal: Arc<(Mutex<bool>, Condvar)>,
    deadline: Option<Instant>,
}

impl Cancellation {
    /// Share the owner's cancellation, with an earlier deadline for this operation.
    pub fn with_timeout(&self, timeout: Duration) -> Self {
        let deadline = Instant::now().checked_add(timeout);
        Self {
            signal: self.signal.clone(),
            deadline: self.deadline.into_iter().chain(deadline).min(),
        }
    }

    pub(crate) fn pause(&self, duration: Duration, status: Status) -> Result<(), Error> {
        let (flag, ready) = self.signal.as_ref();
        let remaining = self.deadline.map_or(duration, |end| {
            duration.min(end.saturating_duration_since(Instant::now()))
        });
        let (cancelled, _) = ready
            .wait_timeout_while(flag.lock().unwrap(), remaining, |v| !*v)
            .unwrap();
        if *cancelled {
            return Err(Error::Cancelled { status });
        }
        if self.deadline.is_some_and(|d| d <= Instant::now()) {
            return Err(Error::TimedOut { status });
        }
        Ok(())
    }

    pub fn cancel(&self) {
        let (flag, ready) = self.signal.as_ref();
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
    loop {
        let status = check()?;
        if !pending(status) {
            return Ok(status);
        }
        cancel.pause(every, status)?;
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

#[test]
fn a_guide_deadline_does_not_cancel_other_requests_in_the_window() {
    let owner = Cancellation::default();
    let short = owner.with_timeout(Duration::ZERO);
    assert!(matches!(
        until(&short, || Ok(Status::Denied), Duration::from_secs(300)),
        Err(Error::TimedOut {
            status: Status::Denied
        })
    ));
    assert!(owner.pause(Duration::ZERO, Status::Denied).is_ok());
    owner.cancel();
    assert!(matches!(
        owner
            .with_timeout(Duration::from_secs(60))
            .pause(Duration::ZERO, Status::Denied),
        Err(Error::Cancelled { .. })
    ));
}
