use super::{Error, LayoutSnafu, Result, Widgets};
use plico::{Engine, Entity, Kind, NodeRef, Theme};
use ratatui::{
    buffer::Buffer,
    layout::Rect as CellRect,
    style::{Color, Modifier, Style},
    widgets::{Paragraph, Widget},
};
use snafu::ResultExt;
use taffy::prelude::*;
use unicode_width::UnicodeWidthStr;

struct Region {
    entity: Entity,
    layout: NodeId,
    children: Vec<Region>,
}

impl Region {
    fn build(
        engine: &Engine,
        tree: &mut TaffyTree<Size<f32>>,
        node: NodeRef<'_>,
        viewport: CellRect,
    ) -> Result<Self> {
        if !matches!(
            node.kind,
            Kind::Root | Kind::Row | Kind::Column | Kind::Text
        ) {
            return Err(Error::Unsupported { kind: node.kind });
        }
        let mut style = plico::taffy_layout::style(node.kind, node.style, node.grid);
        if node.kind == Kind::Root {
            style.size = Size {
                width: length(f32::from(viewport.width)),
                height: length(f32::from(viewport.height)),
            };
        }
        let children: Vec<_> = node
            .children
            .iter()
            .map(|&id| {
                Self::build(
                    engine,
                    tree,
                    engine.node(id).expect("committed child"),
                    viewport,
                )
            })
            .collect::<Result<_>>()?;
        let layout = if node.kind == Kind::Text {
            let size = Size {
                width: node
                    .content
                    .lines()
                    .map(UnicodeWidthStr::width)
                    .max()
                    .unwrap_or(0) as f32,
                height: node.content.lines().count().max(1) as f32,
            };
            tree.new_leaf_with_context(style, size)
        } else {
            let children: Vec<_> = children.iter().map(|child| child.layout).collect();
            tree.new_with_children(style, &children)
        }
        .context(LayoutSnafu)?;
        Ok(Self {
            entity: node.entity,
            layout,
            children,
        })
    }

    fn draw(
        self,
        engine: &Engine,
        tree: &TaffyTree<Size<f32>>,
        buffer: &mut Buffer,
        widgets: &mut Widgets<'_>,
        origin: [f32; 2],
        clip: CellRect,
    ) -> Result<()> {
        let layout = tree.layout(self.layout).context(LayoutSnafu)?;
        let x = origin[0] + layout.location.x;
        let y = origin[1] + layout.location.y;
        let area = intersect(x, y, layout.size.width, layout.size.height, clip);
        if area.is_empty() {
            return Ok(());
        }
        let node = engine.node(self.entity).expect("committed layout");
        if let Some(color) = node.style.background {
            buffer.set_style(area, Style::default().bg(ink(engine.theme(), color)));
        }
        if node.kind == Kind::Text {
            let foreground = ink(engine.theme(), node.style.foreground);
            let style = Style::default().fg(foreground);
            let style = if node.style.font_weight >= 600 {
                style.add_modifier(Modifier::BOLD)
            } else {
                style
            };
            let align = match node.style.text_align {
                Some(plico::Align::Center) => ratatui::layout::Alignment::Center,
                Some(plico::Align::End) => ratatui::layout::Alignment::Right,
                _ => ratatui::layout::Alignment::Left,
            };
            let content = intersect(
                x + layout.border.left + layout.padding.left,
                y + layout.border.top + layout.padding.top,
                layout.size.width
                    - layout.border.left
                    - layout.border.right
                    - layout.padding.left
                    - layout.padding.right,
                layout.size.height
                    - layout.border.top
                    - layout.border.bottom
                    - layout.padding.top
                    - layout.padding.bottom,
                area,
            );
            Paragraph::new(node.content)
                .style(style)
                .alignment(align)
                .render(content, buffer);
        }
        if let Some(widget) = widgets.painters.remove(&self.entity) {
            if widgets.focusable.contains(&self.entity) {
                widgets.visible_focus.push(self.entity);
            }
            widget(area, buffer);
        }
        for child in self.children {
            let clip = if node.style.clip { area } else { clip };
            child.draw(engine, tree, buffer, widgets, [x, y], clip)?;
        }
        Ok(())
    }
}

fn intersect(x: f32, y: f32, width: f32, height: f32, clip: CellRect) -> CellRect {
    let left = x
        .round()
        .clamp(f32::from(clip.left()), f32::from(clip.right())) as u16;
    let top = y
        .round()
        .clamp(f32::from(clip.top()), f32::from(clip.bottom())) as u16;
    let right = (x + width)
        .round()
        .clamp(f32::from(left), f32::from(clip.right())) as u16;
    let bottom = (y + height)
        .round()
        .clamp(f32::from(top), f32::from(clip.bottom())) as u16;
    CellRect::new(left, top, right - left, bottom - top)
}

fn ink(theme: Theme, color: plico::Color) -> Color {
    let rgb = theme.resolve(color);
    Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub(super) fn paint(
    engine: &Engine,
    viewport: CellRect,
    buffer: &mut Buffer,
    widgets: &mut Widgets<'_>,
) -> Result<()> {
    let mut tree = TaffyTree::new();
    let root = Region::build(
        engine,
        &mut tree,
        engine.node(engine.root()).expect("root"),
        viewport,
    )?;
    tree.compute_layout_with_measure(
        root.layout,
        Size {
            width: AvailableSpace::Definite(viewport.width.into()),
            height: AvailableSpace::Definite(viewport.height.into()),
        },
        |input, _, context, style| {
            taffy::compute_leaf_layout(
                input,
                style,
                |_, _| 0.,
                |known, _| {
                    let size = context.copied().unwrap_or(Size::ZERO);
                    Size {
                        width: known.width.unwrap_or(size.width),
                        height: known.height.unwrap_or(size.height),
                    }
                },
            )
        },
    )
    .context(LayoutSnafu)?;
    root.draw(
        engine,
        &tree,
        buffer,
        widgets,
        [viewport.x.into(), viewport.y.into()],
        viewport,
    )
}
