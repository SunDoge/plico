use super::*;

// Adapted from MyGO's content-based terminal row reuse (d331ca52a046eac661d590a3ba983946c2eee4ea).
// Keep at most the distinct rows in the current and previous paint, so terminal
// history and one-off output cannot grow the retained paint cache.
#[derive(Default)]
pub(crate) struct RowPaintCache {
    configuration: Option<Configuration>,
    previous: FxHashMap<RowKey, PaintedRow>,
    next: FxHashMap<RowKey, PaintedRow>,
    key: RowKey,
}

#[derive(PartialEq)]
struct Configuration {
    colors: TermColors,
    foreground: TerminalColor,
    background: TerminalColor,
    selection_foreground: Option<TerminalColor>,
    selection_background: TerminalColor,
    font_family: Arc<str>,
    font_size: f32,
    cell_width: f32,
    line_height: f32,
    device_scale: f64,
    text_generation: usize,
}

#[derive(Default, PartialEq, Eq, Hash)]
struct RowKey {
    cells: Vec<CellKey>,
    combining: Vec<char>,
    snapped_row: Option<usize>,
}

#[derive(PartialEq, Eq, Hash)]
struct CellKey {
    content: u64,
    style: Style,
    combining_end: usize,
    selected: bool,
}

#[derive(Clone)]
struct PaintedRow {
    scene: Scene,
    row: usize,
}

impl RowPaintCache {
    pub(super) fn draw_rows(
        &mut self,
        widget: &TerminalWidget,
        context: &mut RowPaintContext<'_>,
        selection: Option<SelectionRange>,
        display_offset: usize,
    ) {
        let configuration = Configuration {
            colors: *context.colors,
            foreground: widget.theme_foreground,
            background: widget.theme_background,
            selection_foreground: widget.selection_foreground,
            selection_background: widget.selection_background,
            font_family: widget.font_family.clone(),
            font_size: widget.font_size,
            cell_width: widget.cell_width,
            line_height: widget.line_height,
            device_scale: context.device_scale,
            text_generation: context.text.cache_generation(),
        };
        if self.configuration.as_ref() != Some(&configuration) {
            self.previous.clear();
            self.configuration = Some(configuration);
        }

        let fractional_height =
            (f64::from(widget.line_height) * context.device_scale).fract() != 0.0;
        for row in 0..widget.visible_rows.len() {
            self.key
                .read(widget, selection, display_offset, row, fractional_height);
            let painted = if let Some(painted) = self.next.get(&self.key) {
                painted
            } else {
                let (key, painted) = self.previous.remove_entry(&self.key).unwrap_or_else(|| {
                    let mut scene = Scene::new();
                    widget.draw_row(
                        &mut RowPaintContext {
                            scene: &mut scene,
                            text: context.text,
                            colors: context.colors,
                            default_background: context.default_background,
                            device_scale: context.device_scale,
                        },
                        selection,
                        display_offset,
                        row,
                    );
                    let key = std::mem::take(&mut self.key);
                    (key, PaintedRow { scene, row })
                });
                self.next.entry(key).or_insert(painted)
            };
            let y = |index| f64::from(index as f32 * widget.line_height);
            context.scene.append_cached_scene(
                painted.scene.clone(),
                Affine::translate((0.0, y(row) - y(painted.row))),
            );
        }
        self.previous.clear();
        std::mem::swap(&mut self.previous, &mut self.next);
    }
}

impl RowKey {
    fn read(
        &mut self,
        widget: &TerminalWidget,
        selection: Option<SelectionRange>,
        display_offset: usize,
        row: usize,
        fractional_height: bool,
    ) {
        self.cells.clear();
        self.combining.clear();
        self.snapped_row = None;
        let source = &widget.visible_rows[row].inner;
        let source = &source[..source.len().min(widget.size.columns)];
        let styles = &widget.visible_styles[row];
        let line = Line(row as i32 - display_offset as i32);
        let selection =
            selection.filter(|selection| (selection.start.row..=selection.end.row).contains(&line));
        // Default trailing cells emit no commands unless a selection reaches them.
        let count = if selection.is_some() {
            source.len()
        } else {
            source
                .iter()
                .rposition(|square| *square != Square::default())
                .map_or(0, |last| last + 1)
        };
        for (column, mut square) in source[..count].iter().copied().enumerate() {
            let selected = selection.is_some_and(|selection| {
                selection_contains_square(selection, Pos::new(line, Column(column)), square)
            });
            let style = if square.content_tag() == ContentTag::Codepoint {
                if let Some(extras) = square
                    .extras_id()
                    .and_then(|id| widget.visible_extras.get(&id))
                {
                    self.combining.extend_from_slice(&extras.zerowidth);
                }
                // The IDs are local to the terminal grid. Compare the resolved
                // values even when an old row and a new row use the same IDs.
                square.set_style_id(0);
                square.set_extras_id(square.has_extras().then_some(1));
                styles.get(column).copied().unwrap_or_default()
            } else {
                Style::default()
            };
            // Cell backgrounds and box drawing snap their edges in device
            // pixels. At fractional line heights, the same shape can have a
            // different height or center on another row.
            if fractional_height
                && (selected
                    || square.content_tag() != ContentTag::Codepoint
                    || style.bg != AnsiColor::Named(NamedColor::Background)
                    || style.flags.contains(StyleFlags::INVERSE)
                    || matches!(square.c(), '\u{2500}'..='\u{259f}'))
            {
                self.snapped_row = Some(row);
            }
            self.cells.push(CellKey {
                content: square.raw(),
                style,
                combining_end: self.combining.len(),
                selected,
            });
        }
    }
}

#[cfg(test)]
mod tests;
