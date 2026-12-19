//! Shared GTK owner and main context for Linux desktop integrations.
use gtk::{gdk, glib};
use std::sync::{OnceLock, mpsc};

type Job = Box<dyn FnOnce() + Send>;
type Queue = glib::Sender<Job>;

fn queue() -> Result<Queue, String> {
    static THREAD: OnceLock<Result<Queue, String>> = OnceLock::new();
    THREAD
        .get_or_init(|| {
            let (ready, startup) = mpsc::sync_channel(1);
            #[allow(deprecated)]
            let (sender, receiver) = glib::MainContext::channel::<Job>(glib::Priority::DEFAULT);
            std::thread::Builder::new()
                .name("plico-gtk".into())
                .spawn(move || {
                    let backend = "x11";
                    #[cfg(feature = "wgpu")]
                    let backend = if super::native::wayland_session() {
                        "wayland"
                    } else {
                        backend
                    };
                    gdk::set_allowed_backends(backend);
                    if let Err(error) = gtk::init() {
                        let _ = ready.send(Err(error.to_string()));
                        return;
                    }
                    receiver.attach(None, |job| {
                        job();
                        glib::ControlFlow::Continue
                    });
                    let _ = ready.send(Ok(()));
                    gtk::main();
                })
                .map_err(|error| error.to_string())?;
            startup.recv().map_err(|error| error.to_string())??;
            Ok(sender)
        })
        .clone()
}

pub(super) fn submit(job: impl FnOnce() + Send + 'static) -> Result<(), String> {
    queue()?
        .send(Box::new(job))
        .map_err(|_| "GTK host stopped".to_owned())
}

#[cfg(any(feature = "linux-webview", feature = "x11-clipboard"))]
pub(super) fn call<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    if gtk::is_initialized_main_thread() {
        return Ok(job());
    }
    let (reply, result) = mpsc::sync_channel(1);
    submit(move || {
        let _ = reply.send(job());
    })?;
    result.recv().map_err(|error| error.to_string())
}
