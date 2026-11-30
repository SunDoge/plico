//! History entries and titles, following MyGO ui/router.go at 74c3f26d.
use super::Router;
use std::sync::Arc;

impl<Route: Copy + Eq> Router<Route> {
    /// Navigate to `route`, pushing the previous route onto the history.
    /// Navigating to the current route is a no-op.
    pub fn go(&mut self, route: Route) {
        if route == self.current {
            return;
        }
        self.ensure_page_ids();
        // A forward history exists only until the next navigation.
        let id = self.allocate_page_id();
        let page_ids = Arc::make_mut(&mut self.runtime.page_ids);
        self.history.truncate(self.cursor + 1);
        self.titles.truncate(self.cursor + 1);
        page_ids.truncate(self.cursor + 1);
        if self.history.len() >= self.limit {
            // Evicting the oldest entry shifts indices down by one; pushing
            // the new route at the tail shifts the current entry back up.
            // The two cancel, so the cursor is already correct.
            self.history.remove(0);
            if !self.titles.is_empty() {
                self.titles.remove(0);
            }
            page_ids.remove(0);
        } else {
            self.cursor += 1;
        }
        self.history.push(route);
        page_ids.push(id);
        self.current = route;
        self.navigated(1);
    }
    /// Navigate to `route` replacing the current history entry: the previous
    /// route is not reachable through `back`. Redirects and detail pages
    /// that should not stack use this.
    pub fn replace(&mut self, route: Route) {
        if route == self.current {
            return;
        }
        self.ensure_page_ids();
        self.history[self.cursor] = route;
        if let Some(title) = self.titles.get_mut(self.cursor) {
            title.clear();
        }
        let id = self.allocate_page_id();
        Arc::make_mut(&mut self.runtime.page_ids)[self.cursor] = id;
        self.current = route;
        self.navigated(0);
    }
    /// Title of the current history entry, as last supplied by its page.
    pub fn title(&self) -> Option<&str> {
        self.entry_title(self.cursor)
    }

    /// Name this visit for its page landmark, navigation announcements and history menus.
    /// An empty title clears the name. Different visits to the same route can have different titles.
    pub fn set_title(&mut self, title: &str) {
        if self.title().unwrap_or_default() == title {
            return;
        }
        if self.titles.len() <= self.cursor {
            self.titles.resize_with(self.cursor + 1, String::new);
        }
        title.clone_into(&mut self.titles[self.cursor]);
    }

    fn entry_title(&self, index: usize) -> Option<&str> {
        self.titles
            .get(index)
            .map(String::as_str)
            .filter(|title| !title.is_empty())
    }

    /// Set a fallback label for history entries without an explicit title.
    /// Without a formatter, entries are numbered in history order.
    pub fn set_history_label(&mut self, label: fn(Route) -> String) {
        self.history_label = Some(label);
    }

    pub(crate) fn history_menu(&mut self, forward: bool) -> Vec<crate::ContextMenuItem> {
        self.ensure_page_ids();
        (1..=15)
            .map_while(|distance| {
                let index = if forward {
                    self.cursor.checked_add(distance)
                } else {
                    self.cursor.checked_sub(distance)
                }?;
                let &route = self.history.get(index)?;
                let label = self
                    .entry_title(index)
                    .map(str::to_owned)
                    .or_else(|| self.history_label.map(|f| f(route)))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Page {}", index + 1));
                Some(crate::ContextMenuItem::Item {
                    id: self.runtime.page_ids[index].to_string(),
                    label,
                    enabled: true,
                    checked: false,
                })
            })
            .collect()
    }

    pub(crate) fn visit_history_entry(&mut self, id: u64) {
        if let Some(index) = self.runtime.page_ids.iter().position(|&entry| entry == id) {
            self.move_to(index);
        }
    }

    fn move_to(&mut self, index: usize) -> Route {
        if index != self.cursor {
            let direction = if index < self.cursor { -1 } else { 1 };
            self.cursor = index;
            self.current = self.history[index];
            self.navigated(direction);
        }
        self.current
    }

    /// Move through existing history in a single transition. Negative offsets go
    /// back, positive offsets go forward, and offsets beyond either end stop there.
    pub fn go_by(&mut self, offset: isize) -> Route {
        let index = self
            .cursor
            .saturating_add_signed(offset)
            .min(self.history.len().saturating_sub(1));
        self.move_to(index)
    }

    /// Step back one entry, stopping at the oldest entry.
    pub fn back(&mut self) -> Route {
        self.go_by(-1)
    }

    /// Step forward one entry, stopping at the newest entry.
    pub fn forward(&mut self) -> Route {
        self.go_by(1)
    }
    /// Whether `back` would move.
    pub fn can_back(&self) -> bool {
        self.cursor > 0
    }
    /// Whether `forward` would move.
    pub fn can_forward(&self) -> bool {
        self.cursor + 1 < self.history.len()
    }
}
