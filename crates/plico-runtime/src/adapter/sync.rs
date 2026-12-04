//! Retained node synchronization and paint construction.
use super::*;
use plico_renderer::style::PaintFlags;
use plico_renderer::{PaintScene, Scene, style::MotionTransform};

impl Adapter {
    pub(super) fn sync_sampled_drawings(&mut self, engine: &Engine) {
        while let Some(entity) = self.sampled_drawings.pop() {
            let (Some(retained), Some(drawing)) =
                (self.nodes.get_mut(&entity), engine.drawing(entity))
            else {
                continue;
            };
            if retained
                .paint_key
                .drawing
                .as_ref()
                .is_some_and(|previous| Arc::ptr_eq(previous, drawing))
            {
                // Regular synchronization already recorded this sample.
                continue;
            }
            retained.paint_key.drawing = Some(Arc::clone(drawing));
            self.tree.get_node_context_mut(retained.id).unwrap().widget =
                Some(draw(drawing, retained.paint_key.theme));
            self.paint_dirty.push(retained.id);
            self.stats.paint_writes += 1;
            self.stats.changes.insert(plico::Changes::PAINT);
        }
    }

    pub(super) fn sync(
        &mut self,
        engine: &Engine,
        e: Entity,
        live: &mut HashSet<Entity>,
        width: f32,
        height: f32,
        recursive: SyncMode,
    ) -> NodeId {
        if !live.insert(e) {
            return self.nodes[&e].id;
        }
        self.stats.sync_visits += 1;
        let n = engine.node(e).unwrap();
        self.selection_dirty |= if n.style.selectable {
            self.selectable_nodes.insert(e)
        } else {
            self.selectable_nodes.remove(&e)
        };
        self.selection_dirty |= self.nodes.get(&e).is_some_and(|retained| {
            retained.paint_key.style.selection_excluded != n.style.selection_excluded
        });
        for (set, member) in [
            (
                &mut self.control_align_nodes,
                super::aligns_control_text(n.kind, &n.style),
            ),
            (&mut self.input_align_nodes, n.kind == Kind::TextInput),
            (&mut self.collection_editors, n.style.collection_editor),
            (&mut self.refresh_nodes, n.style.pull_refresh.is_some()),
            (
                &mut self.slider_nodes,
                n.kind == Kind::Slider
                    || (n.kind == Kind::ValueControl
                        && n.numeric.is_some_and(|range| range.high.is_some())),
            ),
            (&mut self.shader_nodes, n.kind == Kind::Shader),
            (
                &mut self.tooltip_nodes,
                n.style.component_tooltip || engine.tooltip_text(e).is_some(),
            ),
            (&mut self.toolbar_nodes, n.style.uses_toolbar_overflow()),
        ] {
            if member {
                set.insert(e);
            } else {
                set.remove(&e);
            }
        }
        let mut target = n.style;
        if target.input_invalid && n.kind == Kind::TextInput {
            target.border_color = Token::Danger;
        }
        if target.input_field_focus
            && Self::field_focus_editor(engine, e)
                .and_then(|editor| engine.node(editor))
                .is_some_and(|editor| editor.style.input_invalid)
        {
            target.border_color = Token::Danger;
        }
        let styled_button = n.kind == Kind::Button || n.style.styled_button;
        if n.style.styled_button && n.style.disabled {
            // Core attenuates composed buttons for all backends. This backend
            // moves that attenuation into the host-owned interaction weights.
            target.opacity /= 0.45;
        }
        if self.slider_nodes.contains(&e) {
            target.checked = self.pressed == Some(e);
        }
        if styled_button && !target.material_background {
            // Constructors give ordinary buttons their face. An explicitly
            // empty face (ghost / toolbar) must stay transparent at rest.
            let inferred = match target.background {
                Some(Token::Control) => (Some(Token::ControlHover), Some(Token::ControlPressed)),
                Some(Token::Accent) => (Some(Token::AccentHover), Some(Token::AccentPressed)),
                _ => (None, None),
            };
            target.hover_background = target.hover_background.or(inferred.0);
            target.pressed_background = target.pressed_background.or(inferred.1);
        }
        // Text inputs keep their fill under the pointer and report hover on
        // the border instead (MyGO `inputBorder`), so they never infer a
        // Control/Accent hover fill from their base color.
        if n.interactive()
            && !styled_button
            && !target.disabled
            && n.kind != Kind::TextInput
            && !self.is_select_option(engine, e)
        {
            let base = target
                .background
                .or((n.kind == Kind::Button).then_some(Token::Control));
            let inferred = match base {
                Some(Token::Control) => (Some(Token::ControlHover), Some(Token::ControlPressed)),
                Some(Token::Accent) => (Some(Token::AccentHover), Some(Token::AccentPressed)),
                _ => (None, None),
            };
            if self.pressed == Some(e) {
                target.background = target.pressed_background.or(inferred.1).or(base);
            } else if self.hovered == Some(e) {
                target.background = target.hover_background.or(inferred.0).or(base);
            } else {
                target.background = base;
            }
        }
        let visual_style =
            self.motions
                .style(e, target, engine.theme(), !self.nodes.contains_key(&e));
        let sidebar_focus = self.focus_visible
            && target.selected == Some(true)
            && self
                .focused
                .is_some_and(|focus| Self::sidebar_owner(engine, e) == Some(focus));
        let (visual_style, focus_progress) = if styled_button {
            self.motions.button_style(
                e,
                visual_style,
                engine.theme(),
                button_state::Interaction {
                    hovered: self.hovered == Some(e) && !target.material_background,
                    pressed: self.pressed == Some(e) && !target.material_background,
                    focused: sidebar_focus || (self.focus_visible && self.focused == Some(e)),
                    disabled: target.disabled,
                },
            )
        } else {
            self.motions.remove_button(e);
            (visual_style, if sidebar_focus { 1. } else { 0. })
        };
        let checked_progress = self.motions.checked(e, n.style.checked);
        let raster_correction = self
            .motions
            .raster_scale(e)
            .filter(|_| {
                visual_style.scale[0] > 0. && visual_style.scale[0] == visual_style.scale[1]
            })
            .map(|scale| (scale / f64::from(visual_style.scale[0])) as f32)
            .filter(|correction| (*correction - 1.).abs() > 1e-6);
        let bitmap = (n.kind == Kind::Image).then(|| engine.bitmap(e)).flatten();
        let bitmap_id = bitmap.map(|b| b.pixel_blob().id());
        let picture = if let Some(bitmap) = bitmap {
            let previous = self
                .nodes
                .get(&e)
                .filter(|r| r.paint_key.bitmap_id == bitmap_id)
                .and_then(|r| self.tree.get_node_context(r.id))
                .and_then(|p| p.image.clone());
            Some(Picture::Bitmap(previous.unwrap_or_else(|| {
                Arc::new(plico_renderer::image::RasterImage::from_bitmap(bitmap))
            })))
        } else if n.kind == Kind::Svg {
            cached_svg(
                &mut self.svg_cache,
                &mut self.stats,
                self.resource_generation,
                n.content,
                svg_color(n.content, visual_style, engine.theme()),
            )
            .map(Picture::Vector)
        } else if n.kind == Kind::Image {
            cached_image(
                &mut self.image_cache,
                &mut self.stats,
                self.resource_generation,
                n.content,
                visual_style.image_placement.max_side,
            )
        } else {
            None
        };
        let (image, svg) = match picture {
            Some(Picture::Bitmap(bitmap)) => (Some(bitmap), None),
            Some(Picture::Vector(vector)) => (None, Some(vector)),
            None => (None, None),
        };
        let picture_size = image
            .as_ref()
            .map(|i| i.size())
            .or_else(|| svg.as_ref().map(|s| s.size()));
        let picture_size = if visual_style.image_placement.icon_mask {
            let em = f32::from(visual_style.font_size);
            let aspect = picture_size
                .filter(|size| size[1] > 0.)
                .map_or(1., |[w, h]| w / h);
            Some([em * aspect, em])
        } else {
            picture_size
        };
        let is_control = n.interactive();
        if recursive != SyncMode::Node
            && is_control
            && n.kind != Kind::Overlay
            && !visual_style.disabled
            && visual_style.tab_stop
        {
            self.tab_order.push(e);
        }
        let children: Vec<_> = if recursive != SyncMode::Node {
            n.children
                .iter()
                .map(|c| {
                    if recursive != SyncMode::Full && self.nodes.contains_key(c) {
                        self.nodes[c].id
                    } else {
                        self.sync(engine, *c, live, width, height, recursive)
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        // Reuse the retained layout for paint/text/transform-only updates.
        // Grid templates remain conservative: variable-size grid data lives
        // outside Copy Style, so layout_eq alone cannot validate them.
        let rebuild_layout = self.nodes.get(&e).is_none_or(|previous| {
            n.grid.is_some()
                || (matches!(n.kind, Kind::Image | Kind::Svg)
                    && self
                        .tree
                        .get_node_context(previous.id)
                        .and_then(|paint| paint.intrinsic_size)
                        != picture_size)
                || previous.had_grid
                || previous.paint_key.kind != n.kind
                || (matches!(n.kind, Kind::Switch | Kind::Checkbox)
                    && previous.paint_key.theme.metrics != engine.theme().metrics)
                || !visual_style.layout_eq(previous.paint_key.style)
                || (n.kind == Kind::Root
                    && previous.style.size
                        != Size {
                            width: length(width),
                            height: length(height),
                        })
        });
        let style = rebuild_layout.then(|| {
            self.stats.layout_style_builds += 1;
            let mut style = taffy::Style {
                display: Display::Flex,
                overflow: taffy::geometry::Point {
                    x: if visual_style.scroll_x {
                        taffy::Overflow::Scroll
                    } else if visual_style.clip || visual_style.scroll_y {
                        taffy::Overflow::Hidden
                    } else {
                        taffy::Overflow::Visible
                    },
                    y: if visual_style.scroll_y {
                        taffy::Overflow::Scroll
                    } else if visual_style.clip || visual_style.scroll_x {
                        taffy::Overflow::Hidden
                    } else {
                        taffy::Overflow::Visible
                    },
                },
                flex_direction: if matches!(n.kind, Kind::Row | Kind::ButtonBase) {
                    FlexDirection::Row
                } else {
                    FlexDirection::Column
                },
                align_items: visual_style.align.map_or_else(
                    || {
                        if matches!(
                            n.kind,
                            Kind::Root | Kind::Column | Kind::Dialog | Kind::TooltipAnchor
                        ) {
                            AlignItems::STRETCH
                        } else {
                            AlignItems::CENTER
                        }
                    },
                    |align| match align {
                        plico::Align::Start => AlignItems::START,
                        plico::Align::Center => AlignItems::CENTER,
                        plico::Align::End => AlignItems::END,
                        plico::Align::Stretch => AlignItems::STRETCH,
                        plico::Align::Baseline => AlignItems::BASELINE,
                    },
                ),
                justify_content: visual_style
                    .justify
                    .map_or(JustifyContent::NORMAL, |justify| match justify {
                        plico::Justify::Start => JustifyContent::START,
                        plico::Justify::Center => JustifyContent::CENTER,
                        plico::Justify::End => JustifyContent::END,
                        plico::Justify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
                        plico::Justify::SpaceAround => JustifyContent::SPACE_AROUND,
                        plico::Justify::SpaceEvenly => JustifyContent::SPACE_EVENLY,
                        plico::Justify::Stretch => JustifyContent::STRETCH,
                    }),
                flex_wrap: if visual_style.wrap {
                    FlexWrap::Wrap
                } else {
                    FlexWrap::NoWrap
                },
                flex_grow: visual_style.grow,
                min_size: Size {
                    width: visual_style.min_width.map_or(length(0.), length),
                    height: visual_style.min_height.map_or(auto(), length),
                },
                max_size: Size {
                    width: visual_style.max_width.map_or(auto(), length),
                    height: visual_style.max_height.map_or(auto(), length),
                },
                gap: Size {
                    width: length(visual_style.gap),
                    height: length(visual_style.gap),
                },
                border: {
                    let [top, right, bottom, left] = visual_style.resolved_border_widths();
                    Rect {
                        left: length(left),
                        right: length(right),
                        top: length(top),
                        bottom: length(bottom),
                    }
                },
                padding: Rect {
                    left: length(visual_style.horizontal_padding()),
                    right: length(visual_style.horizontal_padding()),
                    top: length(visual_style.vertical_padding()),
                    bottom: length(visual_style.vertical_padding()),
                },
                size: Size {
                    width: visual_style.width_percent.map_or_else(
                        || visual_style.width.map_or(auto(), length),
                        |v| percent(v / 100.),
                    ),
                    height: visual_style.height_percent.map_or_else(
                        || visual_style.height.map_or(auto(), length),
                        |v| percent(v / 100.),
                    ),
                },
                flex_shrink: if is_control && !visual_style.layout.shrink_control {
                    0.
                } else {
                    visual_style.shrink
                },
                ..Default::default()
            };
            if let Some([left, top]) = visual_style.absolute {
                style.position = Position::Absolute;
                style.inset.left = length(left);
                style.inset.top = length(top);
            }
            if visual_style.overlay {
                style.position = Position::Absolute;
                style.inset = Rect {
                    left: length(0.),
                    right: length(0.),
                    top: length(0.),
                    bottom: length(0.),
                };
                style.size = Size {
                    width: percent(1.),
                    height: percent(1.),
                };
            }
            if n.kind == Kind::Root {
                style.size = Size {
                    width: length(width),
                    height: length(height),
                };
            }
            if is_control
                && !matches!(n.kind, Kind::ButtonBase | Kind::Overlay)
                && !visual_style.layout.slider_content_box
                && visual_style.layout.input_line_limits.is_none()
                && (visual_style.control_chrome || !matches!(n.kind, Kind::Switch | Kind::Checkbox))
            {
                style.min_size.height = visual_style.min_height.map_or(length(36.), length);
                style.padding = Rect {
                    left: length(visual_style.horizontal_padding()),
                    right: length(visual_style.horizontal_padding()),
                    top: length(visual_style.vertical_padding()),
                    bottom: length(visual_style.vertical_padding()),
                };
            }
            plico::taffy_layout::apply(&mut style, visual_style, n.grid);
            if let Some([w, h]) = picture_size
                && h > 0.
            {
                let ratio = *style.aspect_ratio.get_or_insert(w / h);
                if visual_style.image_placement.icon_mask
                    && style.size.height == auto()
                    && style.size.width == auto()
                {
                    style.size = Size {
                        width: length(h * ratio),
                        height: length(h),
                    };
                }
            }
            if visual_style.control_chrome && matches!(n.kind, Kind::Switch | Kind::Checkbox) {
                style.padding.left =
                    length(toggle::left_padding(n.kind, visual_style, engine.theme()));
            }
            style
        });
        let motion_transform = if visual_style.scale == [1.; 2]
            && target.scale == [1.; 2]
            && visual_style.translate != [0.; 2]
        {
            MotionTransform::RestingTranslation([0.; 2])
        } else {
            MotionTransform::None
        };
        let key = PaintKey {
            bitmap_id,
            style: visual_style,
            kind: n.kind,
            theme: engine.theme(),
            hovered: self.hovered == Some(e),
            pressed: self.pressed == Some(e),
            focused: (self.focus_visible || n.kind == Kind::TextInput) && self.focused == Some(e),
            checked_progress,
            focus_progress,
            raster_correction,
            motion_transform,
            centered_baseline: n.field_control
                && matches!(
                    n.kind,
                    Kind::TextInput | Kind::Button | Kind::Switch | Kind::Checkbox | Kind::Slider
                ),
            drawing: engine.drawing(e).cloned(),
        };
        let visual_style = key.style;
        let font_family = resolve_font_family(visual_style.font_family, &self.font_family);
        if !self.nodes.contains_key(&e) {
            let id = self
                .tree
                .new_leaf_with_context(
                    style.as_ref().expect("new node layout").clone(),
                    Paint::default(),
                )
                .unwrap();
            self.nodes.insert(
                e,
                Retained {
                    id,
                    style: style.as_ref().expect("new node layout").clone(),
                    paint_key: key.clone(),
                    spans: n.spans.to_vec(),
                    text: Arc::from(n.content),
                    children: Vec::new(),
                    layout: None,
                    toggle_line_height: None,
                    had_grid: n.grid.is_some(),
                },
            );
            // Force the initial paint write, even for an empty label.
            self.reverse.insert(id, e);
            self.geometry_dirty = true;
            self.stats.created += 1;
            let mut paint = make_paint(
                n.kind,
                visual_style,
                self.nodes[&e].text.clone(),
                engine.theme(),
                (key.hovered, key.pressed, key.focused, key.checked_progress),
                font_family.clone(),
            );
            if styled_button || key.focus_progress > 0. {
                set_focus_ring(
                    &mut paint,
                    &visual_style,
                    engine.theme(),
                    key.focus_progress,
                );
            }
            paint.text_runs = rich_runs(n.spans, visual_style, engine.theme());
            paint
                .flags
                .set(PaintFlags::CENTERED_BASELINE, key.centered_baseline);
            paint.raster_scale_correction = raster_correction.unwrap_or(1.);
            paint.motion_transform = motion_transform;
            paint
                .flags
                .set(PaintFlags::IMAGE_COVER, visual_style.image_cover);
            paint.intrinsic_size = picture_size;
            paint.svg = svg.clone();
            paint.image = image.clone();
            paint.set_picture_placement(visual_style.image_placement);
            paint.widget = key
                .drawing
                .as_deref()
                .map(|drawing| draw(drawing, key.theme));
            self.tree.set_node_context(id, Some(paint)).unwrap();
            self.stats.paint_writes += 1;
        }
        if matches!(n.kind, Kind::Svg | Kind::Image) {
            let retained = &self.nodes[&e];
            let id = retained.id;
            if !visual_style.image_placement.animate_replacement {
                self.picture_motions.remove(&id);
            } else if (retained.paint_key.bitmap_id != bitmap_id
                || retained.text.as_ref() != n.content)
                && (svg.is_some() || image.is_some())
                && !engine.window_occluded()
                && self
                    .visible_bounds(id)
                    .is_some_and(|[l, t, r, b]| r > 0. && b > 0. && l < width && t < height)
            {
                let old = self.tree.get_node_context(id).unwrap();
                self.picture_motions
                    .insert(id, picture_motion::Replacement::new(old, engine.time().now));
            }
        }
        let retained = self.nodes.get_mut(&e).unwrap();
        retained.had_grid = n.grid.is_some();
        if let Some(style) = style
            && retained.style != style
        {
            // Overflow changes alter descendant clips and scrollport membership
            // even when Taffy produces exactly the same boxes.
            if retained.style.overflow != style.overflow {
                self.topology_roots.insert(e);
            }
            self.tree.set_style(retained.id, style.clone()).unwrap();
            retained.style = style;
            self.stats.style_writes += 1;
            self.geometry_dirty = true;
            self.geometry_roots.insert(e);
        }
        if visual_style.layout.input_line_limits
            != retained.paint_key.style.layout.input_line_limits
            || visual_style.layout.input_line_height
                != retained.paint_key.style.layout.input_line_height
        {
            self.tree.mark_dirty(retained.id).unwrap();
            self.geometry_dirty = true;
            self.geometry_roots.insert(e);
        }
        let visual_changes = visual_style.changes_from(retained.paint_key.style);
        self.stats.changes |= visual_changes;
        self.popup_motion_changed |=
            visual_style.popup_motion != retained.paint_key.style.popup_motion;
        if visual_changes.contains(plico::Changes::TRANSFORM)
            || visual_style.opacity != retained.paint_key.style.opacity
        {
            self.presentation_dirty = true;
            self.presentation_roots.insert(retained.id);
        }
        let drawing_changed = match (&key.drawing, &retained.paint_key.drawing) {
            (Some(current), Some(previous)) => !Arc::ptr_eq(current, previous),
            (None, None) => false,
            _ => true,
        };
        let paint_needed = (matches!(
            n.kind,
            Kind::Switch | Kind::Checkbox | Kind::Slider | Kind::TextInput
        ) && visual_changes.contains(plico::Changes::LAYOUT))
            || visual_changes.intersects(plico::Changes::PAINT | plico::Changes::MEASURE)
            || retained.paint_key.kind != key.kind
            || retained.paint_key.theme != key.theme
            || drawing_changed
            || retained.paint_key.bitmap_id != bitmap_id
            || retained.paint_key.focus_progress != key.focus_progress
            || (
                retained.paint_key.hovered,
                retained.paint_key.pressed,
                retained.paint_key.focused,
                retained.paint_key.checked_progress,
            ) != (key.hovered, key.pressed, key.focused, key.checked_progress)
            || retained.text.as_ref() != n.content
            || retained.spans != n.spans
            || self
                .tree
                .get_node_context(retained.id)
                .unwrap()
                .font_family
                .as_deref()
                != Some(font_family.as_ref());
        if paint_needed
            || retained.paint_key.raster_correction != raster_correction
            || retained.paint_key.motion_transform != motion_transform
        {
            self.stats.changes.insert(plico::Changes::PAINT);
            // This is the single retained paint mutation path: invalidate all
            // text-affecting values conservatively, including rich runs/theme.
            self.control_metrics.remove(&e);
            if retained.text.as_ref() != n.content {
                retained.text = Arc::from(n.content);
            }
            let mut paint = make_paint(
                n.kind,
                key.style,
                retained.text.clone(),
                engine.theme(),
                (key.hovered, key.pressed, key.focused, key.checked_progress),
                font_family.clone(),
            );
            if styled_button || key.focus_progress > 0. {
                set_focus_ring(
                    &mut paint,
                    &visual_style,
                    engine.theme(),
                    key.focus_progress,
                );
            }
            paint.text_runs = rich_runs(n.spans, visual_style, engine.theme());
            paint
                .flags
                .set(PaintFlags::CENTERED_BASELINE, key.centered_baseline);
            retained.spans = n.spans.to_vec();
            paint.raster_scale_correction = raster_correction.unwrap_or(1.);
            paint.motion_transform = motion_transform;
            paint
                .flags
                .set(PaintFlags::IMAGE_COVER, visual_style.image_cover);
            paint.intrinsic_size = picture_size;
            paint.svg = svg;
            paint.image = image;
            paint.set_picture_placement(visual_style.image_placement);
            // Paint-only changes must not invalidate Taffy's text measurement cache.
            let old = self.tree.get_node_context(retained.id).unwrap();
            paint.widget = if drawing_changed || key.theme != retained.paint_key.theme {
                key.drawing
                    .as_deref()
                    .map(|drawing| draw(drawing, key.theme))
            } else if key.drawing.is_some() {
                old.widget.clone()
            } else {
                None
            };
            let measurement_changed = old.intrinsic_size != paint.intrinsic_size
                || old.font_family != paint.font_family
                || old.text != paint.text
                || old.font_size != paint.font_size
                || old.font_weight != paint.font_weight
                || old.flags.contains(PaintFlags::CENTERED_BASELINE)
                    != paint.flags.contains(PaintFlags::CENTERED_BASELINE)
                || old.text_runs.len() != paint.text_runs.len()
                || old
                    .text_runs
                    .iter()
                    .zip(paint.text_runs.iter())
                    .any(|(old, new)| {
                        let mut metrics = old.clone();
                        metrics.color = new.color;
                        metrics != *new
                    });
            if old.z_index != paint.z_index
                || old.sticky_insets != paint.sticky_insets
                || old.sticky_push != paint.sticky_push
                || (paint.sticky_insets.horizontal()
                    && key.style.layout.direction != retained.paint_key.style.layout.direction)
            {
                self.geometry_dirty = true;
                let container = engine.parent(e).unwrap_or(e);
                self.geometry_roots.insert(container);
                self.topology_roots.insert(container);
            }
            *self.tree.get_node_context_mut(retained.id).unwrap() = paint;
            self.paint_dirty.push(retained.id);
            if measurement_changed {
                self.stats.text_measure_invalidations += 1;
                self.geometry_dirty = true;
                self.geometry_roots.insert(e);
                self.tree.mark_dirty(retained.id).unwrap();
            }
            self.stats.paint_writes += 1;
        }
        retained.paint_key = key;
        if recursive != SyncMode::Node && retained.children != children {
            self.tree.set_children(retained.id, &children).unwrap();
            retained.children = children;
            self.stats.child_writes += 1;
            self.geometry_dirty = true;
            self.geometry_roots.insert(e);
            self.topology_roots.insert(e);
        }
        retained.id
    }
}

fn draw(drawing: &plico::drawing::Drawing, theme: Theme) -> Arc<Scene> {
    use kurbo::{Affine, Stroke};
    use plico::drawing::{DrawingCommand, PathPaint};

    let mut scene = Scene::new();
    let mut transform = Affine::IDENTITY;
    let mut stack = Vec::new();
    for command in drawing.commands() {
        match command {
            DrawingCommand::Path(path, PathPaint::Fill { color, opacity }) => scene.fill(
                peniko::Fill::NonZero,
                transform,
                resolve(*color, theme).multiply_alpha(*opacity),
                None,
                path,
            ),
            DrawingCommand::Path(
                path,
                PathPaint::TransformedFill {
                    transform: local,
                    color,
                    opacity,
                },
            ) => scene.fill_reusable_path(
                transform * *local,
                path.clone(),
                resolve(*color, theme).multiply_alpha(*opacity),
                None,
            ),
            DrawingCommand::Path(
                path,
                PathPaint::Stroke {
                    color,
                    width,
                    opacity,
                },
            ) => scene.stroke(
                &Stroke::new(*width),
                transform,
                resolve(*color, theme).multiply_alpha(*opacity),
                None,
                path,
            ),
            DrawingCommand::Path(
                path,
                PathPaint::Conic {
                    center,
                    angle,
                    stops,
                },
            ) => {
                let mut brush = peniko::Gradient::new_sweep(*center, 0., std::f32::consts::TAU);
                for stop in stops.iter() {
                    brush.stops.push(
                        (
                            stop.offset,
                            resolve(stop.color, theme).multiply_alpha(stop.opacity),
                        )
                            .into(),
                    );
                }
                let rotation = Affine::rotate_about(*angle - std::f64::consts::FRAC_PI_2, *center);
                scene.fill_reusable_path(transform, path.clone(), &brush, Some(rotation));
            }
            DrawingCommand::RoundedFill(rect, color, opacity) => {
                let color = resolve(*color, theme).multiply_alpha(*opacity);
                scene.fill_fractional_rounded_rect(transform, *rect, color);
            }
            DrawingCommand::RoundedStroke {
                rect,
                color,
                opacity,
                width,
            } => scene.stroke_fractional_rounded_rect(
                transform,
                *rect,
                resolve(*color, theme).multiply_alpha(*opacity),
                *width,
            ),
            DrawingCommand::ArcStroke {
                arc,
                color,
                opacity,
                width,
                cap,
            } => scene.stroke_circular_arc(
                transform,
                *arc,
                resolve(*color, theme).multiply_alpha(*opacity),
                *width,
                *cap,
            ),
            DrawingCommand::PushTransform(local) => {
                stack.push(transform);
                transform *= *local;
            }
            DrawingCommand::PopTransform => {
                transform = stack.pop().expect("balanced Drawing transforms");
            }
            DrawingCommand::PushClip(path) => scene.push_clip_layer(transform, path),
            DrawingCommand::PopClip => scene.pop_layer(),
        }
    }
    Arc::new(scene)
}

pub(crate) fn resolve_font_family(family: plico::FontFamily, default: &Arc<str>) -> Arc<str> {
    use plico::FontFamily;
    use std::sync::LazyLock;
    static MONO: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("monospace"));
    static SANS: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("sans-serif"));
    static SERIF: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from("serif"));
    match family {
        FontFamily::Default => default.clone(),
        FontFamily::Monospace => MONO.clone(),
        FontFamily::SansSerif => SANS.clone(),
        FontFamily::Serif => SERIF.clone(),
    }
}

fn rich_runs(
    spans: &[plico::TextSpan],
    style: plico::Style,
    theme: Theme,
) -> Arc<[plico_renderer::text::TextRun]> {
    spans
        .iter()
        .map(|span| plico_renderer::text::TextRun {
            range: span.range.clone(),
            font_size: f32::from(style.font_size)
                * f32::from(span.font_size_percent.unwrap_or(100))
                / 100.,
            font_weight: span.weight as f32,
            font_italic: span.italic,
            line_height: None,
            strikethrough: span.strikethrough,
            color: plico_renderer::text::brush_for_color(resolve(
                span.color.unwrap_or(style.foreground),
                theme,
            )),
        })
        .collect()
}
fn set_focus_ring(paint: &mut Paint, style: &plico::Style, theme: Theme, progress: f32) {
    paint.outline_offset = style
        .focus_ring_offset
        .unwrap_or(theme.metrics.focus_ring_offset);
    if progress > 0. && !style.suppress_focus_ring {
        paint.outline_width = theme.metrics.resolved_focus_ring_width();
        paint.outline_color = Some(
            resolve(style.focus_ring_color.unwrap_or(Token::Focus), theme).multiply_alpha(progress),
        );
    } else {
        paint.outline_width = 0.;
        paint.outline_color = None;
    }
}

pub(crate) fn make_paint(
    kind: Kind,
    style: plico::Style,
    text: Arc<str>,
    theme: Theme,
    interaction: (bool, bool, bool, f32),
    font_family: Arc<str>,
) -> Paint {
    let (hovered, _, focus, _) = interaction;
    let runtime_transform = [
        style.scale[0],
        0.,
        0.,
        style.scale[1],
        style.translate[0],
        style.translate[1],
    ];
    let sticky_insets = if style.layout.position == plico::Position::Absolute {
        Default::default()
    } else {
        plico_renderer::style::StickyInsets::with_units(
            style.sticky_top,
            style.sticky_bottom,
            style.sticky_inline_start,
            style.sticky_inline_end,
            style.sticky_percent,
        )
    };
    let sticky = sticky_insets.vertical() || sticky_insets.horizontal();
    let border_color = |color| {
        let color = match kind {
            Kind::TextInput if color == Token::Border => {
                rgb(crate::recipe::input_border(theme, focus, hovered))
            }
            _ => resolve(color, theme),
        };
        color.multiply_alpha(style.border_alpha)
    };
    let mut p = Paint {
        text: (!text.is_empty()
            && style.checkbox_indicator_size.is_none()
            && (matches!(kind, Kind::Text | Kind::Button)
                || (style.control_chrome && matches!(kind, Kind::Switch | Kind::Checkbox))))
        .then_some(text),
        font_size: style.font_size as f32,
        font_weight: style.font_weight as f32,
        font_family: Some(font_family),
        letter_spacing: style.letter_spacing,
        line_height: style.line_height,
        text_color: resolve(style.foreground, theme),
        backdrop_blur: style.backdrop_blur,
        foreground_blur: style.foreground_blur,
        corner_smoothing: style.corner_smoothing,
        sticky_insets,
        z_index: i32::from(sticky || style.split_axis.is_some()),
        sticky_push: style.sticky_push,
        background: style
            .background
            .map(|c| resolve(c, theme).multiply_alpha(style.background_alpha)),
        box_decoration: (style.background_gradient.is_some() || style.border_edge_colors.is_some())
            .then(|| {
                Arc::new(plico_renderer::style::BoxDecoration {
                    background_gradient: style.background_gradient.map(|g| {
                        (
                            g.angle_deg,
                            resolve(g.start, theme).multiply_alpha(style.background_alpha),
                            resolve(g.end, theme).multiply_alpha(style.background_alpha),
                        )
                    }),
                    border_edge_colors: style
                        .border_edge_colors
                        .map(|edges| edges.map(|color| color.map(border_color))),
                })
            }),
        opacity: style.opacity,
        // Absence is the canonical identity representation. Besides making
        // the retained state truthful, this lets scene encoding reuse the
        // parent world matrix instead of composing two origin translations
        // and an identity matrix for every ordinary node.
        runtime_transform: (runtime_transform != [1., 0., 0., 1., 0., 0.])
            .then_some(runtime_transform),
        border_radii: if let Some(radii) = style.corner_radii {
            CornerRadii {
                top_left: radii.top_left,
                top_right: radii.top_right,
                bottom_right: radii.bottom_right,
                bottom_left: radii.bottom_left,
            }
        } else {
            style.layout.joined_edge.map_or_else(
                || CornerRadii::uniform(style.radius),
                |edge| CornerRadii::outside(style.radius, edge.outer_right()),
            )
        },
        border: style.has_border().then(|| {
            // Explicit invalid or custom borders (Danger, literals) stay
            // exactly as declared; the default border follows the recipe.
            let width = style
                .resolved_border_widths()
                .into_iter()
                .fold(0.0_f32, f32::max);
            (width, border_color(style.border_color))
        }),
        text_align: match style.text_align {
            Some(plico::Align::Center) => plico_renderer::style::TextAlign::Center,
            Some(plico::Align::End) => plico_renderer::style::TextAlign::End,
            _ => plico_renderer::style::TextAlign::Start,
        },
        wrap_text: !style.text_ellipsis && !style.text_no_wrap,
        text_ellipsis: style.text_ellipsis,
        flags: {
            let mut flags = if style.text_underline() {
                PaintFlags::UNDERLINE
            } else {
                PaintFlags::empty()
            };
            flags.set(PaintFlags::TABULAR_NUMS, style.tabular_nums);
            flags.with_joined_edge(style.layout.joined_edge)
        },
        ..Default::default()
    };
    for (shadow, inset) in [
        (style.ambient_shadow, false),
        (style.shadow, false),
        (style.inset_shadow, true),
    ]
    .into_iter()
    .filter_map(|(shadow, inset)| shadow.map(|shadow| (shadow, inset)))
    .filter(|(s, _)| s.opacity > 0.)
    {
        p.shadows.push(plico_renderer::style::Shadow {
            inset,
            offset_x: shadow.offset_x,
            offset_y: shadow.offset_y,
            spread: shadow.spread,
            std_dev: shadow.blur / 2.,
            color: resolve(shadow.color, theme).multiply_alpha(shadow.opacity),
            radius: None,
        });
    }
    if let Some(color) = style.table_cell_cursor {
        p.outline_width = 1.;
        p.outline_offset = -1.;
        p.outline_color = Some(resolve(color, theme));
    }
    if style.scroll_x || style.scroll_y {
        p.scrollbar = Some(crate::scrollbar_visibility::themed_scrollbar(theme));
    }
    if interactive(kind) || style.clickable_layout {
        if style.disabled && !matches!(kind, Kind::ButtonBase | Kind::Button) {
            p.opacity *= 0.45;
        }
        // MyGO paint.go explicitly excludes kindInput from the generic
        // keyboard ring: inputBorder already provides its focus indicator.
        if focus
            && !style.suppress_focus_ring
            && (style.focus_ring_offset.is_some()
                || style.focus_ring_color.is_some()
                || style.control_chrome
                || style.clickable_layout
                || style.slider_grab_width.is_some()
                || style.layout.slider_content_box
                || matches!(kind, Kind::Switch | Kind::Checkbox))
            && kind != Kind::TextInput
        {
            set_focus_ring(&mut p, &style, theme, 1.);
        }
    }

    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paint(style: plico::Style) -> Paint {
        make_paint(
            Kind::Column,
            style,
            Arc::from(""),
            Theme::default(),
            (false, false, false, 0.),
            Arc::from("sans-serif"),
        )
    }

    #[test]
    fn literal_alpha_multiplies_authored_background_opacity() {
        let paint = paint(plico::Style {
            background: Some(plico::Color::Rgba(0x44aaff80)),
            background_alpha: 0.5,
            ..Default::default()
        });
        assert_eq!(
            paint.background,
            Some(Color::from_rgba8(0x44, 0xaa, 0xff, 0x40))
        );
    }

    #[test]
    fn progress_container_label_is_only_drawn_by_its_text_child() {
        for kind in [Kind::Column, Kind::Text] {
            let paint = make_paint(
                kind,
                Default::default(),
                Arc::from("Completion"),
                Theme::default(),
                (false, false, false, 0.),
                Arc::from("sans-serif"),
            );
            assert_eq!(
                paint.text.as_deref(),
                (kind == Kind::Text).then_some("Completion")
            );
        }
    }

    #[test]
    fn identity_runtime_transform_is_absent_but_motion_is_preserved() {
        assert_eq!(paint(plico::Style::default()).runtime_transform, None);

        let translated = plico::Style {
            translate: [12., -4.],
            ..Default::default()
        };
        assert_eq!(
            paint(translated).runtime_transform,
            Some([1., 0., 0., 1., 12., -4.])
        );

        let scaled = plico::Style {
            scale: [0.75, 1.25],
            ..Default::default()
        };
        assert_eq!(
            paint(scaled).runtime_transform,
            Some([0.75, 0., 0., 1.25, 0., 0.])
        );
    }
}
