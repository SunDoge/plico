//! KWin exposes ScreenSaver signals but can reject GetSessionIdleTime.
//! Keep a separate, cancellable seat observer off the application's event loop.
use super::{AbortHandle, Abortable, Arc, Duration, Instant, Mutex};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{Event, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

const RESOLUTION: Duration = Duration::from_secs(1);

#[derive(Default, Clone, Copy)]
enum State {
    #[default]
    Unavailable,
    Active,
    Idle(Instant),
}

pub(super) struct Idle {
    state: Arc<Mutex<State>>,
    abort: AbortHandle,
}

impl Idle {
    pub(super) fn start() -> Option<Self> {
        std::env::var_os("WAYLAND_DISPLAY")?;
        let (abort, registration) = AbortHandle::new_pair();
        let state = Arc::new(Mutex::new(State::Unavailable));
        let worker = state.clone();
        std::thread::Builder::new()
            .name("plico-seat-idle".into())
            .spawn(move || {
                let _ = futures_lite::future::block_on(Abortable::new(
                    observe(worker.clone()),
                    registration,
                ));
                if let Ok(mut value) = worker.lock() {
                    *value = State::Unavailable;
                }
            })
            .ok()?;
        Some(Self { state, abort })
    }

    pub(super) fn duration(&self) -> Option<Duration> {
        match *self.state.lock().ok()? {
            State::Unavailable => None,
            State::Active => Some(Duration::ZERO),
            State::Idle(at) => Some(at.elapsed() + RESOLUTION),
        }
    }
}

impl Drop for Idle {
    fn drop(&mut self) {
        self.abort.abort();
    }
}

struct Seat {
    state: Arc<Mutex<State>>,
    removed: bool,
}

delegate_noop!(Seat: ignore WlSeat);
delegate_noop!(Seat: ignore ExtIdleNotifierV1);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Seat {
    fn event(
        this: &mut Self,
        _: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        globals: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_registry::Event::GlobalRemove { .. }) {
            this.removed = !globals.with_list(|list| {
                [WlSeat::interface(), ExtIdleNotifierV1::interface()]
                    .iter()
                    .all(|i| list.iter().any(|g| g.interface == i.name))
            });
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for Seat {
    fn event(
        this: &mut Self,
        _: &ExtIdleNotificationV1,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let Ok(mut state) = this.state.lock() {
            *state = match event {
                Event::Idled => State::Idle(Instant::now()),
                Event::Resumed => State::Active,
                _ => State::Unavailable,
            };
        }
    }
}

async fn observe(state: Arc<Mutex<State>>) -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Seat>(&connection)?;
    let handle = queue.handle();
    let seat: WlSeat = globals.bind(&handle, 1..=1, ())?;
    let notifier: ExtIdleNotifierV1 = globals.bind(&handle, 1..=2, ())?;
    let ms = RESOLUTION.as_millis() as u32;
    let _notification = if notifier.version() >= 2 {
        notifier.get_input_idle_notification(ms, &seat, &handle, ())
    } else {
        notifier.get_idle_notification(ms, &seat, &handle, ())
    };
    let mut data = Seat {
        state: state.clone(),
        removed: false,
    };
    queue.roundtrip(&mut data)?;
    let socket = async_io::Async::new(connection)?;
    if let Ok(mut value) = state.lock() {
        *value = State::Active;
    }
    loop {
        queue.dispatch_pending(&mut data)?;
        if data.removed {
            break;
        }
        if let Some(read) = queue.prepare_read() {
            socket.readable().await?;
            read.read()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a Wayland seat with ext-idle-notify and no idle inhibitor"]
    fn live_seat_reports_idle() {
        let observer = Idle::start().unwrap();
        for _ in 0..150 {
            if observer
                .duration()
                .is_some_and(|duration| duration >= RESOLUTION)
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no idle event");
    }
}
