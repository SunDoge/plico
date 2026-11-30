//! An experimental adapter for placing unmodified Ratatui widgets in Plico layouts.
#[cfg(feature = "crossterm")]
pub mod crossterm;
mod focus;
mod layout;

use plico::{Engine, Entity, KeyEvent, Kind, Layout, UiContext};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    widgets::{StatefulWidget, Widget},
};
use snafu::{ResultExt, Snafu};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Snafu)]
pub enum Error {
    #[snafu(display("Plico declaration failed: {source}"))]
    Declaration { source: plico::FrameError },
    #[snafu(display("Terminal layout failed: {source}"))]
    Layout { source: taffy::TaffyError },
    #[snafu(display("The terminal experiment cannot render {kind:?}"))]
    Unsupported { kind: Kind },
}

type Result<T> = std::result::Result<T, Error>;
type Paint<'frame> = Box<dyn FnOnce(Rect, &mut Buffer) + 'frame>;

/// Widgets registered during one declaration pass. Values may borrow the application's state.
#[derive(Default)]
pub struct Widgets<'frame> {
    painters: HashMap<Entity, Paint<'frame>>,
    focusable: HashSet<Entity>,
    visible_focus: Vec<Entity>,
    focused: Option<Entity>,
    keys: HashMap<Entity, Vec<KeyEvent>>,
}

impl<'frame> Widgets<'frame> {
    /// Give a Ratatui widget a place in a Plico layout.
    pub fn widget(&mut self, region: Layout<'_, '_>, widget: impl Widget + 'frame) {
        self.mount(region, |area, buffer| widget.render(area, buffer));
    }

    /// Render the original Ratatui widget with the caller's state.
    pub fn stateful<W>(&mut self, region: Layout<'_, '_>, widget: W, state: &'frame mut W::State)
    where
        W: StatefulWidget + 'frame,
    {
        self.mount(region, |area, buffer| widget.render(area, buffer, state));
    }

    /// Declare one terminal Tab stop and read keys routed to its stable layout identity.
    pub fn focusable(&mut self, region: Layout<'_, '_>) -> FocusedWidget<'_, 'frame> {
        let slot = region.focus_target().children(|cx| cx.layout_entity());
        FocusedWidget {
            entity: slot.inner,
            enabled: slot.response.enabled(),
            widgets: self,
        }
    }

    fn mount(&mut self, region: Layout<'_, '_>, paint: impl FnOnce(Rect, &mut Buffer) + 'frame) {
        let entity = region.children(|cx| cx.layout_entity()).inner;
        self.painters.insert(entity, Box::new(paint));
    }
}

/// A focusable region that can host either kind of Ratatui widget.
#[must_use]
pub struct FocusedWidget<'ui, 'frame> {
    entity: Entity,
    enabled: bool,
    widgets: &'ui mut Widgets<'frame>,
}

impl<'frame> FocusedWidget<'_, 'frame> {
    pub fn focused(&self) -> bool {
        self.enabled && self.widgets.focused == Some(self.entity)
    }

    /// Keys addressed to this region since the last draw, in arrival order.
    pub fn keys(&self) -> &[KeyEvent] {
        if self.enabled {
            self.widgets
                .keys
                .get(&self.entity)
                .map_or(&[], Vec::as_slice)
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
            self.widgets.focusable.insert(self.entity);
        }
        self.widgets.painters.insert(self.entity, Box::new(paint));
    }
}

/// Retains Plico declaration state between draws. Ratatui owns the terminal buffer and diff.
#[derive(Default)]
pub struct TerminalUi {
    engine: Engine,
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
        view: impl FnOnce(&mut UiContext<'_>, &mut Widgets<'frame>),
    ) -> Result<()> {
        let area = frame.area();
        if area.is_empty() {
            return Ok(());
        }
        self.engine
            .set_viewport(area.width.into(), area.height.into())
            .context(DeclarationSnafu)?;
        self.engine
            .set_focus_state(self.focus.active, self.focus.active.is_some());
        let mut widgets = Widgets {
            focused: self.focus.active,
            keys: std::mem::take(&mut self.focus.pending),
            ..Widgets::default()
        };
        self.engine
            .frame_declarations(|cx| view(cx, &mut widgets))
            .context(DeclarationSnafu)?;
        layout::paint(&self.engine, area, frame.buffer_mut(), &mut widgets)?;
        self.focus.commit(widgets.visible_focus);
        self.engine
            .set_focus_state(self.focus.active, self.focus.active.is_some());
        Ok(())
    }
}
