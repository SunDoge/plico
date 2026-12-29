use super::{Error, Proxy, kde};
use ashpd::{zbus, zvariant};
use std::{collections::HashMap, env, path::Path};

/// Register before even constructing the proxy: it reads the portal version.
/// A shared ashpd connection may already have been identified by a file picker.
pub(super) async fn connect(
    app_id: Option<&str>,
) -> Result<(Proxy, Option<kde::Component>), Error> {
    let bus = zbus::Connection::session().await.map_err(Error::new)?;
    let component = if ashpd::is_sandboxed() {
        None
    } else {
        let id = desktop_id(app_id)?;
        // ashpd::AppID requires DNS-style names. Registry also accepts single
        // component desktop IDs and checks the installed desktop entry itself.
        let options = HashMap::<&str, zvariant::Value<'_>>::new();
        bus.call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.host.portal.Registry"),
            "Register",
            &(id.as_str(), options),
        )
        .await
        .map_err(|e| Error::new(format_args!(
            "cannot register {id}.desktop with the portal (check the installed desktop entry): {e}"
        )))?;
        kde::Component::capture(&bus, id).await
    };
    Ok((
        Proxy::with_connection(bus).await.map_err(Error::new)?,
        component,
    ))
}

fn desktop_id(explicit: Option<&str>) -> Result<String, Error> {
    let id = match explicit {
        Some(id) => id.to_owned(),
        None => {
            // Do not attribute a child process to the terminal or IDE that
            // launched it merely because it inherited the launcher's variables.
            let launched = env::var("GIO_LAUNCHED_DESKTOP_FILE_PID")
                .ok()
                .and_then(|pid| pid.parse::<u32>().ok())
                == Some(std::process::id());
            let file = if launched {
                env::var_os("GIO_LAUNCHED_DESKTOP_FILE").map(std::path::PathBuf::from)
            } else {
                None
            };
            file.or_else(|| env::current_exe().ok())
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|name| name.to_str())
                .ok_or_else(|| Error::new("cannot determine the desktop file ID"))?
                .to_owned()
        }
    };
    let id = id.strip_suffix(".desktop").unwrap_or(&id);
    if id.trim().is_empty() || id.contains(['/', '\0']) || matches!(id, "." | "..") {
        return Err(Error::new("expected a desktop file ID without a path"));
    }
    Ok(id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_installed_desktop_file_names_including_short_ids() {
        for (input, expected) in [
            ("example", "example"),
            ("example.desktop", "example"),
            ("org.example.Editor", "org.example.Editor"),
            ("org.example.Editor.desktop", "org.example.Editor"),
        ] {
            assert_eq!(desktop_id(Some(input)).unwrap(), expected);
        }
        for id in [
            "",
            ".desktop",
            " ",
            "../other",
            "/tmp/example.desktop",
            "a\0b",
        ] {
            assert!(desktop_id(Some(id)).is_err(), "{id:?}");
        }
    }
}
