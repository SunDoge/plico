use super::{AppActivation, Endpoint, WakeQueue};
#[cfg(unix)]
use super::{LocalListener, create_listener, filesystem::SocketFile, read_activation};
#[cfg(unix)]
use interprocess::local_socket::{ListenerNonblockingMode, traits::Listener as _};
use std::{
    io,
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
};

#[cfg(unix)]
use std::os::unix::net::UnixStream;
#[cfg(windows)]
use tokio::sync::oneshot;

const RECEIVE_TIMEOUT: Duration = Duration::from_secs(2);
const ACCEPT_BACKOFF: Duration = Duration::from_millis(25);

#[cfg(unix)]
type Shutdown = UnixStream;
#[cfg(windows)]
type Shutdown = oneshot::Sender<()>;

pub(super) struct Receiver {
    shutdown: Option<Shutdown>,
    worker: Option<JoinHandle<()>>,
}

impl Receiver {
    #[cfg(unix)]
    pub(super) fn start(
        endpoint: &Endpoint,
        events: Arc<WakeQueue<AppActivation>>,
    ) -> io::Result<Self> {
        let listener = create_listener(endpoint)?;
        let socket_file = endpoint.path().map(SocketFile::track).transpose()?;
        let (shutdown, worker_shutdown) = UnixStream::pair()?;
        listener.set_nonblocking(ListenerNonblockingMode::Both)?;
        let worker = thread::Builder::new()
            .name("plico-activation".into())
            .spawn(move || {
                run_unix(&listener, &events, &worker_shutdown);
                // Keep the original inode open until its name has been checked.
                drop(socket_file);
            })?;
        Ok(Self {
            shutdown: Some(shutdown),
            worker: Some(worker),
        })
    }

    #[cfg(windows)]
    pub(super) fn start(
        endpoint: &Endpoint,
        events: Arc<WakeQueue<AppActivation>>,
    ) -> io::Result<Self> {
        use interprocess::local_socket::ListenerOptions;

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()?;
        let listener = {
            let _runtime = runtime.enter();
            ListenerOptions::new()
                .name(endpoint.name()?)
                .create_tokio()?
        };
        let (shutdown, stopped) = oneshot::channel();
        let worker = thread::Builder::new()
            .name("plico-activation".into())
            .spawn(move || {
                // The shutdown receiver remains active during both accept and read.
                runtime.block_on(async move {
                    let serve = std::pin::pin!(run_windows(listener, &events));
                    let _ = futures_util::future::select(stopped, serve).await;
                });
            })?;
        Ok(Self {
            shutdown: Some(shutdown),
            worker: Some(worker),
        })
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            // The peer sees closure on Unix and a closed sender on Windows.
            drop(shutdown);
        }
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        }
    }
}

#[cfg(windows)]
async fn run_windows(
    listener: interprocess::local_socket::tokio::Listener,
    events: &WakeQueue<AppActivation>,
) {
    use interprocess::local_socket::traits::tokio::Listener as _;

    loop {
        match listener.accept().await {
            Ok(mut stream) => {
                if let Ok(Ok(Some(activation))) =
                    tokio::time::timeout(RECEIVE_TIMEOUT, read_activation_async(&mut stream)).await
                {
                    events.push(activation);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "single-instance accept failed");
                tokio::time::sleep(ACCEPT_BACKOFF).await;
            }
        }
    }
}

#[cfg(windows)]
async fn read_activation_async(
    stream: &mut (impl tokio::io::AsyncRead + Unpin),
) -> io::Result<Option<AppActivation>> {
    use tokio::io::AsyncReadExt;

    let length = stream.read_u32_le().await? as usize;
    if length > super::MAX_ACTIVATION_BYTES {
        return Ok(None);
    }
    let mut payload = vec![0; length];
    stream.read_exact(&mut payload).await?;
    Ok(serde_json::from_slice(&payload).ok())
}

// Like MyGO's acceptSecondInstances, park on the listener until work arrives.
// Closing the private socket pair interrupts both accept readiness and a
// partially received activation without opening a connection to our listener.
#[cfg(unix)]
fn run_unix(listener: &LocalListener, events: &WakeQueue<AppActivation>, stop: &Shutdown) {
    use std::time::Instant;

    let LocalListener::UdSocket(listener) = listener;
    loop {
        match wait_readable(listener, stop, None) {
            Ok(false) => return,
            Ok(true) => {}
            Err(error) => {
                tracing::warn!(%error, "single-instance listener wait failed");
                return;
            }
        }
        match listener.accept() {
            Ok(stream) => {
                let input = InterruptibleRead {
                    stream: &stream,
                    stop,
                    deadline: Instant::now() + RECEIVE_TIMEOUT,
                };
                if let Ok(Some(activation)) = read_activation(input) {
                    events.push(activation);
                }
            }
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ) => {}
            Err(error) => {
                tracing::warn!(%error, "single-instance accept failed");
                thread::park_timeout(ACCEPT_BACKOFF);
            }
        }
    }
}

#[cfg(unix)]
fn wait_readable(
    source: &impl std::os::fd::AsFd,
    stop: &UnixStream,
    deadline: Option<std::time::Instant>,
) -> io::Result<bool> {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use rustix::io::Errno;

    let mut sockets = [
        PollFd::new(source, PollFlags::IN),
        PollFd::new(stop, PollFlags::IN),
    ];
    loop {
        let timeout = deadline
            .map(|deadline| {
                Timespec::try_from(deadline.saturating_duration_since(std::time::Instant::now()))
            })
            .transpose()
            .map_err(|_| io::ErrorKind::InvalidInput)?;
        match poll(&mut sockets, timeout.as_ref()) {
            Ok(0) => return Err(io::ErrorKind::TimedOut.into()),
            Ok(_) => return Ok(sockets[1].revents().is_empty()),
            Err(Errno::INTR) => continue,
            Err(error) => return Err(error.into()),
        }
    }
}

#[cfg(unix)]
struct InterruptibleRead<'a, S> {
    stream: S,
    stop: &'a UnixStream,
    deadline: std::time::Instant,
}

#[cfg(unix)]
impl<S: io::Read + std::os::fd::AsFd> io::Read for InterruptibleRead<'_, S> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        loop {
            if !wait_readable(&self.stream, self.stop, Some(self.deadline))? {
                return Ok(0);
            }
            if std::time::Instant::now() >= self.deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            match self.stream.read(buffer) {
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => continue,
                result => return result,
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        time::Instant,
    };

    #[test]
    fn shutdown_interrupts_a_partial_activation_read() {
        let (mut sender, received) = UnixStream::pair().unwrap();
        let (shutdown, stop) = UnixStream::pair().unwrap();
        received.set_nonblocking(true).unwrap();
        let mut stream = InterruptibleRead {
            stream: &received,
            stop: &stop,
            deadline: Instant::now() + RECEIVE_TIMEOUT,
        };
        sender.write_all(&[1, 2]).unwrap();
        let mut prefix = [0; 2];
        stream.read_exact(&mut prefix).unwrap();
        assert_eq!(prefix, [1, 2]);

        thread::scope(|scope| {
            let worker = scope.spawn(move || stream.read_exact(&mut [0; 2]));
            drop(shutdown);
            assert_eq!(
                worker.join().unwrap().unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        });
    }

    #[test]
    fn activation_reads_have_a_deadline() {
        let (_sender, received) = UnixStream::pair().unwrap();
        let (_shutdown, stop) = UnixStream::pair().unwrap();
        let mut stream = InterruptibleRead {
            stream: &received,
            stop: &stop,
            deadline: Instant::now() + Duration::from_millis(20),
        };
        assert_eq!(
            stream.read(&mut [0]).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }
}
