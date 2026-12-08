use std::hash::Hash;

use plico::{Align, Color};
use plico_tree::{
    BoxConstraints, DirtyFlags, LayoutCx, PaintCx, Scene, Size, Ui, Widget, WidgetSpec, key::Key,
};
use ratatui::{
    buffer::Buffer,
    layout::{Alignment, Rect},
    style::{Modifier, Style},
    widgets::{Paragraph, Widget as _},
};
use unicode_width::UnicodeWidthStr;

/// Text measured in terminal cells, including wide characters and explicit line breaks.
pub fn text(value: impl Into<String>) -> Text {
    Text {
        key: None,
        value: value.into(),
        color: Color::Foreground,
        weight: 400,
        shrink: 1.,
        align: Align::Start,
    }
}

pub struct Text {
    key: Option<Key>,
    value: String,
    color: Color,
    weight: u16,
    shrink: f32,
    align: Align,
}

impl Text {
    pub fn key(mut self, key: impl Hash) -> Self {
        self.key = Some(Key::of(key));
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = color;
        self
    }

    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    pub fn shrink(mut self, shrink: f32) -> Self {
        self.shrink = shrink;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn show(self, ui: &mut Ui<'_>) {
        ui.widget(self);
    }

    pub(crate) fn draw(&self, theme: plico::Theme, area: Rect, buffer: &mut Buffer) {
        let mut style = Style::default().fg(super::paint::ink(theme, self.color));
        if self.weight >= 600 {
            style = style.add_modifier(Modifier::BOLD);
        }
        let alignment = match self.align {
            Align::Center => Alignment::Center,
            Align::End => Alignment::Right,
            _ => Alignment::Left,
        };
        Paragraph::new(self.value.as_str())
            .style(style)
            .alignment(alignment)
            .render(area, buffer);
    }
}

impl WidgetSpec for Text {
    type Widget = Self;
    type Response = ();

    fn explicit_key(&self) -> Option<Key> {
        self.key
    }

    fn mount(self) -> (Self, ()) {
        (self, ())
    }

    fn update(self, widget: &mut Self) -> (DirtyFlags, ()) {
        let dirty = if self.value != widget.value || self.shrink != widget.shrink {
            DirtyFlags::LAYOUT | DirtyFlags::PAINT
        } else if self.color != widget.color
            || self.weight != widget.weight
            || self.align != widget.align
        {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::empty()
        };
        *widget = self;
        (dirty, ())
    }
}

impl Widget for Text {
    fn taffy_style(&self) -> taffy::Style {
        taffy::Style {
            flex_shrink: self.shrink,
            ..taffy::Style::DEFAULT
        }
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: BoxConstraints) -> Size {
        let width = self
            .value
            .lines()
            .map(UnicodeWidthStr::width)
            .max()
            .unwrap_or(0);
        constraints.constrain(Size::new(
            width as f32,
            self.value.lines().count().max(1) as f32,
        ))
    }

    fn paint(&self, _cx: &mut PaintCx<'_>, _scene: &mut Scene) {}

    plico_tree::impl_widget_any!();
}
