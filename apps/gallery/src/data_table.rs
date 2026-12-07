//! Port of Wabou gallery's data-table.tsx sample and project fixture (Apache-2.0).
//! The six-row model is ordinary Rust; this is not a TanStack Table adapter.
use plico::{Track, TrackSize, minmax};
mod retained;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Active,
    Review,
    Paused,
}
impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Review => "Review",
            Self::Paused => "Paused",
        }
    }
    fn label(self, l: &dyn plico::Localizer) -> std::borrow::Cow<'_, str> {
        match self {
            Self::Active => l.text("table-active", "Active"),
            Self::Review => l.text("table-review", "Review"),
            Self::Paused => l.text("table-paused", "Paused"),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Project {
    pub id: &'static str,
    pub name: &'static str,
    pub owner: &'static str,
    pub status: Status,
    pub score: u16,
}
pub const PROJECTS: [Project; 6] = [
    Project {
        id: "router",
        name: "Router",
        owner: "Mina",
        status: Status::Active,
        score: 98,
    },
    Project {
        id: "cache",
        name: "Resource cache",
        owner: "Arun",
        status: Status::Review,
        score: 94,
    },
    Project {
        id: "table",
        name: "Data table",
        owner: "Iris",
        status: Status::Active,
        score: 91,
    },
    Project {
        id: "virtual",
        name: "Virtual lists",
        owner: "Noah",
        status: Status::Active,
        score: 88,
    },
    Project {
        id: "a11y",
        name: "Accessibility",
        owner: "Mina",
        status: Status::Review,
        score: 84,
    },
    Project {
        id: "editor",
        name: "Editor widget",
        owner: "Arun",
        status: Status::Paused,
        score: 76,
    },
];
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Project,
    Owner,
    Status,
    Score,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TableState {
    pub query: String,
    pub sort: Sort,
    pub descending: bool,
    pub selected: BTreeSet<String>,
}
impl Default for TableState {
    fn default() -> Self {
        Self {
            query: String::new(),
            sort: Sort::Score,
            descending: true,
            selected: BTreeSet::new(),
        }
    }
}
impl TableState {
    pub fn sort_by(&mut self, column: Sort) {
        if self.sort == column {
            self.descending = !self.descending;
        } else {
            self.sort = column;
            self.descending = false;
        }
    }
    pub fn visible(&self) -> Vec<&'static Project> {
        self.filtered(None)
    }
    fn visible_localized(&self, localizer: &dyn plico::Localizer) -> Vec<&'static Project> {
        self.filtered(Some(localizer))
    }
    fn filtered(&self, localizer: Option<&dyn plico::Localizer>) -> Vec<&'static Project> {
        let query = self.query.trim().to_lowercase();
        let mut rows: Vec<_> = PROJECTS
            .iter()
            .filter(|p| {
                query.is_empty()
                    || [p.name, p.owner, p.status.name()]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&query))
                    || p.score.to_string().contains(&query)
                    || localizer.is_some_and(|l| p.status.label(l).to_lowercase().contains(&query))
            })
            .collect();
        rows.sort_by(|a, b| {
            let order = match self.sort {
                Sort::Project => a.name.cmp(b.name),
                Sort::Owner => a.owner.cmp(b.owner),
                Sort::Status => a.status.name().cmp(b.status.name()),
                Sort::Score => a.score.cmp(&b.score),
            };
            let order = if self.descending {
                order.reverse()
            } else {
                order
            };
            order.then_with(|| a.id.cmp(b.id))
        });
        rows
    }
    /// Select only the current filtered set; hidden selections remain untouched.
    pub fn select_visible(&mut self, checked: bool) {
        self.select_rows(&self.visible(), checked);
    }
    fn select_rows(&mut self, rows: &[&Project], checked: bool) {
        for project in rows {
            if checked {
                self.selected.insert(project.id.into());
            } else {
                self.selected.remove(project.id);
            }
        }
    }
}

// One track definition drives headers and rows, even when labels change language.
const COLUMNS: [Track; 4] = [
    minmax(TrackSize::Px(0.), TrackSize::Fr(2.4)),
    minmax(TrackSize::Px(0.), TrackSize::Fr(1.)),
    minmax(TrackSize::Px(0.), TrackSize::Fr(1.2)),
    minmax(TrackSize::Px(56.), TrackSize::Fr(0.7)),
];
