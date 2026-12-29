//! Plasma 6.3's GlobalShortcutsSession::loadActions replaces the localized
//! desktop name with the raw ID. It can also report the preferred chord
//! even when KGlobalAccel assigned none. Keep both checks best-effort.
//! Authorization and all shortcut assignments remain with the portal.
use super::{Group, Shortcut};
use ashpd::zbus::{Connection, zvariant::OwnedObjectPath};
use std::time::Duration;
use tokio::time::timeout;

const SERVICE: &str = "org.kde.kglobalaccel";
const PATH: &str = "/kglobalaccel";
const INTERFACE: &str = "org.kde.KGlobalAccel";
const LIMIT: Duration = Duration::from_millis(500);

pub(super) struct Component {
    id: String,
    previous_name: Option<String>,
}

// KGlobalShortcutInfo on D-Bus: action, component and context (ID + label),
// then the assigned and default keys. A conflicting chord can be encoded as 0.
type Info = (
    String,
    String,
    String,
    String,
    String,
    String,
    Vec<i32>,
    Vec<i32>,
);

async fn shortcuts(bus: &Connection, id: &str) -> ashpd::zbus::Result<Vec<Info>> {
    let path: OwnedObjectPath = bus
        .call_method(Some(SERVICE), PATH, Some(INTERFACE), "getComponent", &(id,))
        .await?
        .body()
        .deserialize()?;
    bus.call_method(
        Some(SERVICE),
        path,
        Some("org.kde.kglobalaccel.Component"),
        "allShortcutInfos",
        &(),
    )
    .await?
    .body()
    .deserialize()
}

impl Component {
    pub async fn capture(bus: &Connection, id: String) -> Option<Self> {
        if !std::env::var("XDG_CURRENT_DESKTOP")
            .is_ok_and(|s| s.split(':').any(|d| d.eq_ignore_ascii_case("KDE")))
        {
            return None;
        }
        let previous_name = timeout(LIMIT, shortcuts(bus, &id))
            .await
            .ok()?
            .ok()
            .and_then(|actions| {
                actions.into_iter().find_map(|(_, _, component, name, ..)| {
                    (component == id && name != id && !name.is_empty()).then_some(name)
                })
            });
        Some(Self { id, previous_name })
    }

    /// Preserve KDE's existing display label and report actions with no assigned chord.
    pub async fn verify(
        mut self,
        bus: &Connection,
        group: &Group,
        approved: &[Shortcut],
    ) -> Vec<String> {
        let Ok(Ok(actions)) = timeout(LIMIT, shortcuts(bus, &self.id)).await else {
            return Vec::new();
        };
        let mut missing = Vec::new();
        for (id, _, component, name, _, _, keys, _) in actions {
            if component != self.id
                || !approved.iter().any(|s| s.id() == id)
                || !group.actions.iter().any(|a| a.id == id)
            {
                continue;
            }
            if name == self.id
                && let Some(saved) = self.previous_name.take()
            {
                // doRegister on an existing action updates its labels only.
                // An empty action label leaves its description untouched.
                let fields = [self.id.as_str(), id.as_str(), saved.as_str(), ""];
                let _ = timeout(
                    LIMIT,
                    bus.call_method(
                        Some(SERVICE),
                        PATH,
                        Some(INTERFACE),
                        "doRegister",
                        &(fields.as_slice(),),
                    ),
                )
                .await;
            }
            if keys.iter().all(|key| *key == 0) {
                missing.push(id);
            }
        }
        missing
    }
}
