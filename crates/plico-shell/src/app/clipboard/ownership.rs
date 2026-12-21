//! Application-level clear, after MyGO internal/linux/system.go (MIT, 2b2ff53d).
use crate::{EffectErrorCode, EffectResult};
use x11rb::{
    CURRENT_TIME, NONE,
    connection::{Connection, RequestConnection},
    protocol::{
        res::{self, ClientIdMask, ClientIdSpec, ConnectionExt as _},
        xproto::ConnectionExt as _,
    },
    rust_connection::RustConnection,
};

fn unsupported(message: &str) -> EffectResult {
    EffectResult::Error {
        code: EffectErrorCode::Unsupported,
        message: message.into(),
    }
}

pub(crate) fn clear() -> EffectResult {
    #[cfg(feature = "wayland")]
    if super::super::native::wayland_session() {
        return unsupported("conditional clipboard clear requires an X11 session");
    }
    clear_x11().unwrap_or_else(|error| EffectResult::Error {
        code: EffectErrorCode::PlatformFailure,
        message: format!("X11 clipboard ownership check failed: {error}"),
    })
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn local_pid(conn: &RustConnection, resource: u32) -> Result<Option<u32>> {
    let reply = conn
        .res_query_client_ids(&[ClientIdSpec {
            client: resource,
            mask: ClientIdMask::LOCAL_CLIENT_PID,
        }])?
        .reply()?;
    Ok(reply
        .ids
        .iter()
        .find(|id| id.spec.mask == ClientIdMask::LOCAL_CLIENT_PID)
        .and_then(|id| id.value.first())
        .copied()
        .filter(|&pid| pid != 0))
}

fn clear_x11() -> Result<EffectResult> {
    let display = std::env::var("DISPLAY")?;
    if !display.starts_with(':') && !display.starts_with("unix:") {
        return Ok(unsupported(
            "conditional clipboard clear requires a local X11 display",
        ));
    }
    // A dedicated short-lived connection releases the server grab even on errors.
    let (conn, _) = RustConnection::connect(Some(&display))?;
    if conn
        .extension_information(res::X11_EXTENSION_NAME)?
        .is_none()
    {
        return Ok(unsupported(
            "conditional clipboard clear requires X-Resource 1.2",
        ));
    }
    let version = conn.res_query_version(1, 2)?.reply()?;
    if (version.server_major, version.server_minor) < (1, 2) {
        return Ok(unsupported(
            "conditional clipboard clear requires X-Resource 1.2",
        ));
    }
    // An SSH proxy or a different PID namespace can make the server report
    // the transport's PID. Only trust it when it also identifies this process.
    let our_pid = std::process::id();
    if local_pid(&conn, conn.setup().resource_id_base)? != Some(our_pid) {
        return Ok(unsupported(
            "the X server cannot verify this clipboard client's process",
        ));
    }
    clear_matching(&conn, |owner| Ok(local_pid(&conn, owner)? == Some(our_pid)))?;
    Ok(EffectResult::Unit)
}

fn clear_matching(conn: &RustConnection, matches: impl FnOnce(u32) -> Result<bool>) -> Result<()> {
    let atom = conn.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
    conn.grab_server()?.check()?;
    let owner = conn.get_selection_owner(atom)?.reply()?.owner;
    if owner != NONE && matches(owner)? {
        conn.set_selection_owner(NONE, atom, CURRENT_TIME)?
            .check()?;
    }
    conn.ungrab_server()?.check()?;
    Ok(())
}

// On shutdown another client may have acquired the selection before GTK receives
// SelectionClear. Compare the actual owner under a server grab before releasing.
#[cfg(feature = "x11-clipboard")]
pub(crate) fn clear_window(window: u32) -> Result<()> {
    let (conn, _) = RustConnection::connect(None)?;
    clear_matching(&conn, |owner| Ok(owner == window))
}
