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
        let key = match self {
            Self::Active => "table-active",
            Self::Review => "table-review",
            Self::Paused => "table-paused",
        };
        l.text(key, self.name())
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
const fn project(
    id: &'static str,
    name: &'static str,
    owner: &'static str,
    status: Status,
    score: u16,
) -> Project {
    Project {
        id,
        name,
        owner,
        status,
        score,
    }
}

pub const PROJECTS: [Project; 6] = [
    project("router", "Router", "Mina", Status::Active, 98),
    project("cache", "Resource cache", "Arun", Status::Review, 94),
    project("table", "Data table", "Iris", Status::Active, 91),
    project("virtual", "Virtual lists", "Noah", Status::Active, 88),
    project("a11y", "Accessibility", "Mina", Status::Review, 84),
    project("editor", "Editor widget", "Arun", Status::Paused, 76),
];
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Project,
    Owner,
    Status,
    Score,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, plico::Defaults)]
#[serde(default)]
pub struct TableState {
    pub query: String,
    #[initial(Sort::Score)]
    pub sort: Sort,
    #[initial(true)]
    pub descending: bool,
    pub selected: BTreeSet<String>,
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
