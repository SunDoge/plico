// Filesystem socket ownership follows MyGO's separate single-instance lock.
// Keep the lock file in place so contenders always lock the same inode.

use super::{Endpoint, LocalStream, connect};
use rustix::fs::OFlags;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub(super) enum Claim {
    Forward(LocalStream),
    Primary(File),
}

pub(super) fn claim(endpoint: &Endpoint, path: &Path) -> io::Result<Claim> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(OFlags::NOFOLLOW.bits() as i32)
        .open(path.with_extension("lock"))?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the single-instance lock is not a regular file",
        ));
    }

    let mut delay = Duration::from_millis(5);
    loop {
        let acquired = match file.try_lock() {
            Ok(()) => true,
            Err(TryLockError::WouldBlock) => false,
            Err(TryLockError::Error(error)) => return Err(error),
        };
        // Also try again with ownership in hand, for compatibility with an
        // older process that can bind a socket without taking the lock.
        match connect(endpoint) {
            Ok(stream) => return Ok(Claim::Forward(stream)),
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
                ) => {}
            Err(error) => return Err(error),
        }
        if acquired {
            remove_stale_socket(path)?;
            return Ok(Claim::Primary(file));
        }

        thread::sleep(delay);
        delay = (delay * 2).min(Duration::from_millis(100));
    }
}

fn remove_stale_socket(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_socket() => fs::remove_file(path),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "the single-instance socket path is occupied by another file",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub(super) struct SocketFile {
    path: PathBuf,
    device: u64,
    inode: u64,
}

impl SocketFile {
    pub(super) fn track(path: &Path) -> io::Result<Self> {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.file_type().is_socket() {
            return Err(io::ErrorKind::AddrInUse.into());
        }
        Ok(Self {
            path: path.to_owned(),
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }
}

impl Drop for SocketFile {
    fn drop(&mut self) {
        if fs::symlink_metadata(&self.path).is_ok_and(|current| {
            current.file_type().is_socket()
                && current.dev() == self.device
                && current.ino() == self.inode
        }) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::single_instance::{AppActivation, SingleInstance, SingleInstanceOutcome};
    use std::{
        io::Read,
        os::unix::net::UnixListener,
        process::{Command, Stdio},
        sync::{Arc, Barrier, mpsc},
        time::Instant,
    };

    fn start(endpoint: &Endpoint, activation: &AppActivation) -> SingleInstanceOutcome {
        SingleInstance::acquire_endpoint(endpoint, activation, Arc::new(|| {})).unwrap()
    }

    #[test]
    fn simultaneous_filesystem_launches_share_one_primary() {
        const LAUNCHES: usize = 12;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("app.sock");
        let endpoint = Arc::new(Endpoint::Path(path.clone()));
        let (send, results) = mpsc::channel();
        let ready = Arc::new(Barrier::new(LAUNCHES));
        for id in 0..LAUNCHES {
            let endpoint = endpoint.clone();
            let send = send.clone();
            let ready = ready.clone();
            thread::spawn(move || {
                let activation = AppActivation {
                    args: vec![id.to_string()],
                    ..Default::default()
                };
                ready.wait();
                send.send((id, start(&endpoint, &activation))).unwrap();
            });
        }

        let mut primary = None;
        let mut expected = Vec::new();
        for _ in 0..LAUNCHES {
            let (id, outcome) = results.recv_timeout(Duration::from_secs(3)).unwrap();
            match outcome {
                SingleInstanceOutcome::Primary(instance) => {
                    assert!(primary.replace(instance).is_none());
                }
                SingleInstanceOutcome::Secondary => expected.push(id.to_string()),
            }
        }
        let mut primary = primary.unwrap();
        let until = Instant::now() + Duration::from_secs(3);
        let mut delivered = Vec::new();
        while delivered.len() < LAUNCHES - 1 && Instant::now() < until {
            delivered.extend(
                primary
                    .drain()
                    .into_iter()
                    .map(|activation| activation.args[0].clone()),
            );
            thread::sleep(Duration::from_millis(1));
        }
        delivered.sort_unstable();
        expected.sort_unstable();
        assert_eq!(delivered, expected);
        drop(primary);
        assert!(!path.exists());
        assert!(path.with_extension("lock").is_file());
    }

    #[test]
    fn replaces_a_stale_socket_but_preserves_another_file() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("app.sock");
        let endpoint = Endpoint::Path(path.clone());
        drop(UnixListener::bind(&path).unwrap());
        assert!(fs::symlink_metadata(&path).unwrap().file_type().is_socket());

        let instance = start(&endpoint, &AppActivation::default());
        assert!(matches!(instance, SingleInstanceOutcome::Primary(_)));
        drop(instance);
        assert!(!path.exists());

        fs::write(&path, b"keep this").unwrap();
        assert!(
            SingleInstance::acquire_endpoint(&endpoint, &AppActivation::default(), Arc::new(|| {}))
                .is_err()
        );
        assert_eq!(fs::read(path).unwrap(), b"keep this");
    }

    #[test]
    fn closing_the_primary_preserves_a_socket_that_replaced_its_own() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("app.sock");
        let endpoint = Endpoint::Path(path.clone());
        let instance = start(&endpoint, &AppActivation::default());
        assert!(matches!(instance, SingleInstanceOutcome::Primary(_)));
        fs::remove_file(&path).unwrap();
        let replacement = UnixListener::bind(&path).unwrap();

        drop(instance);
        assert!(std::os::unix::net::UnixStream::connect(&path).is_ok());
        drop(replacement);
    }

    #[test]
    fn process_exit_releases_the_lock_and_allows_socket_recovery() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("app.sock");
        let ready = path.with_extension("ready");
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "--ignored",
                "single_instance::filesystem::tests::filesystem_primary_fixture",
            ])
            .env("PLICO_TEST_PRIMARY_FIXTURE", &path)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(3);
        while !ready.exists() && Instant::now() < until {
            thread::sleep(Duration::from_millis(5));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(ready.exists(), "the child never acquired the socket");
        assert!(fs::symlink_metadata(&path).unwrap().file_type().is_socket());

        let instance = start(&Endpoint::Path(path.clone()), &AppActivation::default());
        assert!(matches!(instance, SingleInstanceOutcome::Primary(_)));
        drop(instance);
        assert!(!path.exists());
    }

    #[test]
    #[ignore = "child process fixture for socket ownership tests"]
    fn filesystem_primary_fixture() {
        let Some(path) = std::env::var_os("PLICO_TEST_PRIMARY_FIXTURE").map(PathBuf::from) else {
            return;
        };
        let instance = start(&Endpoint::Path(path.clone()), &AppActivation::default());
        assert!(matches!(instance, SingleInstanceOutcome::Primary(_)));
        fs::write(path.with_extension("ready"), b"ready").unwrap();
        let _ = std::io::stdin().read(&mut [0; 1]);
        drop(instance);
    }
}
