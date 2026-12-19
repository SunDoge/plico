use super::*;
use rustc_hash::FxBuildHasher;
use std::hash::{BuildHasher, Hash, Hasher};

// Adapted from MyGO's content-based terminal row reuse (d331ca52a046eac661d590a3ba983946c2eee4ea).
// Keep at most the distinct rows in the current and previous paint, so terminal
// history and one-off output cannot grow the retained paint cache.
#[derive(Default)]
pub(crate) struct RowPaintCache {
    configuration: Option<Configuration>,
    ink: RowInk,
    rows: Vec<Arc<PaintedRow>>,
    next_rows: Vec<Arc<PaintedRow>>,
    by_key: FxHashMap<Arc<RowKey>, Arc<PaintedRow>>,
    key: RowKey,
    selection: Option<SelectionRange>,
    display_offset: usize,
}

// As in MyGO plugins/terminal/paint.go (492277acc), a repeated shape
// should not allocate its text again. Keep a small direct-mapped working
// set per terminal. Rows with new sequence numbers still share most cells.
#[derive(Default)]
pub(super) struct RowInk {
    pub scene: Scene,
    cells: Vec<Option<(CellShape, Arc<Scene>, f32)>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct CellShape {
    pub character: char,
    pub bold: bool,
    pub color: [u8; 4],
}

impl RowInk {
    pub(super) fn shape(
        &mut self,
        key: CellShape,
        build: impl FnOnce() -> (Arc<Scene>, f32),
    ) -> (Arc<Scene>, f32) {
        const SLOTS: usize = 512;
        if self.cells.is_empty() {
            self.cells.resize_with(SLOTS, || None);
        }
        let slot = &mut self.cells[FxBuildHasher.hash_one(key) as usize % SLOTS];
        if let Some((cached, scene, height)) = slot
            && *cached == key
        {
            return (scene.clone(), *height);
        }
        let (scene, height) = build();
        *slot = Some((key, scene.clone(), height));
        (scene, height)
    }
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
    columns: usize,
    device_scale: f64,
    text_generation: usize,
}

#[derive(Default, PartialEq, Eq)]
struct RowKey {
    content: RowContent,
    hash: u64,
}

impl Hash for RowKey {
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        hasher.write_u64(self.hash);
    }
}

#[derive(Default, PartialEq, Eq, Hash)]
struct RowContent {
    cells: Vec<CellKey>,
    styles: Vec<StyleRun>,
    combining: Vec<char>,
    snapped_row: Option<usize>,
}

#[derive(PartialEq, Eq, Hash)]
struct CellKey {
    content: u64,
    combining_end: usize,
    selected: bool,
}

#[derive(PartialEq, Eq, Hash)]
struct StyleRun {
    start: usize,
    style: Style,
}

struct PaintedRow {
    key: Arc<RowKey>,
    scene: Scene,
    row: usize,
}

impl PaintedRow {
    fn append_at(&self, scene: &mut Scene, row: usize, line_height: f32) {
        let y = |index| f64::from(index as f32 * line_height);
        scene.append_cached_scene(
            self.scene.clone(),
            Affine::translate((0.0, y(row) - y(self.row))),
        );
    }
}

impl RowPaintCache {
    pub(super) fn draw_rows(
        &mut self,
        widget: &mut TerminalWidget,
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
            columns: widget.size.columns,
            device_scale: context.device_scale,
            text_generation: context.text.cache_generation(),
        };
        if self.configuration.as_ref() != Some(&configuration) {
            self.rows.clear();
            self.ink.cells.clear();
            self.configuration = Some(configuration);
        }

        let fractional_height =
            (f64::from(widget.line_height) * context.device_scale).fract() != 0.0;
        let same_viewport =
            self.display_offset == display_offset && self.rows.len() == widget.visible_rows.len();
        let cells_changed = widget.visible_rows.iter().any(|row| row.dirty);
        if same_viewport && !cells_changed && self.selection == selection {
            for (row, painted) in self.rows.iter().enumerate() {
                painted.append_at(context.scene, row, widget.line_height);
            }
            return;
        }
        let mut indexed = false;
        for (row, source) in widget.visible_rows.iter().enumerate() {
            let line = Line(row as i32 - display_offset as i32);
            let row_selection = selection_on_row(selection, line);
            let selection_changed = row_selection != selection_on_row(self.selection, line);
            // Rio may refresh shared extras while copying a different row.
            let extras_changed = cells_changed && source.has_extras;
            let painted = if same_viewport && !source.dirty && !extras_changed && !selection_changed
            {
                self.rows[row].clone()
            } else {
                self.key
                    .content
                    .read(widget, row_selection, line, row, fractional_height);
                self.key.hash = FxBuildHasher.hash_one(&self.key.content);
                if !indexed {
                    // A status refresh can rewrite identical cells. Check the
                    // retained slot before indexing every row for moved content.
                    if same_viewport
                        && self.rows[row].key.hash == self.key.hash
                        && self.rows[row].key.content == self.key.content
                    {
                        let painted = &self.rows[row];
                        painted.append_at(context.scene, row, widget.line_height);
                        self.next_rows.push(painted.clone());
                        continue;
                    }
                    self.by_key
                        .extend(self.rows.iter().map(|row| (row.key.clone(), row.clone())));
                    indexed = true;
                }
                if let Some(painted) = self.by_key.get(&self.key) {
                    painted.clone()
                } else {
                    let mut scene = Scene::new();
                    widget.draw_row(
                        &mut RowPaintContext {
                            span: None,
                            scene: &mut scene,
                            text: context.text,
                            colors: context.colors,
                            default_background: context.default_background,
                            device_scale: context.device_scale,
                        },
                        &mut self.ink,
                        selection,
                        display_offset,
                        row,
                    );
                    let key = Arc::new(std::mem::take(&mut self.key));
                    let painted = Arc::new(PaintedRow {
                        key: key.clone(),
                        scene,
                        row,
                    });
                    self.by_key.insert(key, painted.clone());
                    painted
                }
            };
            painted.append_at(context.scene, row, widget.line_height);
            self.next_rows.push(painted);
        }
        self.by_key.clear();
        self.rows.clear();
        std::mem::swap(&mut self.rows, &mut self.next_rows);
        self.selection = selection;
        self.display_offset = display_offset;
        // `snapshot_frame` can copy newer rows before the next paint. Their
        // dirty flags stay set until the retained row cache has consumed them.
        for row in &mut widget.visible_rows {
            row.dirty = false;
        }
    }
}

impl RowContent {
    fn read(
        &mut self,
        widget: &TerminalWidget,
        selection: Option<SelectionRange>,
        line: Line,
        row: usize,
        fractional_height: bool,
    ) {
        self.cells.clear();
        self.styles.clear();
        self.combining.clear();
        self.snapped_row = None;
        let source = &widget.visible_rows[row].inner;
        let source = &source[..source.len().min(widget.size.columns)];
        let styles = &widget.visible_styles[row];
        let count = painted_columns(source, selection);
        // Most terminal output has long runs of the same style. Keep the
        // resolved style only at each change, including resets to default.
        let mut prior_style = Style::default();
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
            if style != prior_style {
                self.styles.push(StyleRun {
                    start: column,
                    style,
                });
                prior_style = style;
            }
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
                combining_end: self.combining.len(),
                selected,
            });
        }
    }
}

// Shape each cell independently to preserve the terminal grid, then submit
// contiguous runs together. Never cross decorations.
// Only translation along the baseline may differ between matching runs.
pub(super) fn batch_row(scene: &mut Scene, ink: &mut Scene) {
    use plico_renderer::PaintCommand::GlyphRun;
    let mut runs = ink.commands.drain(..).peekable();
    let mut glyphs = Vec::new();
    while let Some(mut cmd) = runs.next() {
        if let GlyphRun {
            font,
            font_size,
            hint,
            normalized_coords,
            embolden,
            style,
            brush,
            brush_alpha,
            transform,
            glyph_transform,
            offset: motion,
            glyphs: original,
        } = &mut cmd
        {
            let [a, b, c, d, x, y] = transform.as_coeffs();
            while let Some(GlyphRun {
                font: next_font,
                font_size: size,
                hint: next_hint,
                normalized_coords: coords,
                embolden: bold,
                style: next_style,
                brush: next_brush,
                brush_alpha: alpha,
                transform: next,
                glyph_transform: local,
                offset: next_motion,
                glyphs: more,
            }) = runs.peek()
            {
                let [aa, bb, cc, dd, xx, yy] = next.as_coeffs();
                if b != 0.
                    || c != 0.
                    || a <= 0.
                    || [a, b, c, d, y] != [aa, bb, cc, dd, yy]
                    || motion != next_motion
                    || next_font != font
                    || size != font_size
                    || next_hint != hint
                    || coords != normalized_coords
                    || bold != embolden
                    || next_style != style
                    || next_brush != brush
                    || alpha != brush_alpha
                    || local != glyph_transform
                {
                    break;
                }
                let offset = (xx - x) / a;
                // Bound the raster width even on very wide or sparse rows.
                if offset.abs() > 1024. {
                    break;
                }
                if glyphs.is_empty() {
                    glyphs.extend_from_slice(original);
                }
                glyphs.extend(more.iter().map(|glyph| plico_renderer::Glyph {
                    x: (f64::from(glyph.x) + offset) as f32,
                    ..*glyph
                }));
                runs.next();
            }
            if !glyphs.is_empty() {
                *original = Arc::from(glyphs.as_slice());
                glyphs.clear();
            }
        }
        scene.commands.push(cmd);
    }
}

#[cfg(test)]
mod tests;
