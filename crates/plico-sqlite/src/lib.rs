//! Serialized SQLite connections for native host jobs. Based on MyGO
//! plugins/sqlite/database.go at 2b2ff53d, MIT (see LICENSE-MyGO).
//!
//! ```
//! use plico_sqlite::{Database, OpenOptions, Statement};
//!
//! let db = Database::open(":memory:", OpenOptions::default())?;
//! db.execute("CREATE TABLE notes (body TEXT NOT NULL)", &[])?;
//! db.transaction(&[Statement { sql: "INSERT INTO notes VALUES (?)", args: &["hello".to_owned().into()] }])?;
//! let rows = db.query("SELECT body FROM notes", &[])?;
//! assert_eq!(rows.columns, ["body"]);
//! # Ok::<(), plico_sqlite::Error>(())
//! ```
mod busy;
mod statement;

use parking_lot::Mutex;
pub use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};
use snafu::Snafu;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("database is closed"))]
    Closed,
    #[snafu(display("database operation cancelled"))]
    Cancelled,
    #[snafu(display("{message}"))]
    Invalid { message: &'static str },
    #[snafu(display("SQLite: {source}"))]
    Sqlite { source: rusqlite::Error },
    #[snafu(display("SQL statement {index}: {source}"))]
    Batch { index: usize, source: Box<Error> },
}

impl Error {
    /// SQLite primary and extended result codes, including batch failures.
    pub fn sqlite_codes(&self) -> Option<(i32, i32)> {
        match self {
            Self::Sqlite { source } => source
                .sqlite_error()
                .map(|e| (e.extended_code & 0xff, e.extended_code)),
            Self::Batch { source, .. } => source.sqlite_codes(),
            _ => None,
        }
    }
}
impl From<rusqlite::Error> for Error {
    fn from(source: rusqlite::Error) -> Self {
        Self::Sqlite { source }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OpenOptions {
    pub read_only: bool,
    /// Zero fails immediately on a conflicting connection lock.
    pub busy_timeout: Duration,
}
impl Default for OpenOptions {
    fn default() -> Self {
        Self {
            read_only: false,
            busy_timeout: Duration::from_secs(5),
        }
    }
}

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);
impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    fn cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Changes {
    pub changes: u64,
    pub last_insert_id: i64,
}
#[derive(Debug, PartialEq)]
pub struct Rows {
    pub columns: Vec<String>,
    pub values: Vec<Vec<Value>>,
}
pub struct Statement<'a> {
    pub sql: &'a str,
    pub args: &'a [Value],
}

struct Shared {
    connection: Mutex<Option<Connection>>,
    closed: Cancellation,
    timeout: Duration,
}

/// Clones serialize on one connection. Hold a clone in an off-UI-thread job.
#[derive(Clone)]
pub struct Database {
    inner: Arc<Shared>,
    cancel: Cancellation,
}

impl Database {
    pub fn open(path: impl AsRef<Path>, options: OpenOptions) -> Result<Self, Error> {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(Error::Invalid {
                message: "database path must not be empty",
            });
        }
        let flags = if options.read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE
        };
        let conn = Connection::open_with_flags(path, flags)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        Ok(Self {
            inner: Arc::new(Shared {
                connection: Mutex::new(Some(conn)),
                closed: Cancellation::default(),
                timeout: if options.busy_timeout.is_zero() {
                    Duration::ZERO
                } else {
                    Duration::from_millis(
                        options.busy_timeout.as_millis().clamp(1, i32::MAX as u128) as u64,
                    )
                },
            }),
            cancel: Cancellation::default(),
        })
    }

    /// A handle for a cancellable group of operations. Other handles stay usable.
    pub fn with_cancellation(&self, cancel: Cancellation) -> Self {
        Self {
            inner: self.inner.clone(),
            cancel,
        }
    }

    /// Interrupt active work, wait for rollback and close all handles of this connection.
    pub fn close(&self) -> Result<(), Error> {
        self.inner.closed.cancel();
        let mut slot = self.inner.connection.lock();
        if let Some(conn) = slot.take()
            && let Err((conn, error)) = conn.close()
        {
            *slot = Some(conn);
            return Err(error.into());
        }
        Ok(())
    }

    fn check(&self) -> Result<(), Error> {
        if self.inner.closed.cancelled() {
            return Err(Error::Closed);
        }
        if self.cancel.cancelled() {
            return Err(Error::Cancelled);
        }
        Ok(())
    }
    fn run<T>(&self, op: impl FnOnce(&Connection) -> Result<T, Error>) -> Result<T, Error> {
        let slot = loop {
            self.check()?;
            if let Some(slot) = self.inner.connection.try_lock_for(Duration::from_millis(5)) {
                break slot;
            }
        };
        self.check()?;
        let conn = slot.as_ref().ok_or(Error::Closed)?;
        let interrupted = {
            let cancel = self.cancel.clone();
            let closed = self.inner.closed.clone();
            move || cancel.cancelled() || closed.cancelled()
        };
        let _busy = busy::Handler::install(conn, self.inner.timeout, interrupted.clone())?;
        conn.progress_handler(256, Some(interrupted))?;
        let result = op(conn);
        conn.progress_handler(0, None::<fn() -> bool>)?;
        // Do not report cancellation for a write SQLite has already committed.
        if result.is_err() {
            self.check()?;
        }
        result
    }

    pub fn execute(&self, sql: &str, args: &[Value]) -> Result<Changes, Error> {
        self.run(|conn| statement::run(conn, sql, args, false).map(|(changes, _)| changes))
    }
    pub fn query(&self, sql: &str, args: &[Value]) -> Result<Rows, Error> {
        self.run(|conn| statement::run(conn, sql, args, true).map(|(_, rows)| rows))
    }

    /// Execute under BEGIN IMMEDIATE. A failed statement or commit rolls back the batch.
    pub fn transaction(&self, statements: &[Statement<'_>]) -> Result<Vec<Changes>, Error> {
        self.run(|conn| {
            if statements.is_empty() {
                return Ok(vec![]);
            }
            let tx = rusqlite::Transaction::new_unchecked(
                conn,
                rusqlite::TransactionBehavior::Immediate,
            )?;
            let result: Result<Vec<Changes>, Error> = (|| {
                let mut results = Vec::with_capacity(statements.len());
                for (i, s) in statements.iter().enumerate() {
                    self.check()?;
                    results.push(
                        statement::run(&tx, s.sql, s.args, false)
                            .map_err(|e| Error::Batch {
                                index: i + 1,
                                source: Box::new(e),
                            })?
                            .0,
                    );
                }
                self.check()?;
                Ok(results)
            })();
            // Rollback must be able to execute even after cancellation.
            tx.progress_handler(0, None::<fn() -> bool>)?;
            let changes = result?;
            tx.commit()?;
            Ok(changes)
        })
    }
}
