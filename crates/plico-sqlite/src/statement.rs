use crate::{Changes, Error, Rows, Value};
use rusqlite::{
    Batch, Connection,
    fallible_iterator::FallibleIterator,
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

struct AuthorizationGuard<'a>(&'a Connection);
impl Drop for AuthorizationGuard<'_> {
    fn drop(&mut self) {
        let _ = self
            .0
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>);
    }
}

pub(super) fn run(
    conn: &Connection,
    sql: &str,
    args: &[Value],
    collect: bool,
) -> Result<(Changes, Rows), Error> {
    if sql.contains('\0') {
        return Err(Error::Invalid {
            message: "SQL must not contain NUL",
        });
    }
    if args
        .iter()
        .any(|v| matches!(v,Value::Real(n) if !n.is_finite()))
    {
        return Err(Error::Invalid {
            message: "SQL parameters must be finite",
        });
    }
    let stepping = Arc::new(AtomicBool::new(false));
    let permitted = stepping.clone();
    conn.authorizer(Some(move |ctx: AuthContext<'_>| match ctx.action {
        AuthAction::Transaction { .. }
        | AuthAction::Savepoint { .. }
        | AuthAction::Detach { .. }
            if !permitted.load(Ordering::Relaxed) =>
        {
            Authorization::Deny
        }
        AuthAction::Attach { filename }
            if !filename.is_empty() || !permitted.load(Ordering::Relaxed) =>
        {
            Authorization::Deny
        }
        // A bound or computed ATTACH filename may be absent at prepare time.
        AuthAction::Unknown {
            code: rusqlite::ffi::SQLITE_ATTACH,
            ..
        } => Authorization::Deny,
        _ => Authorization::Allow,
    }))?;
    let _guard = AuthorizationGuard(conn);
    let mut batch = Batch::new(conn, sql);
    let mut stmt = batch.next()?.ok_or(Error::Invalid {
        message: "SQL contains no statement",
    })?;
    if batch.next()?.is_some() {
        return Err(Error::Invalid {
            message: "expected exactly one SQL statement",
        });
    }
    let mut rows = Rows {
        columns: vec![],
        values: vec![],
    };
    if collect {
        rows.columns = stmt.column_names().into_iter().map(str::to_owned).collect();
    }
    let before = conn.total_changes();
    stepping.store(true, Ordering::Relaxed);
    let mut cursor = stmt.query(params_from_iter(args))?;
    while let Some(row) = cursor.next()? {
        if collect {
            rows.values.push(
                (0..rows.columns.len())
                    .map(|i| row.get::<_, Value>(i))
                    .collect::<rusqlite::Result<_>>()?,
            );
        }
    }
    let changes = if before == conn.total_changes() {
        0
    } else {
        conn.changes()
    };
    Ok((
        Changes {
            changes,
            last_insert_id: conn.last_insert_rowid(),
        },
        rows,
    ))
}
