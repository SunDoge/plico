//! Pointer capture for spreadsheet-style table ranges.
use super::*;
use plico::{CollectionEvent, TableCellInput};
use plico_renderer::{Point, PointerEvent, PointerId, PointerType};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Cell {
    owner: Entity,
    row: usize,
    column: u64,
}

impl Cell {
    fn send(self, engine: &mut Engine, input: TableCellInput) {
        engine.queue_collection_event(
            self.owner,
            CollectionEvent::TableCell {
                row: self.row,
                column: self.column,
                input,
            },
        );
    }
}

struct CellHit {
    cell: Cell,
    entity: Entity,
    row_entity: Entity,
    selected: bool,
}

#[derive(Clone, Copy)]
pub(super) struct CellCapture {
    start: Cell,
    row_entity: Entity,
    last: Cell,
    pointer: PointerId,
    body: Entity,
    origin: Point,
    point: Point,
    last_tick: Duration,
    modifiers: plico::Modifiers,
    applied_on_down: bool,
    dragging: bool,
}

#[derive(Clone, Copy)]
pub(super) struct CellClick {
    cell: Cell,
    pointer: PointerId,
    position: Point,
    time: Duration,
}

impl CellCapture {
    fn extend(&mut self, engine: &mut Engine, target: Cell, force: bool) -> bool {
        if !force && target == self.last {
            return false;
        }
        self.last = target;
        target.send(
            engine,
            TableCellInput::Drag {
                from_row: self.start.row,
                from_column: self.start.column,
                modifiers: self.modifiers,
            },
        );
        true
    }
}

impl Adapter {
    fn table_cell_at(&self, engine: &Engine, hit: Entity, point: Point) -> Option<CellHit> {
        let owner = Self::collection_owner(engine, hit)?;
        let style = engine.node(owner)?.style;
        if !(style.table_cell_select || style.table_cell_menu) || !self.modal_allows(engine, owner)
        {
            return None;
        }
        let row = std::iter::successors(Some(hit), |&entity| engine.parent(entity))
            .take_while(|&entity| entity != owner)
            .find_map(|entity| {
                let node = engine.node(entity)?;
                (matches!(
                    node.style.role,
                    Some(plico::WidgetRole::TableRow | plico::WidgetRole::TreeItem)
                ) && node.style.collection_item.is_some())
                .then_some(node)
            })?;
        let (position, _, _) = row.style.collection_item?;
        for pinned in [true, false] {
            for &entity in row.children.iter().rev() {
                let node = engine.node(entity)?;
                let Some(column) = node.style.table_size_probe else {
                    continue;
                };
                if (node.style.sticky_inline_start.is_some()
                    || node.style.sticky_inline_end.is_some())
                    == pinned
                    && self
                        .backend_id(entity)
                        .is_some_and(|id| self.visual_contains(id, point.x, point.y))
                {
                    let selected = if node.style.role == Some(plico::WidgetRole::TableRowHeader) {
                        row.style.selected
                    } else {
                        node.style.selected
                    };
                    return Some(CellHit {
                        cell: Cell {
                            owner,
                            row: position - 1,
                            column,
                        },
                        entity,
                        row_entity: row.entity,
                        selected: selected == Some(true),
                    });
                }
            }
        }
        None
    }

    pub(super) fn table_cell_pointer_down(
        &mut self,
        engine: &mut Engine,
        hit: Option<Entity>,
        pointer: PointerEvent,
    ) -> bool {
        if pointer.properties.pointer_type == PointerType::Touch {
            return false;
        }
        let Some(hit) = hit else { return false };
        let secondary = pointer.button == Some(PointerButton::Secondary);
        // Primary interactions in nested controls do not begin a cell drag.
        if !secondary
            && !engine
                .node(hit)
                .is_some_and(|node| node.kind == Kind::CollectionItem)
        {
            return false;
        }
        let Some(CellHit {
            cell,
            entity,
            row_entity,
            selected,
        }) = self.table_cell_at(engine, hit, pointer.position)
        else {
            return false;
        };
        let Some(owner) = engine.node(cell.owner) else {
            return false;
        };
        let style = owner.style;
        if secondary {
            let custom = Self::context_menu_owner(engine, hit);
            if !style.table_cell_menu && custom.is_none() && hit != row_entity {
                return false;
            }
            self.hovered = Some(hit);
            self.last_activation_click = None;
            self.table_cell_click = None;
            if !style.table_menu_keeps_selection {
                if style.table_cell_select {
                    if !selected {
                        cell.send(
                            engine,
                            TableCellInput::Select {
                                modifiers: plico::Modifiers::empty(),
                            },
                        );
                    }
                    self.focused = Some(cell.owner);
                    self.focus_visible = false;
                } else if style.collection_multi
                    && engine
                        .node(row_entity)
                        .is_some_and(|row| row.style.selected != Some(true))
                {
                    self.activate_collection_item(
                        engine,
                        row_entity,
                        plico::Modifiers::empty(),
                        false,
                    );
                }
            }
            self.secondary_pressed = custom.or(Some(entity));
            return true;
        }
        if !style.table_cell_select {
            return false;
        }
        let Some(body) = self.backend_id(hit).and_then(|id| {
            self.placed_ancestors(id)
                .find(|node| node.scroll.scrollable[1])
                .and_then(|node| self.reverse.get(&node.node_id).copied())
        }) else {
            return false;
        };
        self.focused = Some(cell.owner);
        self.focus_visible = false;
        self.hovered = Some(hit);
        self.last_activation_click = None;
        if !selected {
            cell.send(
                engine,
                TableCellInput::Select {
                    modifiers: pointer.modifiers,
                },
            );
        }
        self.table_cell_capture = Some(CellCapture {
            start: cell,
            row_entity,
            last: cell,
            pointer: pointer.properties.id,
            body,
            origin: pointer.position,
            point: pointer.position,
            last_tick: engine.time().now,
            modifiers: pointer.modifiers,
            applied_on_down: !selected,
            dragging: false,
        });
        true
    }

    pub(super) fn table_cell_secondary_up(
        &mut self,
        engine: &mut Engine,
        hit: Option<Entity>,
        point: Point,
    ) -> bool {
        let Some(pressed) = self.secondary_pressed else {
            return false;
        };
        if !engine
            .node(pressed)
            .is_some_and(|node| node.style.table_size_probe.is_some())
        {
            return false;
        }
        self.secondary_pressed = None;
        if let Some(hit) = hit
            .and_then(|hit| self.table_cell_at(engine, hit, point))
            .filter(|cell| cell.entity == pressed)
        {
            let cell = hit.cell;
            if engine
                .node(cell.owner)
                .is_some_and(|node| node.style.table_cell_menu)
            {
                engine.queue_collection_event(
                    cell.owner,
                    CollectionEvent::TableCellMenu {
                        row: cell.row,
                        column: cell.column,
                    },
                );
            } else {
                engine.queue_secondary_click(pressed);
            }
        }
        true
    }

    pub(super) fn table_cell_capture_event(
        &mut self,
        engine: &mut Engine,
        event: &UiEvent,
    ) -> bool {
        let Some(mut capture) = self.table_cell_capture else {
            return false;
        };
        let valid = self.modal_allows(engine, capture.start.owner)
            && engine
                .node(capture.start.owner)
                .is_some_and(|node| node.style.table_cell_select && !node.style.disabled);
        let canceled = matches!(event, UiEvent::Focus(false))
            || matches!(event, UiEvent::Key(key) if key.phase == KeyPhase::Down && key.key == "Escape");
        if !valid || canceled {
            capture.last.send(engine, TableCellInput::EndDrag);
            self.table_cell_capture = None;
            self.table_cell_click = None;
            return canceled && matches!(event, UiEvent::Key(_));
        }
        let UiEvent::Pointer(pointer) = event else {
            return false;
        };
        if pointer.properties.id != capture.pointer {
            return false;
        }
        let released =
            pointer.phase == PointerPhase::Up && pointer.button == Some(PointerButton::Primary);
        if pointer.phase == PointerPhase::Cancel
            || (matches!(pointer.phase, PointerPhase::Enter | PointerPhase::Move)
                && pointer.buttons == 0)
        {
            capture.last.send(engine, TableCellInput::EndDrag);
            self.table_cell_capture = None;
            self.table_cell_click = None;
            return true;
        }
        if pointer.phase != PointerPhase::Move && !released {
            return false;
        }
        self.pointer_position = Some((pointer.position.x, pointer.position.y));
        let was_dragging = capture.dragging;
        capture.dragging |= (pointer.position.x - capture.origin.x)
            .hypot(pointer.position.y - capture.origin.y)
            >= 4.;
        capture.point = pointer.position;
        if !was_dragging {
            capture.last_tick = engine.time().now;
        }
        let target = self.captured_cell(engine, capture);
        if capture.dragging {
            if let Some(target) = target {
                capture.extend(engine, target, !was_dragging);
            }
            self.table_cell_click = None;
        } else if released && target == Some(capture.start) {
            if !capture.applied_on_down {
                capture.start.send(
                    engine,
                    TableCellInput::Select {
                        modifiers: capture.modifiers,
                    },
                );
            }
            let now = engine.time().now;
            let double = self.table_cell_click.take().is_some_and(|click| {
                click.cell == capture.start
                    && click.pointer == capture.pointer
                    && self.multi_click_settings().accepts(
                        click.position,
                        pointer.position,
                        now.saturating_sub(click.time),
                    )
            });
            self.collection_rename_click(
                engine,
                capture.row_entity,
                pointer.position,
                !capture.applied_on_down && capture.modifiers.is_empty(),
                double,
            );
            if double {
                capture.start.send(engine, TableCellInput::Submit);
            } else {
                self.table_cell_click = Some(CellClick {
                    cell: capture.start,
                    pointer: capture.pointer,
                    position: pointer.position,
                    time: now,
                });
            }
        }
        self.table_cell_capture = (!released).then_some(capture);
        if released && capture.dragging {
            capture.last.send(engine, TableCellInput::EndDrag);
        }
        true
    }
    fn captured_cell(&self, engine: &Engine, capture: CellCapture) -> Option<Cell> {
        let mut point = capture.point;
        if capture.dragging {
            let bounds = self.visible_bounds(self.backend_id(capture.body)?)?;
            let [left, top, right, bottom] = bounds.map(f64::from);
            if right - left <= 0.01 || bottom - top <= 0.01 {
                return None;
            }
            point.x = point.x.clamp(left, right - 0.01);
            point.y = point.y.clamp(top, bottom - 0.01);
        }
        self.hit(engine, point.x, point.y)
            .and_then(|hit| self.table_cell_at(engine, hit, point))
            .map(|hit| hit.cell)
            .filter(|cell| cell.owner == capture.start.owner)
    }

    fn selection_scroll(
        &self,
        capture: CellCapture,
        axis: usize,
    ) -> Option<(NodeId, f32, f32, f32)> {
        let id = self.backend_id([capture.start.owner, capture.body][axis])?;
        let index = *self.placed_indices.get(&id)?;
        let scroll = self.placed[index].scroll;
        if !scroll.scrollable[axis] || scroll.range[axis] <= 0. {
            return None;
        }
        let local = self.layout_point(id, capture.point.x, capture.point.y)?;
        let at = [local.x, local.y][axis] as f32;
        let start = scroll.port[axis];
        let end = scroll.port[axis + 2];
        let speed = crate::scroll_motion::edge_scroll_speed(at, start, end);
        let offset = self
            .scroll_offsets
            .get(&id)
            .map_or(scroll.offset[axis], |offset| offset[axis]);
        Some((id, offset, scroll.range[axis], speed))
    }

    pub(crate) fn table_cell_scroll_pending(&self, engine: &Engine) -> bool {
        self.table_cell_capture.is_some_and(|capture| {
            capture.dragging
                && self.modal_allows(engine, capture.start.owner)
                && engine
                    .node(capture.start.owner)
                    .is_some_and(|node| node.style.table_cell_select && !node.style.disabled)
                && (0..2).any(|axis| {
                    self.selection_scroll(capture, axis)
                        .is_some_and(|(_, offset, range, speed)| {
                            (speed > 0. && offset < range) || (speed < 0. && offset > 0.)
                        })
                })
        })
    }

    pub(crate) fn advance_table_cell_scroll(&mut self, now: Duration, engine: &Engine) -> bool {
        let pending = self.table_cell_scroll_pending(engine);
        let Some(mut capture) = self.table_cell_capture else {
            return false;
        };
        let elapsed = (now.saturating_sub(capture.last_tick).as_secs_f32() * 60.).min(3.);
        capture.last_tick = now;
        self.table_cell_capture = Some(capture);
        if !pending || elapsed <= 0. {
            return false;
        }
        let mut changed = false;
        for axis in 0..2 {
            if let Some((id, offset, range, speed)) = self.selection_scroll(capture, axis) {
                let next = (offset + speed * elapsed).clamp(0., range);
                if next != offset {
                    self.scroll_to(id, axis, next, false, now);
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn retarget_table_cell_drag(&mut self, engine: &mut Engine) -> bool {
        let Some(mut capture) = self.table_cell_capture.filter(|capture| capture.dragging) else {
            return false;
        };
        let changed = self
            .captured_cell(engine, capture)
            .is_some_and(|target| capture.extend(engine, target, false));
        self.table_cell_capture = Some(capture);
        changed
    }
}
