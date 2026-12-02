use plico_sqlite::{Cancellation, Database, Error, OpenOptions, Statement, Value};
use std::{
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const LONG_SQL: &str = "WITH RECURSIVE seq(n) AS (VALUES(0) UNION ALL SELECT n+1 FROM seq WHERE n<1000000000) SELECT sum(n) FROM seq";
const LIMIT: Duration = Duration::from_secs(5);

fn wait_for_writer(path: &Path) {
    let probe = rusqlite::Connection::open(path).unwrap();
    probe.busy_timeout(Duration::ZERO).unwrap();
    let deadline = Instant::now() + LIMIT;
    loop {
        match probe.execute_batch("BEGIN IMMEDIATE") {
            Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy) => return,
            Ok(()) => probe.execute_batch("ROLLBACK").unwrap(),
            Err(e) => panic!("writer probe failed: {e}"),
        }
        assert!(
            Instant::now() < deadline,
            "worker never acquired a write lock"
        );
        thread::yield_now();
    }
}

#[test]
fn cancellation_while_queued_or_executing_and_close_rollback_atomically() {
    for close in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("transactions.db");
        let db = Database::open(&path, Default::default()).unwrap();
        db.execute("CREATE TABLE items(n)", &[]).unwrap();
        let token = Cancellation::default();
        let job = db.with_cancellation(token.clone());
        let running = thread::spawn(move || {
            job.transaction(&[
                Statement {
                    sql: "INSERT INTO items VALUES(1)",
                    args: &[],
                },
                Statement {
                    sql: LONG_SQL,
                    args: &[],
                },
            ])
        });
        wait_for_writer(&path);
        let queued_token = Cancellation::default();
        let queued = db.with_cancellation(queued_token.clone());
        let (tx, rx) = mpsc::channel();
        let waiting = thread::spawn(move || {
            tx.send(()).unwrap();
            queued.query("SELECT 1", &[])
        });
        rx.recv_timeout(LIMIT).unwrap();
        queued_token.cancel();
        assert!(matches!(waiting.join().unwrap(), Err(Error::Cancelled)));
        if close {
            db.close().unwrap();
            assert!(matches!(running.join().unwrap(), Err(Error::Closed)));
        } else {
            token.cancel();
            assert!(matches!(running.join().unwrap(), Err(Error::Cancelled)));
        }
        let observer = Database::open(path, Default::default()).unwrap();
        assert_eq!(
            observer
                .query("SELECT count(*) FROM items", &[])
                .unwrap()
                .values,
            [vec![Value::Integer(0)]]
        );
    }
}

#[test]
fn busy_timeout_and_cancellation_do_not_leave_a_connection_blocked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("contention.db");
    let db = Database::open(
        &path,
        OpenOptions {
            busy_timeout: Duration::from_millis(10),
            ..Default::default()
        },
    )
    .unwrap();
    db.execute("CREATE TABLE items(n)", &[]).unwrap();
    let holder = rusqlite::Connection::open(path).unwrap();
    holder.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        db.execute("INSERT INTO items VALUES (1)", &[])
            .unwrap_err()
            .sqlite_codes()
            .unwrap()
            .0,
        5
    );
    holder.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        db.execute("INSERT INTO items VALUES (2)", &[])
            .unwrap()
            .changes,
        1
    );
}

#[test]
fn concurrent_writers_share_one_serial_connection() {
    let db = Database::open(":memory:", Default::default()).unwrap();
    db.execute("CREATE TABLE items(n UNIQUE)", &[]).unwrap();
    thread::scope(|scope| {
        for n in 0..24 {
            let job = db.clone();
            scope.spawn(move || {
                job.execute("INSERT INTO items VALUES(?)", &[n.into()])
                    .unwrap()
            });
        }
    });
    assert_eq!(
        db.query("SELECT count(*) FROM items", &[]).unwrap().values,
        [vec![24.into()]]
    );
}
