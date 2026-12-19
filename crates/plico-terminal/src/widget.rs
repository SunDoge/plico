use super::*;

mod row_cache;

use crate::session::TerminalInputResult;
use plico_renderer::text::{TextContext, layout_text_styled};
use plico_renderer::{
    Widget, WidgetChanges, WidgetEventResult, WidgetImePurpose, WidgetImeState, WidgetStyle,
};
pub(super) use row_cache::RowPaintCache;

fn terminal_color_from_vello(color: Color) -> TerminalColor {
    let [r, g, b, a] = color.to_rgba8().to_u8_array();
    TerminalColor::rgba(r, g, b, a)
}

impl TerminalInputResult {
    fn into_widget(self) -> WidgetEventResult {
        match self {
            Self::Ignored => WidgetEventResult::IGNORED,
            Self::Handled => WidgetEventResult::HANDLED,
            Self::HandledConsumingText => WidgetEventResult::handled_consuming_key_text(),
            Self::Clipboard(
                plico_renderer::ClipboardRequest::Read
                | plico_renderer::ClipboardRequest::ReadIncludingEmpty,
            ) => WidgetEventResult::paste(),
            Self::Clipboard(plico_renderer::ClipboardRequest::Write(text)) => {
                WidgetEventResult::copy(text)
            }
            Self::Clipboard(plico_renderer::ClipboardRequest::WriteContent(content)) => {
                WidgetEventResult::copy_content(content)
            }
        }
    }
}

struct RowPaintContext<'a> {
    span: Option<(Rect, Color)>,
    scene: &'a mut Scene,
    text: &'a mut TextContext,
    colors: &'a TermColors,
    default_background: Color,
    device_scale: f64,
}

impl RowPaintContext<'_> {
    // As in MyGO's bgSpan, merge only touching cells of the same color.
    // Each edge was snapped independently, including at fractional scales.
    fn background(&mut self, rect: Rect, color: Color) {
        if let Some((prev, paint)) = &mut self.span
            && *paint == color
            && prev.x1 == rect.x0
        {
            prev.x1 = rect.x1;
        } else {
            self.flush_background();
            self.span = Some((rect, color));
        }
    }

    fn flush_background(&mut self) {
        if let Some((rect, color)) = self.span.take() {
            self.scene
                .fill(Fill::NonZero, Affine::IDENTITY, color, None, &rect);
        }
    }
}

fn selection_on_row(selection: Option<SelectionRange>, line: Line) -> Option<SelectionRange> {
    selection.filter(|selection| (selection.start.row..=selection.end.row).contains(&line))
}

fn painted_columns(cells: &[Square], selection: Option<SelectionRange>) -> usize {
    // The terminal background already covers default cells. A selection can
    // still paint them, and any styled blank keeps its nondefault square.
    if selection.is_some() {
        cells.len()
    } else {
        cells
            .iter()
            .rposition(|cell| *cell != Square::default())
            .map_or(0, |last| last + 1)
    }
}

fn cell_has_no_glyph(square: Square, character: char) -> bool {
    matches!(square.wide(), Wide::Spacer | Wide::LeadingSpacer)
        || character == '\0'
        || (character == ' ' && !square.has_extras())
        || character.is_control()
}

fn cell_font_weight(style: Style) -> f32 {
    if style.flags.contains(StyleFlags::BOLD) {
        700.0
    } else {
        400.0
    }
}

fn terminal_scene(width: f32, height: f32, background: Color) -> Scene {
    let mut scene = Scene::new();
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        background,
        None,
        &Rect::new(0.0, 0.0, width as f64, height as f64),
    );
    scene
}

impl TerminalWidget {
    fn update_font_metrics(&mut self, tcx: &mut TextContext) {
        if !self.metrics_dirty {
            return;
        }
        let layout = layout_text_styled(
            tcx,
            Arc::from("0"),
            self.font_size,
            400.0,
            false,
            None,
            Default::default(),
            [255, 255, 255, 255],
            Arc::from([]),
            Some(&self.font_family),
            None,
        );
        let line_height = self.explicit_line_height.map_or_else(
            || (layout.height() * 1.1).max(self.font_size),
            |line_height| line_height.max(self.font_size),
        );
        self.set_font_metrics(layout.width(), line_height);
    }

    fn draw_row(
        &self,
        context: &mut RowPaintContext<'_>,
        ink: &mut row_cache::RowInk,
        selection: Option<SelectionRange>,
        display_offset: usize,
        row_index: usize,
    ) {
        // Paint every cell background before any ink so a wide spacer cannot cover its glyph.
        let row = &self.visible_rows[row_index].inner;
        let cells = &row[..row.len().min(self.size.columns)];
        let line = Line(row_index as i32 - display_offset as i32);
        let selection = selection_on_row(selection, line);
        let y = row_index as f32 * self.line_height;
        for (column, &square) in cells[..painted_columns(cells, selection)]
            .iter()
            .enumerate()
        {
            let point = Pos::new(line, Column(column));
            let selected = selection
                .is_some_and(|selection| selection_contains_square(selection, point, square));
            let (character, style) = match square.content_tag() {
                ContentTag::Codepoint => (
                    square.c(),
                    self.visible_styles
                        .get(row_index)
                        .and_then(|styles| styles.get(column))
                        .copied()
                        .unwrap_or_default(),
                ),
                ContentTag::BgPalette => {
                    let background =
                        terminal_indexed_color(square.bg_palette_index(), context.colors);
                    self.draw_background_cell(
                        context,
                        column,
                        row_index,
                        Some(background),
                        selected,
                    );
                    continue;
                }
                ContentTag::BgRgb => {
                    let (red, green, blue) = square.bg_rgb();
                    self.draw_background_cell(
                        context,
                        column,
                        row_index,
                        Some(Color::from_rgb8(red, green, blue)),
                        selected,
                    );
                    continue;
                }
            };
            self.draw_codepoint_cell(
                context, ink, square, character, style, column, row_index, y, selected,
            );
        }
        context.flush_background();
        row_cache::batch_row(context.scene, &mut ink.scene);
    }

    fn draw_background_cell(
        &self,
        context: &mut RowPaintContext<'_>,
        column: usize,
        row: usize,
        background: Option<Color>,
        selected: bool,
    ) {
        if background.is_none() && !selected {
            return;
        }
        let rect = cell_fill_rect(
            column,
            row,
            self.cell_width,
            self.line_height,
            context.device_scale,
        );
        if let Some(color) = background {
            context.background(rect, color);
        }
        if selected {
            context.background(rect, vello_color(self.selection_background));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_codepoint_cell(
        &self,
        context: &mut RowPaintContext<'_>,
        ink: &mut row_cache::RowInk,
        square: Square,
        character: char,
        style: Style,
        column: usize,
        row: usize,
        y: f32,
        selected: bool,
    ) {
        let colors = context.colors;
        let device_scale = context.device_scale;
        let mut foreground = terminal_ansi_color(
            style.fg,
            true,
            colors,
            self.theme_foreground,
            self.theme_background,
        );
        let mut background = terminal_ansi_color(
            style.bg,
            false,
            colors,
            self.theme_foreground,
            self.theme_background,
        );
        if style.flags.contains(StyleFlags::INVERSE) {
            std::mem::swap(&mut foreground, &mut background);
        }
        self.draw_background_cell(
            context,
            column,
            row,
            (background != context.default_background).then_some(background),
            selected,
        );
        if style.flags.contains(StyleFlags::HIDDEN) {
            return;
        }
        if style.flags.contains(StyleFlags::DIM) {
            foreground = dim(foreground);
        }
        if selected && let Some(selection_foreground) = self.selection_foreground {
            foreground = vello_color(selection_foreground);
        }
        draw_cell_decorations(
            &mut ink.scene,
            column,
            y,
            self.cell_width,
            self.line_height,
            style,
            foreground,
            colors,
            self.theme_foreground,
            self.theme_background,
            selected
                .then_some(self.selection_foreground)
                .flatten()
                .map(vello_color),
        );
        if cell_has_no_glyph(square, character) {
            return;
        }

        if box_drawing::draw_box_drawing(
            &mut ink.scene,
            character,
            box_drawing::BoxCell {
                column,
                row,
                width: self.cell_width,
                height: self.line_height,
                device_scale,
            },
            foreground,
        ) {
            return;
        }

        let key = row_cache::CellShape {
            character,
            bold: style.flags.contains(StyleFlags::BOLD),
            color: foreground.to_rgba8().to_u8_array(),
        };
        let mut build = || {
            let tcx = &mut *context.text;
            let text: Arc<str> = if square.has_extras() {
                Arc::from(cell_text(
                    square,
                    square
                        .extras_id()
                        .and_then(|id| self.visible_extras.get(&id)),
                ))
            } else {
                Arc::from(&*character.encode_utf8(&mut [0; 4]))
            };
            let layout = layout_text_styled(
                tcx,
                text,
                self.font_size,
                cell_font_weight(style),
                false,
                None,
                Default::default(),
                key.color,
                Arc::from([]),
                Some(&self.font_family),
                None,
            );
            (
                tcx.glyph_scene_scaled(&layout, device_scale),
                layout.height(),
            )
        };
        // Combining marks live in Rio's extras table and can change independently.
        let (glyph_scene, height) = if square.has_extras() {
            build()
        } else {
            ink.shape(key, build)
        };
        let x = column as f64 * self.cell_width as f64;
        let text_y = y as f64 + ((self.line_height - height) * 0.5) as f64;
        let italic = if style.flags.contains(StyleFlags::ITALIC) {
            Affine::skew(-0.18, 0.0)
        } else {
            Affine::IDENTITY
        };
        ink.scene.append_scene(
            (*glyph_scene).clone(),
            Affine::translate((x, text_y)) * italic * Affine::scale(device_scale.recip()),
        );
    }

    fn draw_cursor(
        &self,
        scene: &mut Scene,
        cursor: &CursorState,
        display_offset: usize,
        colors: &TermColors,
    ) {
        if display_offset != 0 || !cursor.is_visible() || cursor.pos.row < 0 {
            return;
        }
        let x = cursor.pos.col.0 as f64 * self.cell_width as f64;
        let y = cursor.pos.row.0 as f64 * self.line_height as f64;
        let Some(visual) = cursor_visual(
            self.focused,
            self.cursor_on,
            cursor.content,
            x,
            y,
            self.cell_width as f64,
            self.line_height as f64,
        ) else {
            return;
        };
        let color = terminal_ansi_color(
            AnsiColor::Named(NamedColor::Cursor),
            true,
            colors,
            self.theme_foreground,
            self.theme_background,
        );
        match visual {
            CursorVisual::Filled(rect) => scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                color.with_alpha(0.43),
                None,
                &rect,
            ),
            CursorVisual::Hollow(rect) => {
                scene.stroke(&Stroke::new(1.0), Affine::IDENTITY, color, None, &rect);
            }
        }
    }

    fn draw_spawn_error(
        &self,
        scene: &mut Scene,
        text: &mut TextContext,
        width: f32,
        device_scale: f64,
    ) {
        let Some(error) = &self.spawn_error else {
            return;
        };
        let layout = layout_text_styled(
            text,
            Arc::from(format!("terminal: {error}")),
            13.0,
            400.0,
            false,
            None,
            Default::default(),
            [248, 113, 113, 255],
            Arc::from([]),
            Some(&self.font_family),
            Some(width),
        );
        scene.append_scene(
            (*text.glyph_scene_scaled(&layout, device_scale)).clone(),
            Affine::translate((4.0, 4.0)) * Affine::scale(device_scale.recip()),
        );
    }
}

impl Widget for TerminalWidget {
    fn measure(&mut self, cx: &mut plico_renderer::MeasureContext<'_>) -> Option<[f32; 2]> {
        self.update_font_metrics(cx.text());
        self.intrinsic_size()
    }

    fn paint(&mut self, cx: &mut plico_renderer::PaintContext<'_>) {
        let [width, height] = cx.size();
        let device_scale = cx.device_scale();
        let tcx = cx.text();
        self.update_font_metrics(tcx);
        self.resize(width, height, device_scale);
        self.ensure_launched();
        self.tick_selection_autoscroll();
        self.update_cursor_blink();

        let (
            cursor,
            selection,
            display_offset,
            colors,
            atlas_placements,
            kitty_placements,
            history_size,
        ) = {
            let mut terminal = self.terminal.lock();
            let damage = terminal.peek_damage_event().unwrap_or(TerminalDamage::Noop);
            terminal.snapshot_visible(
                &damage,
                &mut self.visible_rows,
                &mut self.visible_styles,
                &mut self.visible_extras,
            );
            // `damage()` advances Rio's remembered cursor position; resetting
            // only the dirty lines would otherwise leave CursorOnly pending.
            {
                let _consumed = terminal.damage();
            }
            terminal.reset_damage();
            (
                terminal.cursor(),
                terminal
                    .selection
                    .as_ref()
                    .and_then(|selection| selection.to_range(&*terminal)),
                terminal.display_offset(),
                terminal.colors,
                terminal.graphics.atlas_placements.clone(),
                terminal
                    .graphics
                    .kitty_placements
                    .values()
                    .cloned()
                    .collect::<Vec<_>>(),
                terminal.lines_evicted() as i64 + terminal.history_size() as i64,
            )
        };
        let default_background = terminal_ansi_color(
            AnsiColor::Named(NamedColor::Background),
            false,
            &colors,
            self.theme_foreground,
            self.theme_background,
        );
        let mut scene = if self.transparent_background {
            Scene::new()
        } else {
            terminal_scene(width, height, default_background)
        };

        let scale = device_scale;
        let viewport = rio_vt::ansi::graphics::OverlayViewport {
            cell_width: (f64::from(self.cell_width) * scale) as f32,
            cell_height: (f64::from(self.line_height) * scale) as f32,
            origin_x: 0.0,
            origin_y: 0.0,
            history_size,
            display_offset: display_offset as i64,
            screen_lines: self.size.rows as i64,
        };
        let clip = [
            0.0,
            0.0,
            self.size.columns as f32 * viewport.cell_width,
            self.size.rows as f32 * viewport.cell_height,
        ];
        self.graphics
            .draw_atlas(&mut scene, &atlas_placements, &viewport, clip, scale);
        self.graphics.draw_kitty(
            &mut scene,
            &kitty_placements,
            KittyLayer::BehindText,
            &viewport,
            clip,
            scale,
        );

        let mut row_cache = std::mem::take(&mut self.row_paint_cache);
        row_cache.draw_rows(
            self,
            &mut RowPaintContext {
                span: None,
                scene: &mut scene,
                text: tcx,
                colors: &colors,
                default_background,
                device_scale,
            },
            selection,
            display_offset,
        );
        self.row_paint_cache = row_cache;

        self.paint_search(&mut scene, display_offset);
        self.draw_cursor(&mut scene, &cursor, display_offset, &colors);

        self.graphics.draw_kitty(
            &mut scene,
            &kitty_placements,
            KittyLayer::AboveText,
            &viewport,
            clip,
            scale,
        );

        self.draw_spawn_error(&mut scene, tcx, width, device_scale);
        cx.scene_mut().append_cached_scene(scene, Affine::IDENTITY);
    }

    fn handle_event(&mut self, event: &UiEvent) -> WidgetEventResult {
        self.handle_native_event(event).into_widget()
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accepts_text_input(&self) -> bool {
        true
    }

    fn accessibility(&self) -> plico_renderer::WidgetAccessibility {
        plico_renderer::WidgetAccessibility {
            role: Some(plico_renderer::SemanticRole::TextInput),
            ..Default::default()
        }
    }

    fn ime_cursor_area(&self) -> Option<[f32; 4]> {
        if !self.focused {
            return None;
        }
        let terminal = self.terminal.lock();
        if terminal.display_offset() != 0 {
            return None;
        }
        let cursor = terminal.cursor();
        if cursor.pos.row < 0 {
            return None;
        }
        let x = cursor.pos.col.0 as f32 * self.cell_width;
        let y = cursor.pos.row.0 as f32 * self.line_height;
        Some([
            x,
            y,
            x + self.cell_width.max(1.0),
            y + self.line_height.max(1.0),
        ])
    }

    fn ime_state(&self) -> Option<WidgetImeState> {
        let cursor_area = self.ime_cursor_area()?;
        Some(WidgetImeState {
            cursor_area,
            surrounding_text: String::new(),
            surrounding_cursor: 0,
            surrounding_anchor: 0,
            selection_utf16: 0..0,
            selection_reversed: false,
            marked_range_utf16: None,
            purpose: WidgetImePurpose::Terminal,
            multiline: false,
            completion: false,
            spellcheck: false,
        })
    }

    fn style_changed(&mut self, style: &WidgetStyle) -> WidgetChanges {
        if !self.inherit_theme {
            return WidgetChanges::empty();
        }
        self.theme_foreground = terminal_color_from_vello(style.color);
        self.theme_background = terminal_color_from_vello(style.background.unwrap_or_else(|| {
            vello_color(color::terminal_named_color(NamedColor::Background, false))
        }));
        WidgetChanges::REDRAW
    }

    fn intrinsic_size(&self) -> Option<[f32; 2]> {
        Some([
            DEFAULT_COLUMNS as f32 * self.cell_width,
            DEFAULT_ROWS as f32 * self.line_height,
        ])
    }

    fn focus_changed(&mut self, focused: bool) -> WidgetChanges {
        if !focused {
            self.pending_hyperlink = None;
            self.last_click = None;
        }
        if !focused && self.selecting {
            self.finish_selection_gesture();
        }
        self.focused = focused;
        self.cursor_on = true;
        let terminal = self.terminal.lock();
        let terminal_blinking = terminal.blinking_cursor;
        let report_focus = terminal.mode().contains(Mode::FOCUS_IN_OUT);
        drop(terminal);
        self.schedule_cursor_blink(terminal_blinking);
        if report_focus && !self.exit_reported {
            self.send_bytes(if focused {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            });
        }
        WidgetChanges::REDRAW
    }

    fn animation_deadline(&self) -> Option<Instant> {
        [self.next_cursor_blink, self.next_selection_scroll]
            .into_iter()
            .flatten()
            .min()
    }

    fn set_multi_click_interval(&mut self, interval: Duration) {
        if self.multi_click_interval != interval {
            self.multi_click_interval = interval;
            self.last_click = None;
        }
    }

    fn set_wake_callback(&mut self, wake: WakeCallback) {
        self.install_native_wake(wake);
    }

    fn poll_async(&mut self) -> bool {
        self.poll_native_events()
    }

    fn take_effect(&mut self) -> Option<EffectRequest> {
        self.effects.pop()
    }

    fn complete_effect(&mut self, completion: EffectCompletion) {
        if let Some(formatter) = self.pending_clipboard_loads.remove(&completion.id) {
            let text = match completion.result {
                EffectResult::ClipboardText(text) => text,
                _ => None,
            };
            self.send_bytes(formatter(text.as_deref().unwrap_or("")).into_bytes());
        }
    }

    fn unmount(&mut self) {
        if !self.keep_alive {
            self.shutdown_pty();
        }
        if self.sync_window_title {
            self.sync_window_title = false;
            self.effects
                .push(EffectPayload::window(WindowCommand::RestoreTitle));
        }
    }
}

#[cfg(test)]
impl TerminalWidget {
    pub(crate) fn paint(&mut self, width: f32, height: f32, text: &mut TextContext) -> Scene {
        self.paint_scaled(width, height, 1.0, text)
    }

    pub(crate) fn paint_scaled(
        &mut self,
        width: f32,
        height: f32,
        device_scale: f64,
        text: &mut TextContext,
    ) -> Scene {
        let mut cx = plico_renderer::PaintContext::new(width, height, device_scale, text);
        <Self as Widget>::paint(self, &mut cx);
        cx.finish().flattened()
    }
}

impl TerminalWidget {
    pub fn set_clock(&mut self, clock: Arc<dyn plico::Clock>) {
        self.clock = TerminalClock::new(clock);
        // Drop timestamps read from the previous timeline so no blink or
        // selection deadline survives a clock swap.
        self.next_cursor_blink = None;
        self.next_selection_scroll = None;
        self.last_click = None;
    }
}
