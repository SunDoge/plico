mod retained;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Preferences {
    pub notifications: bool,
    pub autosave: bool,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Project {
    pub id: u64,
    pub name: String,
    pub description: String,
    pub draft: Preferences,
    pub saved: Preferences,
    pub archived: bool,
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Workspace {
    pub projects: Vec<Project>,
    pub selected: u64,
}
impl Default for Workspace {
    fn default() -> Self {
        let prefs = Preferences {
            notifications: true,
            autosave: false,
        };
        Self {
            projects: [
                (1, "Plico", "Interface toolkit"),
                (2, "Docs", "Developer guide"),
                (3, "Sandbox", "Experiments"),
            ]
            .into_iter()
            .map(|(id, name, description)| Project {
                id,
                name: name.into(),
                description: description.into(),
                draft: prefs,
                saved: prefs,
                archived: false,
            })
            .collect(),
            selected: 1,
        }
    }
}
