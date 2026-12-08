//! An experimental adapter for placing unmodified Ratatui widgets in Plico layouts.
#[cfg(feature = "crossterm")]
pub mod crossterm;
mod focus;
mod paint;
mod text;
pub use text::{Text, text};

use plico::KeyEvent;
use plico_renderer::TextContext;
use plico_tree::{
    NodeId, Size, Tree, Ui,
    widgets::{Flex, column},
};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    widgets::{StatefulWidget, Widget},
};
use snafu::Snafu;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Terminal declaration contains {count} duplicate widget keys"))]
    DuplicateKeys { count: usize },
}

type Result<T> = std::result::Result<T, Error>;
type Paint<'frame> = Box<dyn FnOnce(Rect, &mut Buffer) + 'frame>;

/// Widgets registered during one declaration pass. Values may borrow the application's state.
#[derive(Default)]
pub struct Widgets<'frame> {
    painters: HashMap<NodeId, Paint<'frame>>,
    focusable: HashSet<NodeId>,
    visible_focus: Vec<NodeId>,
    focused: Option<NodeId>,
    keys: HashMap<NodeId, Vec<KeyEvent>>,
}

impl<'frame> Widgets<'frame> {
    /// Give a Ratatui widget a place in the retained cell layout.

    pub fn widget(&mut self, ui: &mut Ui<'_>, region: Flex, widget: impl Widget + 'frame) {
        let (id, _) = region.show_id(ui, |_| {});
        self.painters
            .insert(id, Box::new(|area, buffer| widget.render(area, buffer)));
    }

    /// Render the original Ratatui widget with the caller's state.

    pub fn stateful<W>(
        &mut self,
        ui: &mut Ui<'_>,
        region: Flex,
        widget: W,
        state: &'frame mut W::State,
    ) where
        W: StatefulWidget + 'frame,
    {
        let (id, _) = region.show_id(ui, |_| {});
        self.painters.insert(
            id,
            Box::new(|area, buffer| widget.render(area, buffer, state)),
        );
    }

    /// Declare one terminal Tab stop and read keys routed to its stable layout identity.

    pub fn focusable(&mut self, ui: &mut Ui<'_>, region: Flex) -> FocusedWidget<'_, 'frame> {
        let (id, slot) = region.show_id(ui, |_| {});
        FocusedWidget {
            id,
            enabled: slot.response.enabled(),
            widgets: self,
        }
    }
}

/// A focusable region that can host either kind of Ratatui widget.
#[must_use]
pub struct FocusedWidget<'ui, 'frame> {
    id: NodeId,
    enabled: bool,
    widgets: &'ui mut Widgets<'frame>,
}

impl<'frame> FocusedWidget<'_, 'frame> {
    pub fn focused(&self) -> bool {
        self.enabled && self.widgets.focused == Some(self.id)
    }

    /// Keys addressed to this region since the last draw, in arrival order.
    pub fn keys(&self) -> &[KeyEvent] {
        if self.enabled {
            self.widgets.keys.get(&self.id).map_or(&[], Vec::as_slice)
        } else {
            &[]
        }
    }

    pub fn render(self, widget: impl Widget + 'frame) {
        self.paint(|area, buffer| widget.render(area, buffer));
    }

    pub fn render_stateful<W>(self, widget: W, state: &'frame mut W::State)
    where
        W: StatefulWidget + 'frame,
    {
        self.paint(|area, buffer| widget.render(area, buffer, state));
    }

    fn paint(self, paint: impl FnOnce(Rect, &mut Buffer) + 'frame) {
        if self.enabled {
            self.widgets.focusable.insert(self.id);
        }
        self.widgets.painters.insert(self.id, Box::new(paint));
    }
}

/// Retains Plico declaration state between draws. Ratatui owns the terminal buffer and diff.
#[derive(Default)]
pub struct TerminalUi {
    tree: Tree,
    text: TextContext,
    focus: focus::Focus,
}

impl TerminalUi {
    /// Traverse on plain Tab or Shift+Tab. Other keys go to the current focus.
    /// Draw after each input event so the next event sees the updated layout.
    pub fn dispatch_key(&mut self, key: KeyEvent) -> bool {
        self.focus.dispatch(key)
    }

    /// Declare a cell-sized layout and paint it into the current Ratatui frame.
    pub fn draw<'frame>(
        &mut self,
        frame: &mut Frame<'_>,
        view: impl FnOnce(&mut Ui<'_>, &mut Widgets<'frame>),
    ) -> Result<()> {
        let area = frame.area();
        if area.is_empty() {
            return Ok(());
        }
        let viewport = Size::new(area.width.into(), area.height.into());
        self.tree.set_viewport(viewport);
        let mut widgets = Widgets {
            focused: self.focus.active,
            keys: std::mem::take(&mut self.focus.pending),
            ..Widgets::default()
        };
        let stats = self.tree.declare(|ui| {
            column().size_full().show(ui, |ui| view(ui, &mut widgets));
        });
        if stats.duplicate_keys != 0 {
            return Err(Error::DuplicateKeys {
                count: stats.duplicate_keys,
            });
        }
        self.tree.layout(&mut self.text, viewport);
        paint::draw(
            &self.tree,
            self.tree.root(),
            area,
            frame.buffer_mut(),
            &mut widgets,
        );
        self.focus.commit(widgets.visible_focus);
        Ok(())
    }
}
