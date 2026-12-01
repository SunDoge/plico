use plico_sqlite::{Database, Error, OpenOptions, Statement, Value};

fn memory() -> Database {
    Database::open(":memory:", Default::default()).unwrap()
}
const EMPTY: &[Value] = &[];
fn count(db: &Database) -> i64 {
    let rows = db.query("SELECT count(*) FROM items", EMPTY).unwrap();
    match rows.values[0][0] {
        Value::Integer(n) => n,
        _ => panic!("expected count"),
    }
}

#[test]
fn rows_bind_exact_values_copy_blobs_and_preserve_duplicate_column_names() {
    let db = memory();
    let values = vec![
        Value::Null,
        Value::Integer(i64::MAX),
        Value::Real(0.25),
        Value::Text("it's ? ; -- 🦀".into()),
        Value::Blob(vec![]),
        Value::Blob(vec![0, 255]),
    ];
    let rows = db
        .query("SELECT ? AS col,? AS col,?,?,?,?", &values)
        .unwrap();
    assert_eq!(&rows.columns[..2], ["col", "col"]);
    assert_eq!(rows.values, [values]);
    db.execute("CREATE TABLE items(n INTEGER)", EMPTY).unwrap();
    let empty = db.query("SELECT n FROM items WHERE 0", EMPTY).unwrap();
    assert!(empty.values.is_empty());
    assert_eq!(empty.columns, ["n"]);
    let inserted = db
        .execute("INSERT INTO items VALUES (?)", &[1.into()])
        .unwrap();
    assert_eq!((inserted.changes, inserted.last_insert_id), (1, 1));
    assert_eq!(
        db.execute("CREATE TABLE other(n)", EMPTY).unwrap().changes,
        0
    );
    assert_eq!(
        db.query("INSERT INTO items VALUES(2) RETURNING rowid", EMPTY)
            .unwrap()
            .values,
        [vec![2.into()]]
    );
}

#[test]
fn validation_finishes_before_writes_and_rejected_batches_rollback() {
    let db = memory();
    db.execute("CREATE TABLE items(n UNIQUE)", EMPTY).unwrap();
    for sql in [
        "INSERT INTO items VALUES(1); INSERT INTO items VALUES(2)",
        "INSERT INTO items VALUES(1); bad sql",
        "INSERT INTO items VALUES(1)\0",
        "-- comment only",
        "BEGIN",
        "SAVEPOINT s",
        "ATTACH ':memory:' AS other",
        "DETACH other",
        "VACUUM INTO ':memory:'",
    ] {
        assert!(db.execute(sql, EMPTY).is_err(), "accepted {sql}");
    }
    assert!(
        db.execute("ATTACH ? AS other", &[Value::Text(":memory:".into())])
            .is_err()
    );
    for args in [
        vec![],
        vec![1.into(), 2.into()],
        vec![Value::Real(f64::NAN)],
        vec![Value::Real(f64::INFINITY)],
    ] {
        assert!(db.execute("INSERT INTO items VALUES(?)", &args).is_err());
    }
    assert_eq!(count(&db), 0);
    for tail in [
        "INSERT INTO items VALUES(1)",
        "COMMIT",
        "SAVEPOINT escape",
        "bad SQL",
    ] {
        let err = db
            .transaction(&[
                Statement {
                    sql: "INSERT INTO items VALUES(1)",
                    args: EMPTY,
                },
                Statement {
                    sql: tail,
                    args: EMPTY,
                },
            ])
            .unwrap_err();
        assert!(matches!(err, Error::Batch { index: 2, .. }));
        assert_eq!(count(&db), 0);
    }
    let committed = db
        .transaction(&[
            Statement {
                sql: "INSERT INTO items VALUES(?) ; -- trailing\n /* comment */",
                args: &[1.into()],
            },
            Statement {
                sql: "INSERT INTO items VALUES(2)",
                args: EMPTY,
            },
        ])
        .unwrap();
    assert_eq!(committed.len(), 2);
    assert_eq!(count(&db), 2);
    db.execute("VACUUM", EMPTY).unwrap();
}

#[test]
fn bundled_sqlite_exposes_extended_constraints_fts_spatial_and_json() {
    let db = memory();
    db.execute("CREATE TABLE parent(id PRIMARY KEY)", EMPTY)
        .unwrap();
    db.execute("CREATE TABLE child(parent REFERENCES parent(id))", EMPTY)
        .unwrap();
    assert_eq!(
        db.execute("INSERT INTO child VALUES(1)", EMPTY)
            .unwrap_err()
            .sqlite_codes(),
        Some((19, 787))
    );
    db.execute("CREATE VIRTUAL TABLE search USING fts5(body)", EMPTY)
        .unwrap();
    db.execute("INSERT INTO search VALUES('hello sqlite')", EMPTY)
        .unwrap();
    assert_eq!(
        db.query(
            "SELECT count(*) FROM search WHERE search MATCH 'sqlite'",
            EMPTY
        )
        .unwrap()
        .values,
        [vec![1.into()]]
    );
    db.execute(
        "CREATE VIRTUAL TABLE spatial USING rtree(id,x0,x1,y0,y1)",
        EMPTY,
    )
    .unwrap();
    assert_eq!(
        db.query(r#"SELECT json_extract('{"a":42}', '$.a')"#, EMPTY)
            .unwrap()
            .values,
        [vec![42.into()]]
    );
}
#[test]
fn read_only_never_creates_a_file_and_close_applies_to_all_handles() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.db");
    let opts = OpenOptions {
        read_only: true,
        ..Default::default()
    };
    assert!(Database::open(&path, opts).is_err());
    let writer = Database::open(&path, Default::default()).unwrap();
    writer.execute("CREATE TABLE items(n)", EMPTY).unwrap();
    let reader = Database::open(&path, opts).unwrap();
    assert_eq!(count(&reader), 0);
    assert_eq!(
        reader
            .execute("INSERT INTO items VALUES(1)", EMPTY)
            .unwrap_err()
            .sqlite_codes()
            .unwrap()
            .0,
        8
    );
    let clone = reader.clone();
    reader.close().unwrap();
    reader.close().unwrap();
    assert!(matches!(clone.query("SELECT 1", EMPTY), Err(Error::Closed)));
}

#[cfg(unix)]
#[test]
fn unix_paths_preserve_non_utf8_names_and_reject_embedded_nul() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(OsStr::from_bytes(b"notes-\xff.db"));
    Database::open(&file, Default::default())
        .unwrap()
        .close()
        .unwrap();
    assert!(file.exists());
    assert!(
        Database::open(
            dir.path().join(OsStr::from_bytes(b"bad\0path")),
            Default::default()
        )
        .is_err()
    );
}
