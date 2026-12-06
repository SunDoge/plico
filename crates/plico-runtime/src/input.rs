//! Native single/multiline editing and masked-only password shaping.
use super::*;
use kurbo::{Affine, Rect};
use peniko::Fill;
use plico::{InputEdit, StandardShortcut};
mod horizontal;
mod ime_geometry;
mod vertical;
mod viewport;
pub(super) mod word;
use plico_renderer::{ClipboardRequest, ImeEvent, ImeState, Point, WidgetImePurpose};
use viewport::{InputLayout, Shaped, Typography, Viewport};
use zeroize::{Zeroize, Zeroizing};

/// Intrinsic height uses the editor's own shaping pipeline. MyGO
/// ui/editor_layout.go and ui/textarea.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.
pub(super) fn measure_editor(
    engine: &Engine,
    entity: Entity,
    family: &Arc<str>,
    context: &mut plico_renderer::widget::MeasureContext<'_>,
) -> Option<[f32; 2]> {
    use plico_renderer::widget::WidgetAvailableSpace;
    let (buffer, _) = engine.input(entity)?;
    let style = engine.node(entity)?.style;
    let limits = style.layout.input_line_limits?;
    let [known_width, known_height] = context.known_size();
    let width = match context.available_space()[0] {
        WidgetAvailableSpace::Definite(content) if known_width.is_some() => content,
        WidgetAvailableSpace::Definite(content) => content.min(200.),
        WidgetAvailableSpace::MinContent if known_width.is_none() => 0.,
        _ => known_width.unwrap_or(200.),
    }
    .max(0.);
    if let Some(height) = known_height {
        return Some([width, height]);
    }

    let tcx = context.text();
    let mut font = Typography {
        family: Some(crate::adapter::resolve_font_family(
            style.font_family,
            family,
        )),
        size: f32::from(style.font_size),
        weight: f32::from(style.font_weight),
        line_height: style.layout.input_line_height,
        width: None,
        rtl_viewport: None,
        color: peniko::Color::BLACK,
        epoch: tcx.cache_generation(),
    };
    let line = |tcx: &mut TextContext, text: Arc<str>, font: &Typography| {
        InputLayout::Flat(Shaped::new(tcx, text, font)).metrics()
    };
    let line_height = line(tcx, Arc::from(" "), &font).first_line_height;
    let low = f32::from(limits.minimum.max(1)) * line_height;
    if !buffer.is_multiline() || buffer.is_secret() {
        return Some([width, line_height]);
    }
    if limits.maximum == 0 || limits.no_wrap {
        let lines = buffer.with_value(|value| {
            let breaks = value
                .chars()
                .filter(|ch| matches!(ch, '\n' | '\u{2028}' | '\u{2029}'));
            if limits.maximum == 0 {
                breaks.count() + 1
            } else {
                breaks.take(usize::from(limits.maximum)).count() + 1
            }
        });
        let height = (lines as f32 * line_height).max(low);
        return Some([
            width,
            if limits.maximum == 0 {
                height
            } else {
                height.min(f32::from(limits.maximum.max(limits.minimum)) * line_height)
            },
        ]);
    }
    let high = f32::from(limits.maximum.max(limits.minimum)) * line_height;
    if low >= high {
        return Some([width, low]);
    }
    font.width = Some(width.max(1.));
    let display = buffer.presentation();
    let mut height = 0.;
    for paragraph in display.text.split(['\n', '\u{2028}', '\u{2029}']) {
        height += line(
            tcx,
            Arc::from(if paragraph.is_empty() { " " } else { paragraph }),
            &font,
        )
        .height;
        if height >= high {
            return Some([width, high]);
        }
    }
    Some([width, height.max(low)])
}

pub(super) struct InputMenuTarget {
    entity: Entity,
    buffer: plico::TextBuffer,
    value_revision: u64,
    selection: (usize, usize),
    sequence: u64,
}

impl InputMenuTarget {
    pub(super) fn accepts(&self, engine: &Engine, command: &str) -> bool {
        matches!(command, "copy" | "selectAll") || Adapter::input_takes_text(engine, self.entity)
    }

    pub(super) fn buffer(&self) -> &plico::TextBuffer {
        &self.buffer
    }

    pub(super) fn current(&self, adapter: &Adapter, engine: &Engine) -> bool {
        adapter.input_menu_sequence == self.sequence
            && adapter.focused.or(adapter.blurred_focus) == Some(self.entity)
            && adapter.modal_allows(engine, self.entity)
            && engine
                .node(self.entity)
                .is_some_and(|node| !node.style.disabled)
            && engine.input(self.entity).is_some_and(|(buffer, _)| {
                buffer.same_storage(&self.buffer)
                    && buffer.value_revision() == self.value_revision
                    && buffer.selection_display_bytes() == self.selection
                    && !buffer.is_composing()
            })
    }

    pub(super) fn paste(&self, adapter: &mut Adapter, engine: &Engine, text: Zeroizing<String>) {
        if paste_into_editor(engine, self.entity, &self.buffer, text) {
            adapter.reveal_input_caret(self.entity);
        }
    }
}

fn paste_into_editor(
    engine: &Engine,
    entity: Entity,
    buffer: &plico::TextBuffer,
    text: Zeroizing<String>,
) -> bool {
    if engine.input_paste_consumed(entity, &text) || text.is_empty() {
        return false;
    }
    let max_length = engine
        .node(entity)
        .map_or(0, |node| node.style.layout.input_max_length);
    buffer.edit_user(InputEdit::Insert(text), engine.time().now, max_length);
    true
}

#[derive(Default)]
pub(super) struct InputPointers {
    last: Option<InputPress>,
    drag: Option<InputDrag>,
}
impl InputPointers {
    pub(super) fn clear_streak(&mut self) {
        self.last = None;
    }
}
struct InputPress {
    entity: Entity,
    pointer: plico_renderer::PointerId,
    pointer_type: plico_renderer::PointerType,
    point: Point,
    time: std::time::Duration,
    count: u8,
    value_revision: u64,
}
#[derive(Clone, Copy)]
struct InputDrag {
    entity: Entity,
    pointer: plico_renderer::PointerId,
    pointer_type: plico_renderer::PointerType,
    unit: u8,
    initial: (usize, usize),
    value_revision: u64,
}
#[derive(Clone, PartialEq)]
struct GeometryKey {
    revision: u64,
    multiline: bool,
    no_wrap: bool,
    rtl_no_wrap: bool,
    epoch: usize,
    size: [f32; 2],
    clip: [f32; 4],
    font_family: Option<Arc<str>>,
    font_size: f32,
    font_weight: f32,
    line_height: Option<f32>,
    caret_width: Option<f32>,
    placeholder_color: Option<plico::Color>,
    theme: Theme,
    focused: bool,
    read_only: bool,
    text_color: peniko::Color,
}

fn input_clip(node: &PlacedNode, multiline: bool) -> [f32; 4] {
    // MyGO editor_layout.go clips to the inner border, not the padded
    // content box. Font descenders may legitimately use that padding.
    if multiline {
        [0., 0., node.content_size[0], node.content_size[1]]
    } else {
        let border = node.paint.border.map_or(0., |(width, _)| width);
        [
            node.rect[0] + border - node.content_origin[0],
            node.rect[1] + border - node.content_origin[1],
            node.rect[2] - border - node.content_origin[0],
            node.rect[3] - border - node.content_origin[1],
        ]
    }
}
pub(super) struct Geometry {
    key: GeometryKey,
    placeholder: Arc<str>,
    layout: InputLayout,
    ime_text: Option<Arc<str>>,
    document_revision: u64,
    has_text: bool,
    offset: f32,
    y: f32,
    caret: [f64; 4],
    selection: [usize; 2],
    visual_ranges: Option<Vec<std::ops::Range<usize>>>,
    visual_upstream: Option<bool>,
    value_revision: u64,
    composing: bool,
    desired_x: Option<vertical::DesiredX>,
    manually_scrolled: bool,
    requested_scroll: Option<[f32; 2]>,
    scroll_range: [f32; 2],
}

#[derive(PartialEq)]
pub(super) struct AccessibleLayoutKey {
    geometry: GeometryKey,
    translation: [f32; 2],
    transform: Affine,
}

impl Geometry {
    pub(super) fn accessible_layout_key(
        &self,
        revision: u64,
        placed: &plico_renderer::layout::PlacedNode,
    ) -> Option<AccessibleLayoutKey> {
        if self.document_revision != revision || self.composing || !self.has_text {
            return None;
        }
        let mut geometry = self.key.clone();
        geometry.revision = revision;
        Some(AccessibleLayoutKey {
            geometry,
            translation: [
                placed.content_origin[0] - self.offset,
                placed.content_origin[1] + self.y,
            ],
            transform: placed.world_transform,
        })
    }

    pub(super) fn visit_accessible_characters(
        &self,
        value: &str,
        key: &AccessibleLayoutKey,
        mut visit: impl FnMut(usize, f32, [f32; 4], bool),
    ) {
        let [_, top, _, bottom] = self.key.clip;
        let [x, y] = key.translation.map(f64::from);
        let transform = key.transform * Affine::translate((x, y));
        let mirrored = transform.as_coeffs()[0] < 0.;
        self.layout.visit_visible_characters(
            value,
            top - self.y..bottom - self.y,
            |byte, [x0, y0, x1, y1], rtl| {
                let bounds = transform.transform_rect_bbox(Rect::new(
                    f64::from(x0),
                    f64::from(y0),
                    f64::from(x1),
                    f64::from(y1),
                ));
                visit(
                    byte,
                    y0,
                    [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(|v| v as f32),
                    rtl ^ mirrored,
                );
            },
        );
    }

    fn paint(&self, tcx: &mut TextContext) -> Scene {
        let [left, top, right, bottom] = self.key.clip.map(f64::from);
        let transform = Affine::translate((-f64::from(self.offset), f64::from(self.y)));
        let mut scene = Scene::default();
        scene.push_clip_layer(Affine::IDENTITY, &Rect::new(left, top, right, bottom));
        if self.key.focused && self.has_text {
            let [head, anchor] = self.selection;
            let logical = anchor.min(head)..anchor.max(head);
            let ranges = self
                .visual_ranges
                .as_deref()
                .unwrap_or(std::slice::from_ref(&logical));
            for [x0, y0, x1, y1] in ranges
                .iter()
                .flat_map(|r| self.layout.selection_rects(r.clone()))
            {
                scene.fill(
                    Fill::NonZero,
                    transform,
                    Color::from_rgba8(59, 130, 246, 90),
                    None,
                    &Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64),
                );
            }
        }
        self.layout.paint(&mut scene, tcx, transform);
        if self.key.focused && !self.key.read_only && self.key.caret_width != Some(0.) {
            let [x0, y0, x1, y1] = self.caret;
            let x1 = self
                .key
                .caret_width
                .map_or(x1, |width| x0 + f64::from(width));
            scene.fill(
                Fill::NonZero,
                Affine::IDENTITY,
                rgb(self.key.theme.foreground),
                None,
                &Rect::new(x0, y0, x1, y1),
            );
        }
        scene.pop_layer();
        scene
    }
}

impl Adapter {
    pub(super) fn apply_input_scroll_requests(&mut self, engine: &Engine) {
        for entity in engine.tracked_scrolls() {
            let Some(id) = self
                .backend_id(entity)
                .filter(|id| self.placed_indices.contains_key(id))
            else {
                continue;
            };
            let Some(geometry) = self
                .input_layouts
                .get_mut(&entity)
                .filter(|g| g.key.multiline)
            else {
                continue;
            };
            let Some((state, request)) = engine.take_scroll_request(entity) else {
                continue;
            };
            let now = engine.time().now;
            if let Some(animation) = request.animation.filter(|_| self.smooth_scroll_enabled) {
                if self
                    .input_scroll_motions
                    .get(&entity)
                    .is_some_and(|motion| !motion.belongs_to(state))
                {
                    self.input_scroll_motions.remove(&entity);
                }
                let motion = self.input_scroll_motions.entry(entity).or_insert_with(|| {
                    let [x, y] = geometry
                        .requested_scroll
                        .unwrap_or([geometry.offset, -geometry.y]);
                    plico::TrackedScrollMotion::new(
                        Some(state.clone()),
                        [x.abs(), y],
                        now,
                        request.offset,
                        animation,
                    )
                });
                motion.retarget(request.offset, animation);
                let (offset, active) = motion.sample(now, geometry.scroll_range, false);
                let changed =
                    queue_input_scroll(geometry, id, &mut self.input_scroll_dirty, offset);
                if !active && !changed {
                    self.input_scroll_motions.remove(&entity);
                }
            } else {
                self.input_scroll_motions.remove(&entity);
                queue_input_scroll(geometry, id, &mut self.input_scroll_dirty, request.offset);
            }
            self.stop_scroll_fling(id);
        }
    }

    pub(super) fn advance_input_scrolls(&mut self, now: std::time::Duration, engine: &Engine) {
        self.input_scroll_motions.retain(|entity, motion| {
            let Some(state) = engine.scroll_state(*entity) else {
                return false;
            };
            let Some(node) = self.nodes.get(entity) else {
                return false;
            };
            let Some(geometry) = self.input_layouts.get_mut(entity).filter(|geometry| {
                geometry.key.multiline && self.placed_indices.contains_key(&node.id)
            }) else {
                return false;
            };
            if !motion.belongs_to(state) {
                return false;
            }
            let reduced = !self.smooth_scroll_enabled;
            let (offset, active) = motion.sample(now, geometry.scroll_range, reduced);
            let changed =
                queue_input_scroll(geometry, node.id, &mut self.input_scroll_dirty, offset);
            // The new viewport can reveal paragraphs with wider lines.
            active || (changed && !reduced)
        });
    }

    pub(super) fn report_input_scroll_positions(&self, engine: &Engine) -> bool {
        let mut changed = false;
        for entity in engine.tracked_scrolls() {
            if let Some(geometry) = self.input_layouts.get(&entity).filter(|g| g.key.multiline)
                && self
                    .backend_id(entity)
                    .is_some_and(|id| self.placed_indices.contains_key(&id))
            {
                let inline = if geometry.key.rtl_no_wrap {
                    -geometry.offset
                } else {
                    geometry.offset
                };
                changed |= engine.report_scroll(
                    entity,
                    plico::ScrollPosition {
                        offset: [inline, -geometry.y],
                        maximum: geometry.scroll_range,
                    },
                );
            }
        }
        changed
    }

    pub(super) fn input_scrollbar(&self, id: taffy::NodeId) -> Option<Entity> {
        let entity = self.reverse.get(&id).copied()?;
        let geometry = self.input_layouts.get(&entity)?;
        geometry
            .scroll_range
            .iter()
            .any(|&range| range > 0.5)
            .then_some(entity)
    }

    pub(super) fn scroll_input_to(&mut self, entity: Entity, axis: usize, target: f32) {
        if let Some(geometry) = self.input_layouts.get(&entity) {
            let current = geometry
                .requested_scroll
                .unwrap_or([geometry.offset, -geometry.y]);
            let mut delta = [0.; 2];
            let physical = if axis == 0 && geometry.key.rtl_no_wrap {
                target - geometry.scroll_range[0]
            } else {
                target
            };
            delta[axis] = physical - current[axis];
            self.scroll_input(entity, delta);
        }
    }

    pub(super) fn input_scroll_at(&self, engine: &Engine, point: Point) -> Option<Entity> {
        let entity = self.hit(engine, point.x, point.y)?;
        self.input_scrollbar(self.backend_id(entity)?)
    }

    pub(super) fn input_scrolls_sideways(&self, entity: Entity) -> bool {
        self.input_layouts
            .get(&entity)
            .is_some_and(|geometry| geometry.scroll_range[0] > 0.5)
    }

    /// Consume the part of a direct scroll delta that fits inside the editor.
    pub(super) fn scroll_input(&mut self, entity: Entity, delta: [f32; 2]) -> [f32; 2] {
        if delta != [0.; 2] {
            self.input_scroll_motions.remove(&entity);
        }
        let Some(geometry) = self.input_layouts.get_mut(&entity) else {
            return [0.; 2];
        };
        if !geometry.key.multiline {
            return [0.; 2];
        }
        let current = geometry
            .requested_scroll
            .unwrap_or([geometry.offset, -geometry.y]);
        let next = [
            clamp_x(
                current[0] + delta[0],
                geometry.scroll_range[0],
                geometry.key.rtl_no_wrap,
            ),
            (current[1] + delta[1]).clamp(0., geometry.scroll_range[1]),
        ];
        if next != current {
            if geometry.requested_scroll.is_none()
                && let Some(node) = self.nodes.get(&entity)
            {
                self.input_scroll_dirty.push(node.id);
            }
            geometry.requested_scroll = Some(next);
        }
        std::array::from_fn(|axis| next[axis] - current[axis])
    }

    pub(super) fn scroll_read_only_input(
        &mut self,
        engine: &Engine,
        key: &plico::KeyEvent,
    ) -> bool {
        let Some(entity) = self.focused else {
            return false;
        };
        if key.phase != KeyPhase::Down
            || !engine
                .node(entity)
                .is_some_and(|node| node.style.input_read_only && !node.style.disabled)
        {
            return false;
        }
        let Some(geometry) = self.input_layouts.get(&entity) else {
            return false;
        };
        let modifiers = key.modifiers;
        let height = geometry.key.size[1];
        let page = (height - 40.).max(height * 0.5);
        let scroll_edge =
            modifiers.is_empty() || modifiers.primary_shortcut() && !modifiers.shift();
        let delta = match key.key.as_str() {
            "ArrowRight" if modifiers.is_empty() => [40., 0.],
            "ArrowLeft" if modifiers.is_empty() => [-40., 0.],
            "ArrowDown" if modifiers.is_empty() => [0., 40.],
            "ArrowUp" if modifiers.is_empty() => [0., -40.],
            " " | "Space" if modifiers == plico::Modifiers::SHIFT => [0., -page],
            "PageDown" | " " | "Space" if modifiers.is_empty() => [0., page],
            "PageUp" if modifiers.is_empty() => [0., -page],
            "Home" if scroll_edge => [0., -1.0e9],
            "End" if scroll_edge => [0., 1.0e9],
            _ => return false,
        };
        self.scroll_input(entity, delta) != [0.; 2]
    }

    pub(super) fn input_takes_text(engine: &Engine, entity: Entity) -> bool {
        (engine.input(entity).is_some() || engine.text_input_client(entity).is_some())
            && engine
                .node(entity)
                .is_some_and(|node| !node.style.disabled && !node.style.input_read_only)
    }

    pub(super) fn open_input_menu(
        &mut self,
        engine: &Engine,
        entity: Entity,
        pointer: Option<Point>,
    ) -> bool {
        let Some((buffer, _)) = engine.input(entity) else {
            return false;
        };
        let Some(node) = engine.node(entity) else {
            return false;
        };
        if node.style.disabled || !self.modal_allows(engine, entity) {
            return false;
        }
        let Some(labels) = engine.text_edit_menu_labels(entity) else {
            return false;
        };
        let point = if let Some(point) = pointer {
            if let Some(byte) = self.input_position(entity, point)
                && !buffer.selection_contains(byte, node.style.input_password_visible)
            {
                Self::select_input_position(engine, entity, buffer, byte, false);
            }
            if buffer.is_composing() {
                buffer.edit(InputEdit::ClearPreedit);
            }
            if self.focused != Some(entity)
                && let Some((previous, _)) = self.focused.and_then(|old| engine.input(old))
                && previous.is_composing()
            {
                previous.edit(InputEdit::ClearPreedit);
            }
            self.focused = Some(entity);
            self.focus_visible = false;
            point
        } else if let Some([x, _, _, y]) = self.input_cursor_area(entity) {
            Point { x, y }
        } else {
            return false;
        };
        let selection = buffer.selection_display_bytes();
        self.input_menu_sequence = self.input_menu_sequence.wrapping_add(1);
        self.input_menu = Some((
            plico::ContextMenuInvocation {
                owner: entity,
                tag: None,
                item: None,
                position: Some([point.x.round() as i32, point.y.round() as i32]),
                anchored: false,
                right_to_left: node.style.layout.direction == plico::Direction::Rtl,
                keyboard_focus: pointer.is_none().then_some(plico::MenuKeyboardFocus::First),
                items: labels.items(
                    node.style.input_read_only,
                    buffer.is_secret(),
                    buffer.has_selection(),
                    buffer.can_undo(),
                    !buffer.is_empty(),
                ),
            },
            InputMenuTarget {
                entity,
                buffer: buffer.clone(),
                value_revision: buffer.value_revision(),
                selection,
                sequence: self.input_menu_sequence,
            },
        ));
        true
    }

    pub(super) fn edit_input_selection(
        buffer: &plico::TextBuffer,
        command: &str,
    ) -> Option<ClipboardRequest> {
        match command {
            "selectAll" => buffer.edit(InputEdit::SelectAll),
            "undo" => buffer.edit(InputEdit::Undo),
            "paste" => return Some(ClipboardRequest::Read),
            "copy" | "cut" => {
                let text = buffer.selected_text().filter(|text| !text.is_empty())?;
                if command == "cut" {
                    buffer.edit(InputEdit::Delete);
                }
                return Some(ClipboardRequest::Write(text));
            }
            "delete" if buffer.has_selection() => buffer.edit(InputEdit::Delete),
            _ => {}
        }
        None
    }

    fn select_input_position(
        engine: &Engine,
        entity: Entity,
        buffer: &plico::TextBuffer,
        byte: usize,
        extend: bool,
    ) {
        let revealed = buffer.is_secret()
            && engine
                .node(entity)
                .is_some_and(|node| node.style.input_password_visible);
        buffer.edit(if revealed {
            InputEdit::SelectValue(byte, extend)
        } else {
            InputEdit::Select(byte, extend)
        });
    }

    pub(super) fn reuse_scroll_input(
        &mut self,
        index: usize,
        epoch: usize,
        engine: &Engine,
        projected: bool,
    ) -> bool {
        let node = &self.placed[index];
        let entity = self.reverse[&node.node_id];
        let Some(geometry) = self.input_layouts.get(&entity) else {
            return false;
        };
        let key = &geometry.key;
        // The scroll-only caller already proved paint and declarations
        // stable. Focus and buffer revisions can still change at input time.
        if self.focused == Some(entity)
            || key.focused
            || node.paint.widget.is_none()
            || key.epoch != epoch
            || key.size != node.content_size
            || key.clip != input_clip(node, key.multiline)
            || geometry.requested_scroll.is_some()
        {
            return false;
        }
        let Some((buffer, placeholder)) = engine.input(entity) else {
            return false;
        };
        if key.revision != buffer.revision() || geometry.placeholder.as_ref() != placeholder {
            return false;
        }
        if !projected {
            // The editor was outside the replaced slots. Its retained widget,
            // local caret geometry and scrollbar already belong to this box.
            return true;
        }
        // Pure projection reset the placed scroll metrics. Restore them for
        // editors with an internal range or differing projected state.
        if geometry.scroll_range != [0.; 2]
            || node.scroll.range != [0.; 2]
            || node.scroll.offset != [0.; 2]
            || node.scroll.scrollable != [false; 2]
        {
            self.project_input_scrollbar(index, entity);
        }
        self.stats.input_align_checks += 1;
        self.stats.input_reuses += 1;
        self.stats.input_scroll_reuses += 1;
        true
    }

    pub(super) fn align_input(&mut self, index: usize, tcx: &mut TextContext, engine: &Engine) {
        self.stats.input_align_checks += 1;
        let node = &self.placed[index];
        let entity = self.reverse[&node.node_id];
        let Some((buffer, placeholder)) = engine.input(entity) else {
            return;
        };
        let style = &engine.node(entity).unwrap().style;
        let focused = self.focused == Some(entity) && !style.disabled;
        let multiline = buffer.is_multiline();
        let no_wrap = multiline && style.input_no_wrap;
        let key = GeometryKey {
            revision: buffer.revision(),
            multiline,
            no_wrap,
            rtl_no_wrap: no_wrap && style.layout.direction == plico::Direction::Rtl,
            epoch: tcx.cache_generation(),
            size: node.content_size,
            clip: input_clip(node, multiline),
            font_family: node.paint.font_family.clone(),
            font_size: node.paint.font_size,
            font_weight: node.paint.font_weight,
            line_height: style.layout.input_line_height,
            caret_width: style.layout.input_caret_width,
            placeholder_color: style.layout.input_placeholder_color,
            theme: engine.theme(),
            focused,
            read_only: style.input_read_only,
            text_color: node.paint.text_color,
        };
        if node.paint.widget.is_some()
            && let Some(previous) = self.input_layouts.get_mut(&entity)
            && previous.key == key
            && previous.placeholder.as_ref() == placeholder
        {
            self.stats.input_reuses += 1;
            if let Some([x, y]) = previous.requested_scroll.take() {
                let [width, height] = previous.key.size.map(|axis| axis.max(1.));
                let y = previous
                    .layout
                    .prepare(tcx, y, height, previous.selection[0], false);
                let metrics = previous.layout.metrics();
                previous.scroll_range[0] =
                    horizontal_range(previous.key.no_wrap, metrics.width, width);
                previous.scroll_range[1] = (metrics.height - height).max(0.);
                previous.offset = clamp_x(x, previous.scroll_range[0], previous.key.rtl_no_wrap);
                previous.y = -y;
                if let Some([x0, y0, x1, y1]) = previous.caret_at(previous.selection[0]) {
                    previous.caret =
                        [x0 - previous.offset, y0 - y, x1 - previous.offset, y1 - y].map(f64::from);
                }
                previous.manually_scrolled = true;
                buffer.set_host_caret_box(
                    key.revision,
                    focused.then(|| previous.caret.map(|v| v as f32)),
                );
                let fragment = previous.paint(tcx);
                self.publish_input_paint(index, fragment);
            }
            self.project_input_scrollbar(index, entity);
            return;
        }
        let previous = self.input_layouts.remove(&entity);
        self.stats.input_rebuilds += 1;
        let desired_x = previous
            .as_ref()
            .filter(|geometry| focused && geometry.key.focused && key.size == geometry.key.size)
            .and_then(|geometry| geometry.desired_x);
        let reveal = buffer.is_secret() && style.input_password_visible;
        let input = buffer.presentation_with(reveal);
        let selection = [input.head, input.anchor];
        let value_revision = buffer.value_revision();
        let unchanged = previous.as_ref().filter(|geometry| {
            geometry.selection == selection
                && geometry.value_revision == value_revision
                && geometry.composing == input.composing
        });
        let requested_scroll = unchanged.and_then(|geometry| geometry.requested_scroll);
        let manually_scrolled = requested_scroll.is_some()
            || unchanged.is_some_and(|geometry| geometry.manually_scrolled);
        let mut offset = requested_scroll.map_or_else(
            || previous.as_ref().map_or(0., |g| g.offset),
            |scroll| scroll[0],
        );
        let mut scroll = requested_scroll.map(|scroll| scroll[1]).unwrap_or_else(|| {
            if focused || manually_scrolled {
                previous.as_ref().map_or(0., |g| -g.y)
            } else {
                0.
            }
        });
        let empty = input.text.is_empty();
        let text: Arc<str> = Arc::from(if empty {
            if placeholder.is_empty() {
                " "
            } else {
                placeholder
            }
        } else {
            &input.text
        });
        let color = if empty {
            let rgba = key
                .theme
                .resolve_rgba(key.placeholder_color.unwrap_or(Token::Muted));
            peniko::Color::from_rgba8(
                (rgba >> 24) as u8,
                (rgba >> 16) as u8,
                (rgba >> 8) as u8,
                rgba as u8,
            )
        } else {
            node.paint.text_color
        };
        let width = node.content_size[0].max(1.);
        let height = node.content_size[1].max(1.);
        let font = Typography {
            family: node.paint.font_family.clone(),
            size: node.paint.font_size,
            weight: node.paint.font_weight,
            line_height: key.line_height,
            width: (multiline && !no_wrap).then_some(width),
            rtl_viewport: key.rtl_no_wrap.then_some(width),
            color,
            epoch: key.epoch,
        };
        let ime_text = (!empty && !buffer.is_secret()).then(|| text.clone());
        let mut layout =
            if key.rtl_no_wrap || multiline && text.matches('\n').take(64).count() == 64 {
                let viewport = match previous.map(|geometry| geometry.layout) {
                    Some(InputLayout::Windowed(mut view)) => {
                        scroll = view.update(tcx, text, font, scroll);
                        view
                    }
                    _ => Box::new(Viewport::new(tcx, text, font)),
                };
                InputLayout::Windowed(viewport)
            } else {
                match previous.map(|geometry| geometry.layout) {
                    Some(InputLayout::Flat(part)) if part.matches(&text, &font) => {
                        InputLayout::Flat(part)
                    }
                    _ => InputLayout::Flat(Shaped::new(tcx, text, &font)),
                }
            };
        let scroll = if multiline {
            layout.prepare(
                tcx,
                scroll,
                height,
                input.head,
                focused && !manually_scrolled,
            )
        } else {
            0.
        };
        let visual = (!input.composing)
            .then(|| buffer.visual_selection())
            .flatten();
        let [x0, y0, x1, y1] = visual
            .as_ref()
            .and_then(|(_, affinity)| {
                layout.visual_rect(plico_renderer::paragraph::VisualCaret {
                    byte: input.head,
                    upstream: affinity[0],
                })
            })
            .or_else(|| layout.caret_rect(input.head))
            .expect("editing provider has caret geometry");
        let caret = Rect::new(x0 as f64, y0 as f64, x1 as f64, y1 as f64);
        let metrics = layout.metrics();
        let scroll_range = [
            horizontal_range(no_wrap, metrics.width, width),
            if multiline {
                (metrics.height - height).max(0.)
            } else {
                0.
            },
        ];
        let scroll_sideways = !multiline || no_wrap;
        if focused && scroll_sideways && !manually_scrolled {
            if caret.x0 < offset as f64 {
                offset = caret.x0 as f32;
            }
            if caret.x1 > (offset + width) as f64 {
                offset = (caret.x1 as f32 - width).max(0.);
            }
        } else if !scroll_sideways || !focused && !manually_scrolled {
            offset = 0.;
        }
        offset = clamp_x(
            offset,
            horizontal_range(scroll_sideways, metrics.width, width),
            key.rtl_no_wrap,
        );
        let y = if multiline {
            -scroll
        } else {
            (height - metrics.height) / 2.
        };
        let geometry = Geometry {
            key,
            placeholder: Arc::from(placeholder),
            layout,
            ime_text,
            document_revision: input.layout_revision,
            has_text: !empty,
            offset,
            y,
            caret: [
                caret.x0 - offset as f64,
                caret.y0 + y as f64,
                caret.x1 - offset as f64,
                caret.y1 + y as f64,
            ],
            selection,
            visual_upstream: visual.as_ref().map(|(_, affinity)| affinity[0]),
            visual_ranges: visual.map(|(ranges, _)| ranges),
            value_revision,
            composing: input.composing,
            desired_x,
            manually_scrolled,
            requested_scroll: None,
            scroll_range,
        };
        buffer.set_host_caret_box(
            geometry.key.revision,
            focused.then(|| geometry.caret.map(|v| v as f32)),
        );
        let fragment = geometry.paint(tcx);
        self.input_layouts.insert(entity, geometry);
        self.publish_input_paint(index, fragment);
        self.project_input_scrollbar(index, entity);
    }

    fn project_input_scrollbar(&mut self, index: usize, entity: Entity) {
        let geometry = &self.input_layouts[&entity];
        let node = &mut self.placed[index];
        let range = geometry.scroll_range;
        node.scroll.scrollable = range.map(|range| range > 0.5);
        node.scroll.range = range;
        node.scroll.offset = [
            if node.scroll.scrollable[0] {
                if geometry.key.rtl_no_wrap {
                    range[0] + geometry.offset
                } else {
                    geometry.offset
                }
            } else {
                0.
            },
            if node.scroll.scrollable[1] {
                -geometry.y
            } else {
                0.
            },
        ];
        if self.scrollbar_drag.is_some_and(|(id, axis, ..)| {
            id == node.node_id
                && !node.scroll.scrollable
                    [usize::from(axis == plico_renderer::scrollbar::ScrollAxis::Vertical)]
        }) {
            self.scrollbar_drag = None;
        }
        if node.scroll.scrollable == [false; 2] {
            self.scrollbars.remove(node.node_id);
            node.scroll.opacity = 0.;
            node.scroll.interaction = 0;
            return;
        }
        let [top, right, bottom, left] = node.border_widths;
        let [x0, y0, x1, y1] = node.rect;
        node.scroll.port = [x0 + left, y0 + top, x1 - right, y1 - bottom];
        node.paint.scrollbar.get_or_insert_with(|| {
            crate::scrollbar_visibility::themed_scrollbar(geometry.key.theme)
        });
    }

    fn publish_input_paint(&mut self, index: usize, scene: Scene) {
        let fragment = Arc::new(scene);
        let node = &mut self.placed[index];
        node.paint.widget = Some(fragment.clone());
        self.scene_dirty_nodes.insert(node.node_id);
        self.tree.get_node_context_mut(node.node_id).unwrap().widget = Some(fragment);
    }
    fn input_position(&self, entity: Entity, point: Point) -> Option<usize> {
        let (geometry, [x, y]) = self.input_point(entity, point)?;
        Some(geometry.layout.hit_test(x, y))
    }

    fn input_point(&self, entity: Entity, point: Point) -> Option<(&Geometry, [f32; 2])> {
        let geometry = self.input_layouts.get(&entity)?;
        let placed = &self.placed[*self.placed_indices.get(&self.nodes.get(&entity)?.id)?];
        let point = self.layout_point(placed.node_id, point.x, point.y)?;
        let x = point.x as f32 - placed.content_origin[0] + geometry.offset;
        let y = point.y as f32 - placed.content_origin[1] - geometry.y;
        Some((geometry, [x, y]))
    }
    pub(super) fn input_pointer(
        &mut self,
        engine: &Engine,
        entity: Option<Entity>,
        p: plico_renderer::PointerEvent,
    ) {
        let Some(entity) = entity else {
            self.input_pointers.last = None;
            return;
        };
        let Some((buffer, _)) = engine.input(entity) else {
            self.input_pointers.last = None;
            return;
        };
        let Some((geometry, [x, y])) = self.input_point(entity, p.position) else {
            return;
        };
        let byte = geometry.layout.hit_test(x, y);
        let upstream = !buffer.is_secret()
            && !buffer.is_composing()
            && geometry.layout.upstream_at(byte, x, y);
        let style = engine.node(entity).unwrap().style;
        let byte = if style.input_read_only {
            byte
        } else {
            buffer.confirm_pointer_preedit(
                byte,
                style.input_password_visible,
                style.layout.input_max_length,
                engine.time().now,
            )
        };
        let now = engine.time().now;
        let value_revision = buffer.value_revision();
        let count = if p.modifiers.shift() {
            1
        } else {
            self.input_pointers
                .last
                .as_ref()
                .filter(|last| {
                    last.entity == entity
                        && last.pointer == p.properties.id
                        && last.pointer_type == p.properties.pointer_type
                        && last.value_revision == value_revision
                        && now.checked_sub(last.time).is_some_and(|elapsed| {
                            self.multi_click_settings()
                                .accepts(last.point, p.position, elapsed)
                        })
                })
                .map_or(1, |last| (last.count + 1).min(3))
        };
        self.input_pointers.last = (!p.modifiers.shift()).then_some(InputPress {
            entity,
            pointer: p.properties.id,
            pointer_type: p.properties.pointer_type,
            point: p.position,
            time: now,
            count,
            value_revision,
        });
        match count {
            2 => buffer.edit(InputEdit::SelectWord {
                at: byte,
                extend_from: None,
            }),
            3 => buffer.edit(InputEdit::SelectParagraph {
                at: byte,
                extend_from: None,
            }),
            1 if upstream && !p.modifiers.shift() => {
                buffer.select_visual(byte, byte, [true; 2], Vec::new())
            }
            _ => Self::select_input_position(engine, entity, buffer, byte, p.modifiers.shift()),
        }
        let (head, anchor) = buffer.selection_display_bytes();
        self.input_pointers.drag = Some(InputDrag {
            entity,
            pointer: p.properties.id,
            pointer_type: p.properties.pointer_type,
            unit: count,
            initial: (head.min(anchor), head.max(anchor)),
            value_revision,
        });
    }
    pub(super) fn field_focus_editor(engine: &Engine, field: Entity) -> Option<Entity> {
        let field = engine.node(field)?;
        if !field.style.input_field_focus || field.style.disabled {
            return None;
        }
        field.children.iter().copied().find(|&child| {
            engine
                .node(child)
                .is_some_and(|node| node.kind == plico::Kind::TextInput && !node.style.disabled)
        })
    }

    pub(super) fn find_shortcut(&self, engine: &Engine, event: &UiEvent) -> bool {
        let UiEvent::Key(key) = event else {
            return false;
        };
        if key.phase != KeyPhase::Down
            || key.repeat
            || self
                .focused
                .and_then(|entity| engine.input(entity))
                .is_some_and(|(buffer, _)| buffer.is_composing())
        {
            return false;
        }
        let shift = key.modifiers.shift();
        let modifiers = key.modifiers - plico::Modifiers::SHIFT;
        let matched = if cfg!(target_os = "macos") {
            modifiers == plico::Modifiers::META
                && key.key_without_modifiers.eq_ignore_ascii_case("g")
        } else {
            modifiers.is_empty() && key.key == "F3"
        };
        if !matched {
            return false;
        }
        let find = self
            .focused
            .into_iter()
            .chain(
                self.placed
                    .iter()
                    .filter_map(|node| self.reverse.get(&node.node_id).copied()),
            )
            .find_map(|entity| {
                let node = engine.node(entity)?;
                if node.style.input_find_navigation
                    && !node.style.disabled
                    && !node.style.input_read_only
                    && self.modal_allows(engine, entity)
                {
                    engine.input(entity).map(|(buffer, _)| buffer)
                } else {
                    None
                }
            });
        let Some(buffer) = find else {
            return false;
        };
        buffer.edit(InputEdit::Navigate(if shift {
            plico::InputNavigation::Previous
        } else {
            plico::InputNavigation::Next
        }));
        true
    }

    pub(super) fn input_pointer_event(
        &mut self,
        engine: &Engine,
        event: &UiEvent,
    ) -> Option<EventResponse> {
        use plico_renderer::{PointerButton, PointerPhase};
        match event {
            UiEvent::Focus(false)
            | UiEvent::TextInput(_)
            | UiEvent::Paste(_)
            | UiEvent::Ime(ImeEvent::Commit(_) | ImeEvent::Preedit { .. }) => {
                self.input_pointers = Default::default();
            }
            UiEvent::Key(key) if key.phase == KeyPhase::Down => {
                self.input_pointers = Default::default()
            }
            UiEvent::Pointer(p) => {
                if p.phase == PointerPhase::Down {
                    self.input_pointers.drag = None;
                    if p.button != Some(PointerButton::Primary)
                        || self
                            .hit(engine, p.position.x, p.position.y)
                            .and_then(|entity| engine.input(entity))
                            .is_none()
                    {
                        self.input_pointers.last = None;
                    }
                    return None;
                }
                let drag = self.input_pointers.drag?;
                if drag.pointer != p.properties.id || drag.pointer_type != p.properties.pointer_type
                {
                    return None;
                }
                let Some((buffer, _)) = engine.input(drag.entity) else {
                    self.input_pointers = Default::default();
                    return None;
                };
                if self.focused != Some(drag.entity)
                    || engine.node(drag.entity)?.style.disabled
                    || buffer.value_revision() != drag.value_revision
                {
                    self.input_pointers = Default::default();
                    return None;
                }
                if p.phase == PointerPhase::Move && p.buttons & 1 != 0 {
                    if self.input_pointers.last.as_ref().is_some_and(|last| {
                        !self.multi_click_settings().accepts(
                            last.point,
                            p.position,
                            std::time::Duration::ZERO,
                        )
                    }) {
                        self.input_pointers.last = None;
                    }
                    if let Some(byte) = self.input_position(drag.entity, p.position) {
                        match drag.unit {
                            2 => buffer.edit(InputEdit::SelectWord {
                                at: byte,
                                extend_from: Some(drag.initial),
                            }),
                            3 => buffer.edit(InputEdit::SelectParagraph {
                                at: byte,
                                extend_from: Some(drag.initial),
                            }),
                            _ => {
                                Self::select_input_position(engine, drag.entity, buffer, byte, true)
                            }
                        }
                        self.pointer_position = Some((p.position.x, p.position.y));
                        return Some(EventResponse {
                            handled: true,
                            request_redraw: true,
                            text_input: Some(Self::input_enables_ime(engine, drag.entity)),
                            ..EventResponse::IGNORED
                        });
                    }
                }
                if matches!(p.phase, PointerPhase::Up | PointerPhase::Cancel)
                    || matches!(p.phase, PointerPhase::Move | PointerPhase::Leave)
                        && p.buttons & 1 == 0
                {
                    self.input_pointers.drag = None;
                    if p.phase != PointerPhase::Up {
                        self.input_pointers.last = None;
                    }
                }
            }
            _ => {}
        }
        None
    }
    pub(super) fn input_event(
        &mut self,
        engine: &Engine,
        event: &mut UiEvent,
    ) -> Option<EventResponse> {
        let entity = self.focused?;
        let (buffer, _) = engine.input(entity)?;
        let style = engine.node(entity)?.style;
        if style.disabled {
            return None;
        }
        if style.input_ime_disabled
            && let UiEvent::Ime(ime) = event
        {
            if let ImeEvent::Commit(text) | ImeEvent::Preedit { text, .. } = ime {
                text.zeroize();
            }
            return Some(EventResponse {
                handled: true,
                text_input: Some(false),
                ..EventResponse::IGNORED
            });
        }
        if style.input_read_only {
            match event {
                UiEvent::TextInput(text)
                | UiEvent::Paste(text)
                | UiEvent::Ime(ImeEvent::Commit(text) | ImeEvent::Preedit { text, .. }) => {
                    text.zeroize();
                    return Some(EventResponse {
                        handled: true,
                        text_input: Some(false),
                        ..EventResponse::IGNORED
                    });
                }
                UiEvent::Ime(_) => {
                    return Some(EventResponse {
                        handled: true,
                        text_input: Some(false),
                        ..EventResponse::IGNORED
                    });
                }
                UiEvent::Key(key) if key.phase == KeyPhase::Down => {
                    let selection_shortcut = key.matches_standard_shortcut(StandardShortcut::Copy)
                        || key.matches_standard_shortcut(StandardShortcut::SelectAll);
                    let extend_selection = key.modifiers.shift()
                        && matches!(
                            key.key.as_str(),
                            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Home" | "End"
                        );
                    if !selection_shortcut && !extend_selection {
                        return None;
                    }
                }
                _ => {}
            }
        }
        // Only visual line navigation needs a display-coordinate caret.
        let caret_head = || {
            if buffer.is_secret()
                && engine
                    .node(entity)
                    .is_some_and(|n| n.style.input_password_visible)
            {
                buffer.presentation_with(true).head
            } else {
                buffer.selection_display_bytes().0
            }
        };
        let mut response = EventResponse {
            handled: true,
            request_redraw: true,
            text_input: Some(!style.input_read_only && !style.input_ime_disabled),
            ..EventResponse::IGNORED
        };
        let max_length = style.layout.input_max_length;
        if matches!(
            event,
            UiEvent::TextInput(_) | UiEvent::Paste(_) | UiEvent::Ime(ImeEvent::Enabled)
        ) || matches!(event, UiEvent::Key(key) if key.phase == KeyPhase::Down)
        {
            buffer.end_pointer_composition();
        }
        let insert_user = |edit| buffer.edit_user(edit, engine.time().now, max_length);
        match event {
            UiEvent::TextInput(text) => {
                insert_user(InputEdit::Type(Zeroizing::new(std::mem::take(text))))
            }
            UiEvent::Paste(text) => {
                if !paste_into_editor(engine, entity, buffer, Zeroizing::new(std::mem::take(text)))
                {
                    return Some(response);
                }
            }
            UiEvent::Ime(ImeEvent::Commit(text)) => buffer.commit_ime_text(
                Zeroizing::new(std::mem::take(text)),
                max_length,
                engine.time().now,
            ),
            UiEvent::Ime(ImeEvent::Preedit { text, cursor }) => {
                buffer.set_preedit(Zeroizing::new(std::mem::take(text)), *cursor)
            }
            UiEvent::Ime(ImeEvent::Disabled) => buffer.edit(InputEdit::ClearPreedit),
            UiEvent::Ime(ImeEvent::Enabled) => {}
            UiEvent::Ime(ImeEvent::DeleteSurrounding {
                before_bytes,
                after_bytes,
            }) => buffer.edit(InputEdit::DeleteSurrounding(*before_bytes, *after_bytes)),
            UiEvent::Key(key) if key.phase == KeyPhase::Down => {
                let undo = key.matches_standard_shortcut(StandardShortcut::Undo);
                let redo = key.matches_standard_shortcut(StandardShortcut::Redo);
                if undo || redo {
                    if redo {
                        buffer.edit(InputEdit::Redo);
                    } else {
                        Self::edit_input_selection(buffer, "undo");
                    }
                    self.reveal_input_caret(entity);
                    response.consume_key_text = true;
                    return Some(response);
                }
                if buffer.is_composing()
                    && !matches!(key.key.as_str(), "Tab" | "Escape")
                    && !key.matches_standard_shortcut(StandardShortcut::Paste)
                {
                    return Some(EventResponse {
                        text_input: Some(!style.input_ime_disabled),
                        ..EventResponse::IGNORED
                    });
                }
                if !buffer.is_composing() && !key.repeat {
                    if style.input_find_navigation {
                        let navigation = match key.key.as_str() {
                            "Escape" if key.modifiers.is_empty() => {
                                Some(plico::InputNavigation::Cancel)
                            }
                            "Enter" if key.modifiers == plico::Modifiers::SHIFT => {
                                Some(plico::InputNavigation::Previous)
                            }
                            _ => None,
                        };
                        if let Some(action) = navigation {
                            buffer.edit(InputEdit::Navigate(action));
                            response.consume_key_text = true;
                            return Some(response);
                        }
                    }
                    if style.input_clear_on_escape
                        && key.key == "Escape"
                        && key.modifiers.is_empty()
                    {
                        if buffer.is_empty() {
                            return None;
                        }
                        buffer.set(Zeroizing::new(String::new()));
                        response.consume_key_text = true;
                        return Some(response);
                    }
                }
                if style.input_empty_backspace
                    && key.key == "Backspace"
                    && key.modifiers.is_empty()
                    && !buffer.is_composing()
                    && buffer.is_empty()
                {
                    buffer.edit(InputEdit::Navigate(plico::InputNavigation::EmptyBackspace));
                    response.consume_key_text = true;
                    return Some(response);
                }
                if (style.input_navigation
                    || style.input_numeric_range.is_some()
                        && matches!(key.key.as_str(), "ArrowUp" | "ArrowDown")
                    || style.input_cancel_on_escape && key.key == "Escape")
                    && key.modifiers.is_empty()
                {
                    let navigation = match key.key.as_str() {
                        "ArrowUp" => Some(plico::InputNavigation::Previous),
                        "ArrowDown" => Some(plico::InputNavigation::Next),
                        "PageUp" => Some(plico::InputNavigation::PageUp),
                        "PageDown" => Some(plico::InputNavigation::PageDown),
                        "Escape"
                            if !buffer.is_composing()
                                && !key.repeat
                                && (style.role != Some(plico::WidgetRole::ComboBox)
                                    || style.input_cancel_on_escape
                                    || style.expanded == Some(true)) =>
                        {
                            Some(plico::InputNavigation::Cancel)
                        }
                        _ => None,
                    };
                    if let Some(action) = navigation {
                        buffer.edit(InputEdit::Navigate(action));
                        response.consume_key_text = true;
                        return Some(response);
                    }
                }
                let shift = key.modifiers.shift();
                let command = key.modifiers.primary_shortcut();
                response.consume_key_text = true;
                // Modifier-applied logical text may be a control character or
                // differ under an input method/layout. Use the event's standard
                // shortcut identity before matching ordinary navigation keys.
                let editing_key = if key.matches_standard_shortcut(StandardShortcut::Paste) {
                    "v"
                } else if key.matches_standard_shortcut(StandardShortcut::Copy) {
                    "c"
                } else if key.matches_standard_shortcut(StandardShortcut::Cut) {
                    "x"
                } else if key.matches_standard_shortcut(StandardShortcut::SelectAll) {
                    "a"
                } else {
                    key.key.as_str()
                };
                if let Some(edit) =
                    word::shortcut(editing_key, key.modifiers, cfg!(target_os = "macos"))
                {
                    buffer.edit(edit);
                    self.reveal_input_caret(entity);
                    return Some(response);
                }
                match editing_key {
                    "a" | "A" if command => {
                        Self::edit_input_selection(buffer, "selectAll");
                    }
                    "v" | "V" if command => {
                        let request = if engine.has_input_paste_handler(entity) {
                            ClipboardRequest::ReadIncludingEmpty
                        } else {
                            ClipboardRequest::Read
                        };
                        response.clipboard = Some(request);
                    }
                    "c" | "C" if command => {
                        response.clipboard = Self::edit_input_selection(buffer, "copy")
                    }
                    "x" | "X" if command => {
                        response.clipboard = Self::edit_input_selection(buffer, "cut")
                    }
                    "Backspace" => buffer.edit_at(InputEdit::Backspace, engine.time().now),
                    "Delete" => buffer.edit(InputEdit::Delete),
                    "ArrowLeft" | "ArrowRight"
                        if !buffer.is_secret() && self.input_layouts.contains_key(&entity) =>
                    {
                        self.input_layouts[&entity].move_horizontal(
                            buffer,
                            editing_key == "ArrowRight",
                            shift,
                        );
                    }
                    "ArrowLeft" => buffer.edit(InputEdit::Left(shift)),
                    "ArrowRight" => buffer.edit(InputEdit::Right(shift)),
                    "Home" | "End" if buffer.is_multiline() && !command => {
                        if let Some(geometry) = self.input_layouts.get(&entity)
                            && let Some([_, y0, _, y1]) = geometry.layout.caret_rect(caret_head())
                        {
                            let y = (y0 + y1) * 0.5;
                            let line = geometry
                                .key
                                .no_wrap
                                .then(|| geometry.layout.line_range_at(y))
                                .flatten();
                            let start = editing_key == "Home";
                            let at = line.map_or_else(
                                || {
                                    geometry.layout.hit_test(
                                        if start {
                                            -1.
                                        } else {
                                            geometry.layout.metrics().width + 1.
                                        },
                                        y,
                                    )
                                },
                                |line| {
                                    if start {
                                        line.start
                                    } else {
                                        buffer.with_value(|text| {
                                            line.end
                                                - usize::from(
                                                    line.end > line.start
                                                        && text.as_bytes().get(line.end - 1)
                                                            == Some(&b'\n'),
                                                )
                                        })
                                    }
                                },
                            );
                            buffer.edit(InputEdit::Select(at, shift));
                        }
                    }
                    "Home" => buffer.edit(InputEdit::Home(shift)),
                    "End" => buffer.edit(InputEdit::End(shift)),
                    "Enter" if buffer.is_multiline() && !command => {
                        insert_user(InputEdit::Insert(Zeroizing::new("\n".into())));
                    }
                    "ArrowUp" | "ArrowDown"
                        if buffer.is_multiline() && cfg!(target_os = "macos") && command =>
                    {
                        if editing_key == "ArrowUp" {
                            buffer.edit(InputEdit::Home(shift));
                        } else {
                            buffer.edit(InputEdit::End(shift));
                        }
                    }
                    "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown" if buffer.is_multiline() => {
                        if let Some(geometry) = self.input_layouts.get_mut(&entity) {
                            geometry.move_vertical(buffer, caret_head(), editing_key, shift);
                        }
                    }
                    "Enter" if !key.repeat => buffer.edit(InputEdit::Submit),
                    "Escape" => buffer.edit(InputEdit::ClearPreedit),
                    "Tab" => return None,
                    _ => {
                        return Some(EventResponse {
                            text_input: Some(!style.input_read_only && !style.input_ime_disabled),
                            ..EventResponse::IGNORED
                        });
                    }
                }
            }
            _ => return None,
        }
        if matches!(
            event,
            UiEvent::TextInput(_)
                | UiEvent::Paste(_)
                | UiEvent::Ime(
                    ImeEvent::Commit(_)
                        | ImeEvent::Preedit { .. }
                        | ImeEvent::DeleteSurrounding { .. }
                )
        ) || matches!(event, UiEvent::Key(key) if matches!(key.key.as_str(),
                "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "PageUp" | "PageDown"
                | "Home" | "End" | "Backspace" | "Delete" | "Enter"))
        {
            self.reveal_input_caret(entity);
        }
        Some(response)
    }
    fn reveal_input_caret(&mut self, entity: Entity) {
        self.input_scroll_motions.remove(&entity);
        if let Some(id) = self.backend_id(entity) {
            self.stop_scroll_fling(id);
        }
        if let Some(geometry) = self.input_layouts.get_mut(&entity) {
            geometry.manually_scrolled = false;
            geometry.requested_scroll = None;
        }
    }
    pub(super) fn input_cursor_area(&self, entity: Entity) -> Option<[f64; 4]> {
        let geometry = self.input_layouts.get(&entity)?;
        let placed = &self.placed[self.placed_indices[&self.nodes[&entity].id]];
        let [mut x0, mut y0, mut x1, mut y1] = geometry.caret;
        if geometry.key.multiline {
            let height = f64::from(geometry.key.size[1].max(0.));
            y0 = y0.clamp(0., height);
            y1 = y1.clamp(0., height);
        }
        if geometry.key.no_wrap {
            let width = f64::from(geometry.key.size[0].max(0.));
            x0 = x0.clamp(0., width);
            x1 = x1.clamp(0., width);
        }
        self.visual_rect(
            placed.node_id,
            [
                x0 + placed.content_origin[0] as f64,
                y0 + placed.content_origin[1] as f64,
                x1 + placed.content_origin[0] as f64,
                y1 + placed.content_origin[1] as f64,
            ],
        )
    }
    pub(super) fn input_ime_state(&self, engine: &Engine) -> Option<ImeState> {
        let entity = self.focused?;
        let (buffer, _) = engine.input(entity)?;
        if !Self::input_enables_ime(engine, entity) {
            return None;
        }
        // IME keeps the secret protections (surrounding text withheld,
        // Password purpose) even while the painted presentation reveals the
        // value: reveal is a display concern, not an input-method one.
        let snapshot = buffer.ime_snapshot();
        let secret = snapshot.is_none();
        let snapshot = snapshot.unwrap_or_default();
        Some(ImeState {
            client_id: super::semantic_id(entity),
            cursor_area: self.input_cursor_area(entity)?,
            surrounding_cursor: snapshot.surrounding_cursor,
            surrounding_anchor: snapshot.surrounding_anchor,
            surrounding_text: snapshot.surrounding,
            selection_utf16: snapshot.selection,
            selection_reversed: snapshot.selection_reversed,
            marked_range_utf16: snapshot.marked_range,
            purpose: if secret {
                WidgetImePurpose::Password
            } else {
                WidgetImePurpose::Normal
            },
            multiline: buffer.is_multiline(),
            completion: false,
            spellcheck: false,
        })
    }
}

fn queue_input_scroll(
    geometry: &mut Geometry,
    id: taffy::NodeId,
    dirty: &mut Vec<taffy::NodeId>,
    [x, y]: [f32; 2],
) -> bool {
    // Clamp X against the destination viewport when Y exposes wider lines.
    let next = [
        if geometry.key.rtl_no_wrap { -x } else { x },
        y.min(geometry.scroll_range[1]),
    ];
    let current = geometry
        .requested_scroll
        .unwrap_or([geometry.offset, -geometry.y]);
    if next == current {
        return false;
    }
    if geometry.requested_scroll.is_none() {
        dirty.push(id);
    }
    geometry.requested_scroll = Some(next);
    true
}

fn horizontal_range(enabled: bool, content_width: f32, viewport_width: f32) -> f32 {
    if enabled {
        (content_width - viewport_width + 1.).max(0.)
    } else {
        0.
    }
}

fn clamp_x(offset: f32, range: f32, rtl: bool) -> f32 {
    if rtl {
        offset.clamp(-range, 0.)
    } else {
        offset.clamp(0., range)
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;
    #[test]
    fn password_paste_uses_unmodified_key_even_with_ime_preedit() {
        let mut engine = Engine::default();
        let buffer = plico::TextBuffer::secret();
        engine
            .frame_declarations(|cx| {
                plico::widgets::text_input(cx, "key", &buffer).key("key");
            })
            .unwrap();
        let id = engine.find(engine.root(), "key").unwrap();
        let mut adapter = Adapter::default();
        adapter.focused = Some(id);
        buffer.edit(InputEdit::Preedit(Zeroizing::new("候选".into())));
        let mut event = UiEvent::Key(plico_renderer::KeyEvent {
            phase: KeyPhase::Down,
            key: "\u{16}".into(),
            key_without_modifiers: "v".into(),
            code: "KeyV".into(),
            text: None,
            text_with_all_modifiers: None,
            location: plico_renderer::KeyLocation::Standard,
            modifiers: if cfg!(target_os = "macos") {
                plico::Modifiers::META
            } else {
                plico::Modifiers::CONTROL
            },
            repeat: false,
            synthetic: false,
        });
        let response = adapter.input_event(&engine, &mut event).unwrap();
        assert!(matches!(response.clipboard, Some(ClipboardRequest::Read)));
        adapter
            .input_event(&engine, &mut UiEvent::Paste("test-key".into()))
            .unwrap();
        assert_eq!(buffer.with_value(|v| v.to_owned()), "test-key");
        assert!(!buffer.is_composing());
        assert!(buffer.text().is_none());
    }
}

#[cfg(test)]
mod multiline_tests {
    use super::*;
    use plico_renderer::FrameSource;
    struct View(plico::TextBuffer);
    impl crate::HostView for View {
        fn show(&mut self, cx: &mut plico::UiContext) {
            plico::widgets::text_input(cx, "Editor", &self.0)
                .key("editor")
                .width(120.)
                .height(100.);
        }
    }
    struct PasswordView {
        buffer: plico::TextBuffer,
        visible: bool,
    }
    impl crate::HostView for PasswordView {
        fn show(&mut self, cx: &mut plico::UiContext) {
            plico::widgets::text_input(cx, "Password", &self.buffer)
                .password_visible(self.visible)
                .key("password")
                .width(180.);
        }
    }
    fn pointer<V: crate::HostView>(
        source: &mut crate::Source<V>,
        phase: plico_renderer::PointerPhase,
        position: Point,
    ) {
        use plico_renderer::*;
        source.handle_event(UiEvent::Pointer(PointerEvent {
            phase,
            position,
            button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                .then_some(PointerButton::Primary),
            buttons: u32::from(phase != PointerPhase::Up),
            modifiers: Modifiers::empty(),
            properties: PointerProperties::default(),
        }));
    }
    fn point<V: crate::HostView>(source: &crate::Source<V>, entity: Entity, byte: usize) -> Point {
        let g = &source.adapter.input_layouts[&entity];
        let node = &source.adapter.placed
            [source.adapter.placed_indices[&source.adapter.nodes[&entity].id]];
        let rect = g.layout.caret_rect(byte).unwrap();
        Point {
            x: f64::from(node.content_origin[0] + rect[0] - g.offset) + 0.1,
            y: f64::from(node.content_origin[1] + (rect[1] + rect[3]) * 0.5 + g.y),
        }
    }
    #[test]
    fn password_pointer_uses_the_coordinates_that_are_painted() {
        use plico_renderer::PointerPhase::Down;
        for visible in [false, true] {
            let buffer = plico::TextBuffer::secret();
            buffer.set("ab🌱cd".to_owned().into());
            let mut source = crate::Source::new(PasswordView {
                buffer: buffer.clone(),
                visible,
            });
            source.build_frame(&mut TextContext::new(), 240, 100);
            let entity = source
                .engine
                .find(source.engine.root(), "password")
                .unwrap();
            // The same caret after the third grapheme is byte 9 in the
            // masked bullet string and byte 6 in the revealed UTF-8 value.
            let at = point(&source, entity, if visible { 6 } else { 9 });
            pointer(&mut source, Down, at);
            assert_eq!(
                buffer.selection_display_bytes(),
                (9, 9),
                "visible={visible}"
            );
        }
    }
    #[test]
    fn host_clipboard_withholds_selected_password_even_when_revealed() {
        let buffer = plico::TextBuffer::secret();
        buffer.set("sample".to_owned().into());
        let mut source = crate::Source::new(PasswordView {
            buffer: buffer.clone(),
            visible: true,
        });
        source.build_frame(&mut TextContext::new(), 240, 100);
        source.adapter.focused = source.engine.find(source.engine.root(), "password");
        buffer.edit(InputEdit::SelectAll);
        assert!(source.has_focused_text_input());
        assert_eq!(source.selected_text(), None);
    }

    #[test]
    fn editor_double_click_drag_reverses_and_survives_pointer_leave() {
        use plico_renderer::PointerPhase::*;
        let buffer = plico::TextBuffer::new();
        buffer.set("one two three".to_owned().into());
        let clock = plico::VirtualClock::default();
        let mut source = crate::Source::with_clock(View(buffer.clone()), clock.clone());
        source.build_frame(&mut TextContext::new(), 240, 180);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        let at = point(&source, entity, 5);
        pointer(&mut source, Down, at);
        pointer(&mut source, Up, at);
        clock
            .advance(std::time::Duration::from_millis(100))
            .unwrap();
        pointer(&mut source, Down, at);
        assert_eq!(buffer.selected_text().as_deref(), Some("two"));
        pointer(&mut source, Leave, at);
        let right = point(&source, entity, 11);
        pointer(&mut source, Move, right);
        assert_eq!(buffer.selected_text().as_deref(), Some("two three"));
        let left = point(&source, entity, 1);
        pointer(&mut source, Move, left);
        assert_eq!(buffer.selected_text().as_deref(), Some("one two"));
        pointer(&mut source, Up, left);
        pointer(&mut source, Move, right);
        assert_eq!(buffer.selected_text().as_deref(), Some("one two"));
    }
    #[test]
    fn editing_or_focus_loss_cancels_pointer_selection() {
        use plico_renderer::PointerPhase::*;
        let buffer = plico::TextBuffer::new();
        buffer.set("one two three".to_owned().into());
        let mut source = crate::Source::new(View(buffer.clone()));
        source.build_frame(&mut TextContext::new(), 240, 180);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        let left = point(&source, entity, 1);
        let right = point(&source, entity, 11);
        pointer(&mut source, Down, left);
        buffer.set("new content".to_owned().into());
        let selection = buffer.selection_display_bytes();
        pointer(&mut source, Move, right);
        assert_eq!(buffer.selection_display_bytes(), selection);
        assert!(source.adapter.input_pointers.drag.is_none());
        pointer(&mut source, Down, left);
        source.handle_event(UiEvent::Focus(false));
        pointer(&mut source, Move, right);
        assert!(source.adapter.input_pointers.drag.is_none());
        assert!(source.adapter.input_pointers.last.is_none());
    }
    #[test]
    fn editor_triple_click_and_drag_select_logical_paragraphs_across_soft_wraps() {
        use plico_renderer::PointerPhase::*;
        let buffer = plico::TextBuffer::multiline();
        let first = "alpha beta gamma delta epsilon zeta\n";
        buffer.set(format!("{first}last").into());
        let clock = plico::VirtualClock::default();
        let mut source = crate::Source::with_clock(View(buffer.clone()), clock.clone());
        source.build_frame(&mut TextContext::new(), 240, 180);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        let at = point(&source, entity, 2);
        let layout = &source.adapter.input_layouts[&entity].layout;
        assert!(layout.line_range_at(0.).unwrap().end < first.len());
        for _ in 0..3 {
            pointer(&mut source, Down, at);
            pointer(&mut source, Up, at);
            clock
                .advance(std::time::Duration::from_millis(100))
                .unwrap();
        }
        assert_eq!(buffer.selected_text().as_deref(), Some(first));
        pointer(&mut source, Down, at);
        let last = point(&source, entity, first.len() + 2);
        pointer(&mut source, Move, last);
        assert_eq!(buffer.selected_text(), buffer.text());
        pointer(&mut source, Move, at);
        assert_eq!(buffer.selected_text().as_deref(), Some(first));
        pointer(&mut source, Up, at);
    }
    #[test]
    fn multiline_wraps_at_top_and_enter_inserts_without_submitting() {
        let buffer = plico::TextBuffer::multiline();
        buffer.set("first".to_owned().into());
        let mut source = crate::Source::new(View(buffer.clone()));
        let mut text = TextContext::new();
        source.build_frame(&mut text, 240, 180);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        assert_eq!(source.adapter.input_layouts[&entity].y, 0.);
        source.adapter.focused = Some(entity);
        let mut enter = UiEvent::Key(plico_renderer::KeyEvent {
            key: "Enter".into(),
            code: "Enter".into(),
            phase: KeyPhase::Down,
            key_without_modifiers: "Enter".into(),
            text: None,
            text_with_all_modifiers: None,
            location: plico_renderer::KeyLocation::Standard,
            modifiers: Default::default(),
            repeat: false,
            synthetic: false,
        });
        source
            .adapter
            .input_event(&source.engine, &mut enter)
            .unwrap();
        source
            .adapter
            .input_event(&source.engine, &mut UiEvent::Paste("second\nthird".into()))
            .unwrap();
        assert_eq!(buffer.text().as_deref(), Some("first\nsecond\nthird"));
        assert_eq!(buffer.submitted_count(), 0);
        buffer.set("word ".repeat(60).into());
        source.build_frame(&mut text, 240, 180);
        let geometry = &source.adapter.input_layouts[&entity];
        assert!(geometry.layout.metrics().height > geometry.key.size[1]);
        assert!(geometry.y < 0., "caret should scroll into view");
        assert!(
            geometry.caret[1] >= 0. && geometry.caret[3] <= f64::from(geometry.key.size[1]) + 1.
        );
        source.adapter.focused = None;
        source.build_frame(&mut text, 240, 180);
        assert_eq!(source.adapter.input_layouts[&entity].y, 0.);
    }
    #[test]
    fn single_line_descenders_and_cjk_fit_inside_the_border_not_the_padding() {
        struct Compact(plico::TextBuffer);
        impl crate::HostView for Compact {
            fn show(&mut self, cx: &mut plico::UiContext) {
                plico::widgets::text_input(cx, "Compact", &self.0)
                    .key("compact")
                    .font_size(18)
                    .width(240.)
                    .height(36.)
                    .padding_y(10);
            }
        }
        for value in ["", "gjpqy ÅÉ", "中文测试 gjpqy"] {
            let buffer = plico::TextBuffer::new();
            buffer.set(value.to_owned().into());
            let mut source = crate::Source::new(Compact(buffer));
            source.build_frame(&mut TextContext::new(), 300, 100);
            let entity = source.engine.find(source.engine.root(), "compact").unwrap();
            let geometry = &source.adapter.input_layouts[&entity];
            let height = geometry.layout.metrics().height;
            assert!(
                height > geometry.key.size[1],
                "fixture must exceed the padded content box"
            );
            assert!(geometry.y >= geometry.key.clip[1]);
            assert!(geometry.y + height <= geometry.key.clip[3]);
            assert!(geometry.caret[1] >= geometry.key.clip[1] as f64);
            assert!(geometry.caret[3] <= geometry.key.clip[3] as f64);
        }
    }
    #[test]
    fn single_line_retains_vertical_centering() {
        let buffer = plico::TextBuffer::new();
        buffer.set("first".to_owned().into());
        let mut source = crate::Source::new(View(buffer));
        source.build_frame(&mut TextContext::new(), 240, 180);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        assert!(source.adapter.input_layouts[&entity].y > 20.);
    }

    #[test]
    fn no_wrap_text_area_keeps_hard_lines_and_scrolls_from_the_inline_start() {
        use plico_renderer::{
            GesturePhase, WheelDeltaMode, WheelEvent,
            scrollbar::{self, ScrollAxis},
        };

        struct Area {
            buffer: plico::TextBuffer,
            rtl: bool,
            no_wrap: bool,
        }
        impl crate::HostView for Area {
            fn show(&mut self, cx: &mut plico::UiContext<'_>) {
                let field = plico::widgets::text_input(cx, "Notes", &self.buffer)
                    .key("editor")
                    .autofocus(true)
                    .direction(if self.rtl {
                        plico::Direction::Rtl
                    } else {
                        plico::Direction::Ltr
                    })
                    .width(220.)
                    .height(120.);
                if self.no_wrap {
                    field.no_wrap();
                }
            }
        }

        for (rtl, line) in [
            (false, "long path ".repeat(60)),
            (true, "שלום עולם ".repeat(60)),
        ] {
            let buffer = plico::TextBuffer::multiline();
            buffer.set(format!("{line}\nshort").into());
            buffer.edit(InputEdit::Home(false));
            let mut source = crate::Source::new(Area {
                buffer: buffer.clone(),
                rtl,
                no_wrap: true,
            });
            let mut tcx = TextContext::new();
            let mut scene = Scene::new();
            let mut frame = |source: &mut crate::Source<Area>| {
                source
                    .render_frame(&mut scene, &mut tcx, (350, 210), 1.)
                    .unwrap();
            };
            frame(&mut source);
            let entity = source.engine.find(source.engine.root(), "editor").unwrap();
            let id = source.adapter.backend_id(entity).unwrap();
            let placed = |source: &crate::Source<Area>| source.adapter.placed_indices[&id];
            let scroll =
                |source: &crate::Source<Area>| source.adapter.placed[placed(source)].scroll;
            let x = |source: &crate::Source<Area>| source.adapter.input_layouts[&entity].offset;
            let [left, top, _, _] = source.adapter.visual_bounds(id).unwrap();
            let wheel = |dx, dy, modifiers| {
                UiEvent::Wheel(WheelEvent {
                    position: Point {
                        x: f64::from(left) + 30.,
                        y: f64::from(top) + 32.,
                    },
                    delta_x: dx,
                    delta_y: dy,
                    delta_mode: WheelDeltaMode::Pixel,
                    phase: GesturePhase::Changed,
                    modifiers,
                })
            };
            let key = |name| {
                UiEvent::Key(plico::KeyEvent::logical(
                    KeyPhase::Down,
                    name,
                    plico::Modifiers::empty(),
                ))
            };
            let initial = scroll(&source);
            assert!(initial.range[0] > 100.);
            assert_eq!(initial.range[1], 0.);
            let expected_start = if rtl { initial.range[0] } else { 0. };
            assert!((initial.offset[0] - expected_start).abs() < 2.);
            assert!(
                scrollbar::thumb(
                    &source.adapter.placed[placed(&source)],
                    ScrollAxis::Horizontal
                )
                .is_some()
            );
            let geometry = &source.adapter.input_layouts[&entity];
            assert_eq!(geometry.layout.line_range_at(5.).unwrap().start, 0);
            assert!(geometry.layout.line_range_at(5.).unwrap().end >= line.len());

            let direction = if rtl { -1. } else { 1. };
            source.handle_event(wheel(direction * 60., 0., plico::Modifiers::empty()));
            frame(&mut source);
            assert!((x(&source) - direction as f32 * 60.).abs() < 2.);
            source.handle_event(wheel(0., direction * 35., plico::Modifiers::SHIFT));
            frame(&mut source);
            assert!((x(&source) - direction as f32 * 95.).abs() < 2.);
            assert_eq!(buffer.selection_bytes(), (0, 0));
            source.handle_event(key("End"));
            frame(&mut source);
            assert_eq!(buffer.selection_bytes(), (line.len(), line.len()));
            let g = &source.adapter.input_layouts[&entity];
            assert!(g.caret[0] >= -1. && g.caret[2] <= f64::from(g.key.size[0]) + 1.);
            assert!(g.offset.abs() > 100.);
            source.handle_event(key("Home"));
            frame(&mut source);
            assert_eq!(buffer.selection_bytes(), (0, 0));
            assert!(x(&source).abs() < 2.);

            source.update(|view| view.no_wrap = false);
            frame(&mut source);
            assert_eq!(scroll(&source).range[0], 0.);
            assert!(scroll(&source).range[1] > 100.);
        }
    }

    #[test]
    fn text_area_scrollbar_pages_drags_and_fades_without_touching_selection() {
        use plico_renderer::{
            PointerButton, PointerEvent, PointerPhase,
            scrollbar::{self, ScrollAxis},
        };
        use std::time::Duration;

        let text = plico::TextBuffer::multiline();
        text.set("abcdef\n".repeat(100).into());
        text.edit(InputEdit::SelectRange(4, 1));
        let clock = plico::VirtualClock::default();
        let mut source = crate::Source::with_clock(View(text.clone()), clock.clone());
        let mut tcx = TextContext::new();
        let mut scene = Scene::new();
        let mut frame = |source: &mut crate::Source<View>| {
            source
                .render_frame(&mut scene, &mut tcx, (240, 180), 1.)
                .unwrap();
        };
        frame(&mut source);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        let id = source.adapter.backend_id(entity).unwrap();
        let placed = |source: &crate::Source<View>| source.adapter.placed_indices[&id];
        let anchor = |source: &crate::Source<View>| {
            scrollbar::thumb(&source.adapter.placed[placed(source)], ScrollAxis::Vertical)
                .unwrap()
                .center()
        };
        let scroll = |source: &crate::Source<View>| source.adapter.placed[placed(source)].scroll;
        let pointer = |source: &mut crate::Source<View>, phase, point: kurbo::Point| {
            source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position: Point {
                    x: point.x,
                    y: point.y,
                },
                button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                    .then_some(PointerButton::Primary),
                buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
                modifiers: plico::Modifiers::empty(),
                properties: Default::default(),
            }))
        };
        let selection = text.selection_bytes();
        assert_eq!(scroll(&source).opacity, 0.);
        let thumb = anchor(&source);
        pointer(&mut source, PointerPhase::Move, thumb);
        frame(&mut source);
        assert_eq!(scroll(&source).opacity, 1.);
        let calls = source.batch_stats().declaration_passes;
        assert!(pointer(&mut source, PointerPhase::Down, thumb).handled);
        frame(&mut source);
        assert_eq!(scroll(&source).interaction, 2);
        let destination = thumb + (0., 18.);
        pointer(&mut source, PointerPhase::Move, destination);
        frame(&mut source);
        assert!(scroll(&source).offset[1] > 100.);
        assert_eq!(
            scroll(&source).offset[1],
            -source.adapter.input_layouts[&entity].y
        );
        clock.set(Duration::from_secs(2)).unwrap();
        frame(&mut source);
        assert_eq!(scroll(&source).opacity, 1.);
        pointer(&mut source, PointerPhase::Up, destination);
        frame(&mut source);
        let dragged = scroll(&source).offset[1];
        let track = scrollbar::track(
            &source.adapter.placed[placed(&source)],
            ScrollAxis::Vertical,
        )
        .unwrap();
        let page_point = kurbo::Point::new(track.center().x, track.y1 - 3.);
        pointer(&mut source, PointerPhase::Down, page_point);
        frame(&mut source);
        assert!((scroll(&source).offset[1] - dragged - track.height() as f32 * 0.9).abs() < 0.01);
        assert_eq!(text.selection_bytes(), selection);
        assert_eq!(source.batch_stats().declaration_passes, calls);
        pointer(
            &mut source,
            PointerPhase::Leave,
            kurbo::Point::new(240., 180.),
        );
        frame(&mut source);
        let calls = source.batch_stats().declaration_passes;
        clock.set(Duration::from_millis(2900)).unwrap();
        frame(&mut source);
        assert!((scroll(&source).opacity - 0.5).abs() < 0.001);
        clock.set(Duration::from_secs(3)).unwrap();
        frame(&mut source);
        assert_eq!(scroll(&source).opacity, 0.);
        assert_eq!(source.batch_stats().declaration_passes, calls);
        source.update(|view| view.0.set("short".to_owned().into()));
        frame(&mut source);
        assert_eq!(scroll(&source).range[1], 0.);
        assert!(!source.adapter.scrollbars.has_state(id));
        source.update(|view| view.0.set("line\n".repeat(100).into()));
        frame(&mut source);
        assert!(source.adapter.scrollbars.has_state(id));
        let thumb = anchor(&source);
        pointer(&mut source, PointerPhase::Move, thumb);
        frame(&mut source);
        assert_eq!(scroll(&source).opacity, 1.);
    }

    #[test]
    fn text_area_touch_distinguishes_tap_pan_and_catching_inertia() {
        use plico_renderer::{
            PointerButton, PointerEvent, PointerPhase, PointerProperties, PointerType,
        };
        use std::time::Duration;

        let buffer = plico::TextBuffer::multiline();
        buffer.set("abcdef\n".repeat(100).into());
        buffer.edit(InputEdit::Home(false));
        let clock = plico::VirtualClock::default();
        let mut source = crate::Source::with_clock(View(buffer.clone()), clock.clone());
        let mut tcx = TextContext::new();
        let mut scene = Scene::new();
        let mut frame = |source: &mut crate::Source<View>| {
            source
                .render_frame(&mut scene, &mut tcx, (240, 180), 1.)
                .unwrap();
        };
        frame(&mut source);
        let entity = source.engine.find(source.engine.root(), "editor").unwrap();
        let port = source.adapter.backend_id(entity).unwrap();
        let [left, top, _, _] = source.adapter.visual_bounds(port).unwrap();
        let point = |y| Point {
            x: f64::from(left) + 30.,
            y: f64::from(top) + y,
        };
        let touch = |source: &mut crate::Source<View>, phase, y| {
            clock.advance(Duration::from_millis(16)).unwrap();
            source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position: point(y),
                button: matches!(phase, PointerPhase::Down | PointerPhase::Up)
                    .then_some(PointerButton::Primary),
                buttons: u32::from(matches!(phase, PointerPhase::Down | PointerPhase::Move)),
                modifiers: plico::Modifiers::empty(),
                properties: PointerProperties {
                    pointer_type: PointerType::Touch,
                    ..Default::default()
                },
            }))
        };
        let scroll = |source: &crate::Source<View>| -source.adapter.input_layouts[&entity].y;

        let expected = source.adapter.input_position(entity, point(42.)).unwrap();
        assert_ne!(expected, 0);
        touch(&mut source, PointerPhase::Down, 42.);
        assert_eq!(buffer.selection_bytes(), (0, 0));
        touch(&mut source, PointerPhase::Up, 42.);
        frame(&mut source);
        assert_eq!(source.focused(), Some(entity));
        assert_eq!(buffer.selection_bytes(), (expected, expected));
        let choice = buffer.selection_bytes();
        let declarations = source.batch_stats().declaration_passes;

        let swipe = |source: &mut crate::Source<View>| {
            touch(source, PointerPhase::Down, 82.);
            touch(source, PointerPhase::Move, 72.);
            assert_eq!(source.adapter.touch_pan_port(), Some(port));
            touch(source, PointerPhase::Move, 28.);
            touch(source, PointerPhase::Up, 24.);
        };
        swipe(&mut source);
        frame(&mut source);
        let released = scroll(&source);
        assert!(released >= 44.);
        assert!(source.adapter.scroll_fling.is_some());
        clock.advance(Duration::from_millis(100)).unwrap();
        frame(&mut source);
        let gliding = scroll(&source);
        assert!(gliding > released + 25.);
        assert_eq!(source.adapter.stats.flatten_visits, 0);
        assert_eq!(source.adapter.stats.input_rebuilds, 0);
        assert_eq!(buffer.selection_bytes(), choice);

        touch(&mut source, PointerPhase::Down, 42.);
        assert!(source.adapter.scroll_fling.is_none());
        frame(&mut source);
        let caught = scroll(&source);
        assert!(caught >= gliding);
        touch(&mut source, PointerPhase::Up, 42.);
        clock.advance(Duration::from_millis(500)).unwrap();
        frame(&mut source);
        assert_eq!(scroll(&source), caught);
        assert_eq!(buffer.selection_bytes(), choice);
        assert_eq!(source.batch_stats().declaration_passes, declarations);

        swipe(&mut source);
        frame(&mut source);
        assert!(source.adapter.scroll_fling.is_some());
        let primary = if cfg!(target_os = "macos") {
            plico::Modifiers::META
        } else {
            plico::Modifiers::CONTROL
        };
        source.handle_event(UiEvent::Key(plico::KeyEvent::logical(
            KeyPhase::Down,
            "Home",
            primary,
        )));
        frame(&mut source);
        assert!(source.adapter.scroll_fling.is_none());
        assert_eq!(scroll(&source), 0.);
        assert_eq!(buffer.selection_bytes(), (0, 0));

        source.set_reduced_motion(true);
        swipe(&mut source);
        frame(&mut source);
        let reduced = scroll(&source);
        assert!(reduced >= 44.);
        assert!(source.adapter.scroll_fling.is_none());
        clock.advance(Duration::from_millis(500)).unwrap();
        frame(&mut source);
        assert_eq!(scroll(&source), reduced);
        assert_eq!(buffer.selection_bytes(), (0, 0));
    }
    #[test]
    fn text_area_wheel_keeps_selection_and_reuses_retained_shaping() {
        use plico_renderer::{GesturePhase, WheelDeltaMode, WheelEvent};

        struct Form {
            text: plico::TextBuffer,
            read_only: bool,
        }
        impl crate::HostView for Form {
            fn show(&mut self, cx: &mut plico::UiContext<'_>) {
                plico::widgets::column(cx)
                    .key("outer")
                    .height(145.)
                    .width(230.)
                    .scroll_y(true)
                    .children(|cx| {
                        plico::widgets::text_input(cx, "Notes", &self.text)
                            .key("editor")
                            .autofocus(true)
                            .read_only(self.read_only)
                            .width(210.)
                            .height(90.)
                            .shrink(0.);
                        plico::widgets::column(cx).height(240.).shrink(0.).end();
                    });
            }
        }

        let buffer = plico::TextBuffer::multiline();
        buffer.set(
            (1..=40)
                .map(|n| format!("Line {n}\n"))
                .collect::<String>()
                .into(),
        );
        buffer.edit(InputEdit::Home(false));
        let mut source = crate::Source::new(Form {
            text: buffer.clone(),
            read_only: false,
        });
        let mut scene = Scene::new();
        let mut tcx = TextContext::new();
        let mut frame = |source: &mut crate::Source<Form>| {
            source
                .render_frame(&mut scene, &mut tcx, (300, 180), 1.)
                .unwrap();
        };
        frame(&mut source);
        let outer = source.engine.find(source.engine.root(), "outer").unwrap();
        let outer_id = source.adapter.backend_id(outer).unwrap();
        let editor = source.engine.find(outer, "editor").unwrap();
        let editor_id = source.adapter.backend_id(editor).unwrap();
        let [left, top, _, _] = source.adapter.visual_bounds(editor_id).unwrap();
        let wheel = |delta_y| {
            UiEvent::Wheel(WheelEvent {
                position: Point {
                    x: f64::from(left) + 16.,
                    y: f64::from(top) + 16.,
                },
                delta_x: 0.,
                delta_y,
                delta_mode: WheelDeltaMode::Pixel,
                phase: GesturePhase::Changed,
                modifiers: plico::Modifiers::empty(),
            })
        };
        let key = |name| {
            UiEvent::Key(plico::KeyEvent::logical(
                KeyPhase::Down,
                name,
                plico::Modifiers::empty(),
            ))
        };
        let viewport_scroll = |s: &crate::Source<Form>| -s.adapter.input_layouts[&editor].y;
        let outer_scroll = |s: &crate::Source<Form>| {
            s.adapter
                .scroll_offsets
                .get(&outer_id)
                .map_or(0., |offset| offset[1])
        };
        let before = source.batch_stats().declaration_passes;
        let maximum = {
            let g = &source.adapter.input_layouts[&editor];
            g.layout.metrics().height - g.key.size[1]
        };
        assert!(maximum > 160.);
        assert!(source.handle_event(wheel(150.)).request_redraw);
        frame(&mut source);
        assert_eq!(source.batch_stats().declaration_passes, before);
        assert_eq!(source.adapter.stats.input_rebuilds, 0);
        assert_eq!(source.adapter.stats.input_reuses, 1);
        assert_eq!(source.adapter.stats.scene_builds, 1);
        assert_eq!(buffer.selection_bytes(), (0, 0));
        assert_eq!(viewport_scroll(&source), 150.);
        assert_eq!(outer_scroll(&source), 0.);
        source.handle_event(UiEvent::Focus(false));
        frame(&mut source);
        source.handle_event(UiEvent::Focus(true));
        frame(&mut source);
        assert_eq!(viewport_scroll(&source), 150.);

        let primary = if cfg!(target_os = "macos") {
            plico::Modifiers::META
        } else {
            plico::Modifiers::CONTROL
        };
        source.handle_event(UiEvent::Key(plico::KeyEvent::logical(
            KeyPhase::Down,
            "Home",
            primary,
        )));
        frame(&mut source);
        assert_eq!(viewport_scroll(&source), 0.);
        assert_eq!(buffer.selection_bytes(), (0, 0));
        source.handle_event(wheel(150.));
        frame(&mut source);
        source.handle_event(key("ArrowDown"));
        frame(&mut source);
        let g = &source.adapter.input_layouts[&editor];
        assert!(viewport_scroll(&source) < 40.);
        assert!(g.caret[1] >= 0. && g.caret[3] <= f64::from(g.key.size[1]) + 1.);
        let line = buffer.selection_bytes().0;
        source.handle_event(key("PageDown"));
        frame(&mut source);
        assert!(buffer.selection_bytes().0 > line);
        assert!(source.handle_event(wheel(f64::from(maximum) + 35.)).handled);
        frame(&mut source);
        assert_eq!(viewport_scroll(&source), maximum);
        assert!(outer_scroll(&source) >= 35.);

        source.update(|view| view.read_only = true);
        frame(&mut source);
        let selected = buffer.selection_bytes();
        assert!(source.handle_event(key("Home")).handled);
        frame(&mut source);
        assert_eq!(viewport_scroll(&source), 0.);
        assert!(source.handle_event(key("PageDown")).handled);
        frame(&mut source);
        assert!(viewport_scroll(&source) > 0.);
        assert_eq!(buffer.selection_bytes(), selected);

        // A captured touch continues through the same chain if the editor
        // reaches its limit, even while its outer viewport moves.
        use plico_renderer::{
            PointerButton, PointerEvent, PointerPhase, PointerProperties, PointerType,
        };
        source.adapter.scroll_input_to(editor, 1, maximum - 10.);
        frame(&mut source);
        let [left, _, _, bottom] = source.adapter.visual_bounds(editor_id).unwrap();
        let y = f64::from(bottom.min(145.)) - 12.;
        let chain_start = outer_scroll(&source);
        for (phase, dy) in [
            (PointerPhase::Down, 0.),
            (PointerPhase::Move, -12.),
            (PointerPhase::Move, -40.),
            (PointerPhase::Cancel, -40.),
        ] {
            source.handle_event(UiEvent::Pointer(PointerEvent {
                phase,
                position: Point {
                    x: f64::from(left) + 28.,
                    y: y + dy,
                },
                button: (phase == PointerPhase::Down).then_some(PointerButton::Primary),
                buttons: u32::from(phase != PointerPhase::Cancel),
                modifiers: plico::Modifiers::empty(),
                properties: PointerProperties {
                    pointer_type: PointerType::Touch,
                    ..Default::default()
                },
            }));
            frame(&mut source);
        }
        assert_eq!(viewport_scroll(&source), maximum);
        assert!((outer_scroll(&source) - chain_start - 18.).abs() < 0.01);
        assert_eq!(buffer.selection_bytes(), selected);
        assert!(source.adapter.scroll_fling.is_none());
    }
}
