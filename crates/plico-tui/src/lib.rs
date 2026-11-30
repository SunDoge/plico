//! An experimental adapter for placing unmodified Ratatui widgets in Plico layouts.
mod layout;

use plico::{Engine, Entity, Kind, Layout, UiContext};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    widgets::{StatefulWidget, Widget},
};
use snafu::{ResultExt, Snafu};
use std::collections::HashMap;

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

    fn mount(&mut self, region: Layout<'_, '_>, paint: impl FnOnce(Rect, &mut Buffer) + 'frame) {
        let entity = region.children(|cx| cx.layout_entity()).inner;
        self.painters.insert(entity, Box::new(paint));
    }
}

/// Retains Plico declaration state between draws. Ratatui owns the terminal buffer and diff.
#[derive(Default)]
pub struct TerminalUi {
    engine: Engine,
}

impl TerminalUi {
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
        let mut widgets = Widgets::default();
        self.engine
            .frame_declarations(|cx| view(cx, &mut widgets))
            .context(DeclarationSnafu)?;
        layout::paint(&self.engine, area, frame.buffer_mut(), widgets)
    }
}
