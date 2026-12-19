//! Keep search outside the split layout so typing never resizes the PTY.
use super::*;
use plico_terminal::SearchStatus;

pub(super) struct Find {
    pane: Id,
    pub(super) focus: bool,
    query: String,
    last_step: Option<std::time::Duration>,
    pub(super) status: SearchStatus,
}

impl Find {
    pub(super) fn new(pane: Id) -> Self {
        Self {
            pane,
            focus: true,
            last_step: None,
            query: String::new(),
            status: SearchStatus::default(),
        }
    }
}

impl Workspace {
    pub(super) fn close_find(&mut self) {
        if let Some(find) = self.find.take()
            && let Some(pane) = self.panes.get_mut(&find.pane)
        {
            pane.terminal.borrow_mut().search("");
            pane.rev += 1;
        }
    }

    #[component]
    pub(super) fn find_panel(&mut self, ui: &mut Ui) {
        let Some(find) = &mut self.find else { return };
        let width = (ui.viewport_width() - 16.).clamp(0., 420.);
        let previous = find.status;
        let action = column()
            .absolute((ui.viewport_width() - width - 8.).max(0.), 6.)
            .width(width)
            .radius(8.)
            .clip(true)
            .background(Color::Surface)
            .show(ui, |ui| {
                let action = find_bar(
                    &mut find.query,
                    previous.selected.unwrap_or(0),
                    previous.total,
                )
                .placeholder("Find in terminal…")
                .request_focus(std::mem::take(&mut find.focus))
                .show(ui);
                if previous.searching {
                    text("Searching history…").font_size(12.).show(ui);
                } else if previous.truncated {
                    text("Showing the newest 50,000 matches")
                        .font_size(12.)
                        .show(ui);
                } else if previous.invalid {
                    text("Search too complex").font_size(12.).show(ui);
                }
                action
            })
            .inner;
        if action == Some(FindAction::Close) {
            self.close_find();
            self.focus = true;
            ui.request_rebuild();
            return;
        }
        let pane = self.panes.get_mut(&find.pane).expect("active search pane");
        let mut terminal = pane.terminal.borrow_mut();
        let changed = terminal.search_query() != find.query;
        if !changed && action.is_none() && previous.searching && find.last_step == Some(ui.now()) {
            ui.request_animation_frame();
            return;
        }
        find.last_step = Some(ui.now());
        find.status = terminal.search(&find.query);
        if let Some(direction) = action {
            find.status = terminal.select_search_match(direction == FindAction::Previous);
        }
        if find.status.searching {
            ui.request_animation_frame();
        }
        if changed || previous != find.status || action.is_some() {
            pane.rev += 1;
            ui.request_rebuild();
        }
    }
}
