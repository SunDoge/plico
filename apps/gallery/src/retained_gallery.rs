//! Retained Gallery window and its migrated pages.

use plico_tree::{Theme, TreeView, Ui};

use crate::{
    Page, calendar::CalendarPage, data_table::TableState, retained_browser::ComponentBrowser,
    retained_controls::ControlsPage, retained_layout::LayoutPage, retained_lists::ListsPage,
    retained_shell::Shell, tree_view::TreePage, workspace::Workspace,
};

#[derive(Default)]
pub struct RetainedGallery {
    pub shell: Shell,
    pub workspace: Workspace,
    browser: ComponentBrowser,
    calendar: CalendarPage,
    controls: ControlsPage,
    layout: LayoutPage,
    lists: ListsPage,
    tree: TreePage,
    table: TableState,
}

impl TreeView for RetainedGallery {
    fn theme(&self) -> Theme {
        self.shell.theme()
    }

    fn show(&mut self, ui: &mut Ui<'_>) {
        self.shell.show(ui, |ui, page, language| match page {
            Page::Workspace => self.workspace.show_retained(ui, language),
            Page::ComponentBrowser => self.browser.show(ui, language),
            Page::Calendar => self.calendar.show(ui, language),
            Page::Controls => self.controls.show(ui, language),
            Page::Layout => self.layout.show(ui, language),
            Page::Lists => self.lists.show(ui, language),
            Page::TreeView => self.tree.show(ui, language),
            Page::DataTable => self.table.show_retained(ui, language),
            _ => {}
        });
    }
}
