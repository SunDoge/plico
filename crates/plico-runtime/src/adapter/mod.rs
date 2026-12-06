//! Retained Engine projection, layout, painting, hit testing and semantics.
use crate::{
    button_state, input, modal, scroll_motion, scrollbar_visibility, selection, shader,
    style_motion, toggle, tooltip,
};
use peniko::Color;
use plico::{Capabilities, Color as Token, Engine, Entity, Kind, Theme};
use plico_renderer::{
    EventResponse, KeyPhase, PointerButton, PointerPhase, TextContext, UiEvent,
    layout::{
        PlacedNode, compute_layout_with_widgets, flatten_subtree_with_scroll, project_scroll_into,
    },
    style::{CornerRadii, CursorStyle, Paint},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    num::NonZeroUsize,
    sync::Arc,
    time::Duration,
};
use taffy::{geometry::Rect, prelude::*};
use web_time::Instant;

mod collection_drag;
mod collection_edit;
mod drag_contact;
mod event;
mod focus;
mod gestures;
mod hit;
mod layout;
mod native_drag;
mod picking;
mod picture_motion;
mod semantics;
mod sidebar;
mod split;
mod sticky;
mod sync;
mod table_cells;
mod table_drag;
#[cfg(test)]
mod tests;
mod text_semantics;
mod toolbar;
mod touch_scroll;
mod view_input;

pub(crate) use semantics::semantic_id;
pub(crate) use sync::{make_paint, resolve_font_family};

pub(crate) fn rgb(n: u32) -> Color {
    Color::from_rgb8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn resolve(c: Token, t: Theme) -> Color {
    let rgba = t.resolve_rgba(c);
    rgb(rgba >> 8).with_alpha((rgba & 255) as f32 / 255.)
}
pub(crate) fn interactive(k: Kind) -> bool {
    k.interactive()
}
#[derive(Default, Debug, Clone, Copy)]
pub struct BackendStats {
    pub created: usize,
    pub removed: usize,
    /// Portable layout converted into a Taffy style (before equality checks).
    pub layout_style_builds: usize,
    pub style_writes: usize,
    pub paint_writes: usize,
    pub child_writes: usize,
    pub sync_micros: u128,
    pub layout_micros: u128,
    pub sync_visits: usize,
    pub layout_runs: usize,
    /// Layout calls rooted at a viewport portal, also counted in `layout_runs`.
    pub portal_layout_runs: usize,
    pub tooltip_layout_runs: usize,
    pub flatten_visits: usize,
    pub flatten_patches: usize,
    pub layout_cache_checks: usize,
    pub paint_patches: usize,
    pub presentation_visits: usize,
    pub text_measure_invalidations: usize,
    pub placed_node_clones: usize,
    pub selection_visits: usize,
    /// Paragraphs whose local selection rectangles were generated this update.
    pub selection_rect_builds: usize,
    pub slider_visits: usize,
    pub shader_visits: usize,
    pub tooltip_visits: usize,
    pub input_rebuilds: usize,
    pub input_reuses: usize,
    pub input_scroll_reuses: usize,
    pub control_align_checks: usize,
    pub input_align_checks: usize,
    pub control_metric_builds: usize,
    pub control_metric_reuses: usize,
    pub scroll_visits: usize,
    pub scene_builds: usize,
    pub scene_reuses: usize,
    pub scene_parts_rebuilt: usize,
    pub scene_parts_reused: usize,
    pub svg_parses: usize,
    /// Retained nodes visited by the last linear asset-cache liveness pass.
    pub resource_prune_visits: usize,
    /// Decoded image/SVG cache entries evicted by the last liveness pass.
    pub resource_evictions: usize,
    pub changes: plico::Changes,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SyncMode {
    Node,
    Structure,
    Full,
}
pub(super) struct ControlMetrics {
    epoch: usize,
    width: f32,
    center_horizontal: bool,
    metrics: Option<[f32; 3]>,
}
#[derive(Clone, Copy, Default)]
pub(super) struct HitSubtree {
    end: usize,
    parent: usize,
    last_child: Option<NonZeroUsize>,
    previous_sibling: Option<NonZeroUsize>,
    bounds: [f32; 4],
}
#[derive(Default)]
pub(super) struct HitCache {
    pub(super) subtrees: Vec<HitSubtree>,
    block_members: Vec<Option<std::num::NonZeroU32>>,
    blocks: Vec<hit::HitBlock>,
    invalidation: hit::HitInvalidation,
    pub(super) builds: usize,
    pub(super) checks: usize,
    pub(super) pruned: usize,
}

#[derive(Default)]
pub(super) struct SemanticCache {
    epoch: u64,
    snapshot: Option<(u64, u64, Arc<plico_renderer::SemanticSnapshot>)>,
    nodes: HashMap<Entity, plico_renderer::SemanticNode>,
    input_text: HashMap<Entity, text_semantics::InputDocument>,
    builds: usize,
    reuses: usize,
    snapshot_reuses: usize,
}

pub(super) struct Retained {
    pub(super) id: NodeId,
    pub(super) style: taffy::Style,
    pub(super) paint_key: PaintKey,
    pub(super) spans: Vec<plico::TextSpan>,
    pub(super) text: Arc<str>,
    pub(super) children: Vec<NodeId>,
    pub(super) layout: Option<taffy::Layout>,
    pub(super) toggle_geometry: Option<(f32, bool)>,
    pub(super) had_grid: bool,
}

/// Everything that feeds one node's paint: the retained copy is compared
/// against the freshly computed key to decide whether to rewrite the paint
/// payload. The progress floats animate every frame, so their comparison is
/// the "same interpolated value" check, not an epsilon test.
#[derive(Clone, PartialEq)]
pub(super) struct PaintKey {
    bitmap_id: Option<u64>,
    style: plico::Style,
    kind: Kind,
    theme: Theme,
    hovered: bool,
    pressed: bool,
    focused: bool,
    checked_progress: f32,
    focus_progress: f32,
    raster_correction: Option<f32>,
    motion_transform: plico_renderer::style::MotionTransform,
    centered_baseline: bool,
    drawing: Option<Arc<plico::drawing::Drawing>>,
}

pub(super) type SvgResult = Result<Arc<plico_renderer::svg::SvgImage>, Arc<str>>;
pub(super) struct CachedSvg {
    value: SvgResult,
    used: u64,
}
pub(super) struct SvgVariants {
    uses_current_color: bool,
    entries: HashMap<Option<u32>, CachedSvg>,
}

impl SvgVariants {
    fn color(&self, style: &plico::Style, theme: Theme) -> Option<u32> {
        (self.uses_current_color && !style.image_placement.icon_mask)
            .then(|| theme.resolve(style.foreground))
    }

    fn get_or_parse(
        &mut self,
        stats: &mut BackendStats,
        generation: u64,
        source: &str,
        style: &plico::Style,
        theme: Theme,
    ) -> Option<Arc<plico_renderer::svg::SvgImage>> {
        let color = self.color(style, theme);
        let entry = self.entries.entry(color).or_insert_with(|| {
            stats.svg_parses += 1;
            let result = match color {
                Some(color) => {
                    plico_renderer::svg::SvgImage::parse_with_current_color(source, color)
                }
                None => plico_renderer::svg::SvgImage::parse(source),
            };
            CachedSvg {
                value: result
                    .map(Arc::new)
                    .map_err(|error| Arc::from(error.to_string())),
                used: generation,
            }
        });
        entry.used = generation;
        entry.value.as_ref().ok().cloned()
    }
}

pub(super) type SvgCache = HashMap<Arc<str>, SvgVariants>;
#[derive(Clone)]
enum Picture {
    Bitmap(Arc<plico_renderer::image::RasterImage>),
    Vector(Arc<plico_renderer::svg::SvgImage>),
}
pub(super) struct CachedImage {
    value: Option<Picture>,
    used: u64,
}
pub(super) type ImageCache = HashMap<u32, HashMap<Arc<str>, CachedImage>>;
fn cached_image(
    cache: &mut ImageCache,
    stats: &mut BackendStats,
    generation: u64,
    encoded: &str,
    max_side: u32,
) -> Option<Picture> {
    if encoded.is_empty() {
        return None;
    }
    let cache = cache.entry(max_side).or_default();
    if let Some(image) = cache.get_mut(encoded) {
        image.used = generation;
        return image.value.clone();
    }
    stats.svg_parses += 1;
    let image = plico::ImageAsset::decode(encoded).and_then(|bytes| {
        if max_side != 0
            && bytes
                .strip_prefix(&[0xef, 0xbb, 0xbf])
                .unwrap_or(&bytes)
                .trim_ascii_start()
                .starts_with(b"<")
        {
            return plico_renderer::svg::SvgImage::parse_network(&bytes)
                .ok()
                .map(|svg| Picture::Vector(Arc::new(svg)));
        }
        plico_renderer::image::RasterImage::decode_scaled_with_limits(
            &bytes,
            Default::default(),
            max_side,
        )
        .ok()
        .map(|bitmap| Picture::Bitmap(Arc::new(bitmap)))
    });
    cache.insert(
        Arc::from(encoded),
        CachedImage {
            value: image.clone(),
            used: generation,
        },
    );
    image
}
fn cached_svg(
    cache: &mut SvgCache,
    stats: &mut BackendStats,
    generation: u64,
    source: &str,
    style: &plico::Style,
    theme: Theme,
) -> Option<Arc<plico_renderer::svg::SvgImage>> {
    if let Some(variants) = cache.get_mut(source) {
        return variants.get_or_parse(stats, generation, source, style, theme);
    }
    let mut variants = SvgVariants {
        uses_current_color: source.contains("currentColor"),
        entries: HashMap::new(),
    };
    let image = variants.get_or_parse(stats, generation, source, style, theme);
    cache.insert(Arc::from(source), variants);
    image
}

pub struct Adapter {
    pub(super) font_family: Arc<str>,
    pub(super) font_dirty: bool,
    pub(super) selection: selection::TextSelection,
    pub(super) input_pointers: input::InputPointers,
    pub(super) input_menu: Option<(plico::ContextMenuInvocation, input::InputMenuTarget)>,
    pub(super) input_menu_sequence: u64,
    /// Selection endpoints or link focus changed outside a frame.
    pub(super) selection_dirty: bool,
    /// Paragraph eligibility changed independently of layout and text geometry.
    pub(super) selection_paragraphs_dirty: bool,
    pub(super) placed_indices_changed: bool,
    align_indices_dirty: bool,
    pub(super) tree: TaffyTree<Paint>,
    pub(super) nodes: HashMap<Entity, Retained>,
    pub placed: Vec<PlacedNode>,
    pub stats: BackendStats,
    pub(super) hovered: Option<Entity>,
    /// Latest pointer position in window logical pixels; None outside.
    touch_pinch: Option<gestures::Pinch>,
    gesture_pan: Option<gestures::GesturePan>,
    pub(super) pointer_position: Option<(f64, f64)>,
    pub(super) pressed: Option<Entity>,
    keyboard_pressed: Option<Entity>,
    picked_pointer: Option<(plico_renderer::PointerId, Option<PointerButton>)>,
    last_activation_click: Option<event::ActivationClick>,
    view_input: view_input::Routing,
    native_drag: Option<plico::NativeDragOffer>,
    collection_drag: Option<collection_drag::CollectionDrag>,
    collection_drag_preview: Option<collection_drag::CollectionPreview>,
    table_drag: Option<table_drag::TableDrag>,
    table_cell_capture: Option<table_cells::CellCapture>,
    table_cell_click: Option<table_cells::CellClick>,
    table_resize_click: Option<table_drag::ResizeClick>,
    table_fit: Option<(Entity, u64)>,
    pub(super) secondary_pressed: Option<Entity>,
    pub(super) presentation_dirty: bool,
    pub(super) presentation_roots: HashSet<NodeId>,
    pub(super) popup_motion_changed: bool,
    pub(super) shared_matches: crate::shared_match::SharedMatches,
    pub(super) focused: Option<Entity>,
    pub(super) requested_focus: Option<(Entity, bool)>,
    pub(super) requested_autofocus: Option<Entity>,
    pub(super) blurred_focus: Option<Entity>,
    pub(super) requested_scroll: HashMap<Entity, f32>,
    pub(super) requested_inline_scroll: HashMap<Entity, f32>,
    pub(super) modal_stack: Vec<(Entity, Option<Entity>)>,
    pub(super) inactive_overlays: Vec<Entity>,
    pub(super) passive_popups: Vec<Entity>,
    pub(super) passive_popup_restore: HashMap<Entity, Option<Entity>>,
    pub(super) submenu_aim: Option<crate::drawn_menu::SubmenuAim>,
    pub(super) backdrop_pressed: Option<Entity>,
    pub(super) departing_popup: Option<Entity>,
    pub(super) popup_open_last: Option<Entity>,
    pub(super) select_panel: Option<Entity>,
    pub(crate) select_highlight: Option<Entity>,
    pub(super) tips: tooltip::Tooltips,
    pub(super) slider_drag: Option<(Entity, plico_renderer::PointerId)>,
    split_drag: Option<split::SplitDrag>,
    pub(super) slider_pointer_anchor: Option<crate::slider::SliderPointerAnchor>,
    /// Which thumb of a range slider the pointer/keyboard edits (0 low, 1 high).
    pub(super) slider_thumbs: HashMap<Entity, usize>,
    pub(super) focus_visible: bool,
    pub(super) scroll_offsets: layout::ScrollOffsets,
    pub(super) scroll_dirty: bool,
    pub(super) scroll_snap_rest: HashMap<(NodeId, usize), Option<crate::scroll_snap::SnapMarker>>,
    pub(super) scroll_snap_quiet: HashMap<(NodeId, usize), Duration>,
    pub(super) scroll_motions: HashMap<(NodeId, usize), scroll_motion::ScrollMotion>,
    pub(super) tracked_scroll_motions: HashMap<NodeId, plico::TrackedScrollMotion>,
    pub(super) scroll_replay: bool,
    pub(super) scroll_fling: Option<scroll_motion::ScrollFling>,
    pub(super) scroll_elastic: Option<scroll_motion::ScrollElastic>,
    pub(super) refresh_nodes: HashSet<Entity>,
    pub(super) touch_scroll_samples: scroll_motion::TouchSamples,
    touch_scroll: Option<touch_scroll::TouchScroll>,
    axis_touch: Option<touch_scroll::AxisTouch>,
    pub(super) smooth_scroll_enabled: bool,
    pub(super) reveal_focus: bool,
    pub(super) reveal_target: Option<Entity>,
    active_suggestion: Option<Entity>,
    pub(super) scrollbars: scrollbar_visibility::Scrollbars,
    pub(super) scrollbar_drag: Option<(NodeId, plico_renderer::scrollbar::ScrollAxis, f64, f32)>,
    pub(super) input_layouts: HashMap<Entity, input::Geometry>,
    pub(super) active_custom_input: Option<crate::text_input_client::ActiveTextInput>,
    pub(super) input_scroll_dirty: Vec<NodeId>,
    pub(super) input_scroll_motions: HashMap<Entity, plico::TrackedScrollMotion>,
    pub(super) control_metrics: HashMap<NodeId, ControlMetrics>,
    pub(super) selectable_nodes: HashSet<Entity>,
    pub(super) slider_nodes: HashSet<Entity>,
    pub(super) range_slider_nodes: HashSet<Entity>,
    pub(super) shader_nodes: HashSet<Entity>,
    pub(super) tooltip_nodes: HashSet<Entity>,
    toolbar_nodes: HashSet<Entity>,
    pub(crate) toolbar_overflow_changed: bool,
    pub(super) popup_motions: HashMap<Entity, crate::popup_motion::PopupMotion>,
    pub(super) popup_motion_owners: Vec<Entity>,
    pub(super) popup_painted: HashSet<NodeId>,
    pub(super) popup_placements: Vec<crate::popover::PopupPlacement>,
    pub(super) effect_poses: HashMap<Entity, shader::SurfacePose>,
    pub(super) shaders: HashMap<Entity, shader::Surface>,
    pub(super) shader_programs: shader::ProgramCache,
    pub(super) shader_scale: f64,
    pub(super) shader_motion_enabled: bool,
    pub(super) shader_reset_time: bool,
    pub(super) tab_order: Vec<Entity>,
    tab_cursor: Option<usize>,
    pub(super) embedded_tab_stops: std::collections::HashSet<plico::EmbeddedViewKey>,
    hosted_focus_target: Option<Entity>,
    roving_focus: HashMap<NodeId, Entity>,
    pub(super) typeahead: (Option<NodeId>, plico::widgets::PrefixSearch),
    pub(super) motions: style_motion::StyleMotions,
    pub(crate) picture_motions: HashMap<NodeId, picture_motion::Replacement>,
    pub(super) reverse: HashMap<NodeId, Entity>,
    pub(super) placed_indices: HashMap<NodeId, usize>,
    pub(super) scroll_indices: Vec<usize>,
    vertical_sticky_indices: Vec<usize>,
    pub(super) control_align_nodes: HashSet<Entity>,
    pub(super) input_align_nodes: HashSet<Entity>,
    pub(super) collection_editors: HashSet<Entity>,
    pub(super) control_align_indices: Vec<usize>,
    pub(super) input_align_indices: Vec<usize>,
    pub(super) geometry_dirty: bool,
    shifted_vertical_sticky: HashSet<NodeId>,
    pub(super) geometry_roots: HashSet<Entity>,
    pub(super) topology_roots: HashSet<Entity>,
    pub(super) removed_node_ids: Vec<NodeId>,
    pub(crate) scene_dirty_nodes: HashSet<NodeId>,
    pub(crate) scene_full_dirty: bool,
    pub(crate) scene_scroll_roots: Vec<NodeId>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) scene_scroll_ranges: Vec<std::ops::Range<usize>>,
    pub(super) paint_dirty: Vec<NodeId>,
    pub(crate) sampled_drawings: Vec<Entity>,
    pub(super) last_theme: Option<Theme>,
    pub(super) interaction_synced: [Option<Entity>; 4],
    pub(super) viewport: Option<(f32, f32)>,
    pub(super) dirty_scratch: HashSet<Entity>,
    pub(super) synced_scratch: HashSet<Entity>,
    pub(super) layout_cache_scratch: Vec<NodeId>,
    pub(super) svg_cache: SvgCache,
    pub(super) image_cache: ImageCache,
    pub(super) resource_generation: u64,
    pub(super) semantic: RefCell<SemanticCache>,
    pub(super) hit: RefCell<HitCache>,
}
impl Default for Adapter {
    fn default() -> Self {
        Self {
            font_family: Arc::from(plico_renderer::text::DEFAULT_UI_FONT_FAMILY),
            font_dirty: false,
            selection: Default::default(),
            input_pointers: Default::default(),
            input_menu: None,
            input_menu_sequence: 0,
            selection_dirty: false,
            selection_paragraphs_dirty: false,
            placed_indices_changed: false,
            align_indices_dirty: false,
            tree: TaffyTree::new(),
            nodes: HashMap::new(),
            placed: Vec::new(),
            stats: BackendStats::default(),
            hovered: None,
            touch_pinch: None,
            gesture_pan: None,
            pointer_position: None,
            pressed: None,
            keyboard_pressed: None,
            picked_pointer: None,
            last_activation_click: None,
            view_input: Default::default(),
            native_drag: None,
            collection_drag: None,
            collection_drag_preview: None,
            table_drag: None,
            table_cell_capture: None,
            table_cell_click: None,
            table_resize_click: None,
            table_fit: None,
            secondary_pressed: None,
            presentation_dirty: false,
            presentation_roots: HashSet::new(),
            popup_motion_changed: false,
            shared_matches: Default::default(),
            focused: None,
            requested_focus: None,
            requested_autofocus: None,
            blurred_focus: None,
            requested_scroll: HashMap::new(),
            requested_inline_scroll: HashMap::new(),
            modal_stack: Vec::new(),
            inactive_overlays: Vec::new(),
            passive_popups: Vec::new(),
            passive_popup_restore: HashMap::new(),
            submenu_aim: None,
            backdrop_pressed: None,
            departing_popup: None,
            popup_open_last: None,
            select_panel: None,
            select_highlight: None,
            tips: Default::default(),
            slider_drag: None,
            split_drag: None,
            slider_pointer_anchor: None,
            slider_thumbs: HashMap::new(),
            focus_visible: false,
            scroll_offsets: layout::ScrollOffsets::default(),
            scroll_dirty: false,
            scroll_motions: HashMap::new(),
            tracked_scroll_motions: HashMap::new(),
            scroll_replay: false,
            scroll_snap_quiet: HashMap::new(),
            scroll_snap_rest: HashMap::new(),
            scroll_fling: None,
            scroll_elastic: None,
            refresh_nodes: HashSet::new(),
            touch_scroll_samples: scroll_motion::TouchSamples::default(),
            touch_scroll: None,
            axis_touch: None,
            smooth_scroll_enabled: true,
            reveal_focus: false,
            reveal_target: None,
            active_suggestion: None,
            scrollbars: Default::default(),
            scrollbar_drag: None,
            input_layouts: HashMap::new(),
            active_custom_input: None,
            input_scroll_dirty: Vec::new(),
            input_scroll_motions: HashMap::new(),
            control_metrics: HashMap::new(),
            selectable_nodes: HashSet::new(),
            slider_nodes: HashSet::new(),
            range_slider_nodes: HashSet::new(),
            shader_nodes: HashSet::new(),
            tooltip_nodes: HashSet::new(),
            toolbar_nodes: HashSet::new(),
            toolbar_overflow_changed: false,
            popup_motions: HashMap::new(),
            popup_motion_owners: Vec::new(),
            popup_painted: HashSet::new(),
            popup_placements: Vec::new(),
            effect_poses: HashMap::new(),
            shaders: HashMap::new(),
            shader_programs: Default::default(),
            shader_scale: 1.,
            shader_motion_enabled: true,
            shader_reset_time: false,
            tab_order: Vec::new(),
            tab_cursor: None,
            embedded_tab_stops: Default::default(),
            hosted_focus_target: None,
            roving_focus: HashMap::new(),
            typeahead: Default::default(),
            motions: Default::default(),
            picture_motions: Default::default(),
            reverse: HashMap::new(),
            placed_indices: HashMap::new(),
            scroll_indices: Vec::new(),
            vertical_sticky_indices: Vec::new(),
            control_align_nodes: HashSet::new(),
            input_align_nodes: HashSet::new(),
            collection_editors: HashSet::new(),
            control_align_indices: Vec::new(),
            input_align_indices: Vec::new(),
            geometry_dirty: false,
            shifted_vertical_sticky: HashSet::new(),
            geometry_roots: HashSet::new(),
            topology_roots: HashSet::new(),
            removed_node_ids: Vec::new(),
            scene_dirty_nodes: HashSet::new(),
            scene_full_dirty: false,
            scene_scroll_roots: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            scene_scroll_ranges: Vec::new(),
            paint_dirty: Vec::new(),
            sampled_drawings: Vec::new(),
            last_theme: None,
            interaction_synced: [None; 4],
            dirty_scratch: HashSet::new(),
            synced_scratch: HashSet::new(),
            layout_cache_scratch: Vec::new(),
            svg_cache: HashMap::new(),
            image_cache: HashMap::new(),
            resource_generation: 0,
            semantic: Default::default(),
            hit: Default::default(),
            viewport: None,
        }
    }
}
impl Adapter {
    pub(super) fn compute_engine_layout(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        viewport: [f32; 2],
    ) {
        let root = self.nodes[&engine.root()].id;
        self.compute_engine_layout_at(engine, tcx, root, viewport);
    }

    pub(super) fn compute_engine_layout_at(
        &mut self,
        engine: &Engine,
        tcx: &mut TextContext,
        root: NodeId,
        viewport: [f32; 2],
    ) {
        let reverse = &self.reverse;
        let family = &self.font_family;
        let has_editors = !self.input_align_nodes.is_empty();
        compute_layout_with_widgets(&mut self.tree, root, viewport, tcx, 1., |id, context| {
            if has_editors {
                crate::input::measure_editor(engine, *reverse.get(&id)?, family, context)
            } else {
                None
            }
        });
    }

    fn prune_asset_caches(&mut self) {
        const GRACE_GENERATIONS: u64 = 30;

        let generation = self.resource_generation;
        for retained in self.nodes.values() {
            match retained.paint_key.kind {
                Kind::Image => {
                    if let Some(entry) = self
                        .image_cache
                        .get_mut(&retained.paint_key.style.image_placement.max_side)
                        .and_then(|images| images.get_mut(retained.text.as_ref()))
                    {
                        entry.used = generation;
                    }
                }
                Kind::Svg => {
                    if let Some(entry) =
                        self.svg_cache
                            .get_mut(retained.text.as_ref())
                            .and_then(|variants| {
                                let color = variants
                                    .color(&retained.paint_key.style, retained.paint_key.theme);
                                variants.entries.get_mut(&color)
                            })
                    {
                        entry.used = generation;
                    }
                }
                _ => {}
            }
        }

        let before = self.image_cache.values().map(HashMap::len).sum::<usize>()
            + self
                .svg_cache
                .values()
                .map(|svg| svg.entries.len())
                .sum::<usize>();
        self.image_cache.retain(|_, images| {
            images.retain(|_, entry| generation.wrapping_sub(entry.used) <= GRACE_GENERATIONS);
            !images.is_empty()
        });
        self.svg_cache.retain(|_, variants| {
            variants
                .entries
                .retain(|_, entry| generation.wrapping_sub(entry.used) <= GRACE_GENERATIONS);
            !variants.entries.is_empty()
        });
        let after = self.image_cache.values().map(HashMap::len).sum::<usize>()
            + self
                .svg_cache
                .values()
                .map(|svg| svg.entries.len())
                .sum::<usize>();
        self.stats.resource_prune_visits += self.nodes.len();
        self.stats.resource_evictions += before - after;
    }

    pub fn focused(&self) -> Option<Entity> {
        self.focused
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn set_hosted_focus_target(&mut self, engine: &mut Engine, target: Option<Entity>) {
        if self.hosted_focus_target != target {
            if self.focused.is_some() && self.focused == self.hosted_focus_target {
                self.focus_hosted_target(engine, false);
            }
            self.hosted_focus_target = target;
            self.tab_order = self.roving_tab_order(engine, self.logical_tab_candidates(engine));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn focus_hosted_target(&mut self, engine: &mut Engine, focused: bool) {
        let Some(target) = self.hosted_focus_target else {
            return;
        };
        if !focused && self.focused != Some(target) {
            return;
        }
        if focused && self.focused == Some(target) && !self.focus_visible {
            return;
        }
        if focused
            && let Some((buffer, _)) = self.focused.and_then(|entity| engine.input(entity))
            && buffer.is_composing()
        {
            buffer.edit(plico::InputEdit::ClearPreedit);
        }
        self.focused = focused.then_some(target);
        self.focus_visible = false;
        engine.set_focus_state(self.focused, false);
        self.invalidate_semantics();
    }
    pub fn backend_id(&self, e: Entity) -> Option<NodeId> {
        self.nodes.get(&e).map(|n| n.id)
    }
    pub(crate) fn update_retained(
        &mut self,
        engine: &mut Engine,
        tcx: &mut TextContext,
        width: f32,
        height: f32,
        declared: &[Entity],
        changes: plico::Changes,
    ) {
        self.stats = BackendStats::default();
        self.placed_indices_changed = false;
        self.semantic.get_mut().epoch = self.semantic.get_mut().epoch.wrapping_add(1);
        self.popup_motion_changed = false;
        self.geometry_dirty = std::mem::take(&mut self.font_dirty);
        if self.geometry_dirty {
            // Font/provider/DPI changes can alter advances without changing
            // Paint. Invalidate Taffy's leaf measurement cache explicitly;
            // merely running layout again can reuse stale min/max-content sizes.
            for node in self.nodes.values() {
                if self
                    .tree
                    .get_node_context(node.id)
                    .is_some_and(|paint| paint.text.is_some())
                {
                    self.tree.mark_dirty(node.id).unwrap();
                    self.stats.text_measure_invalidations += 1;
                }
            }
        }
        self.paint_dirty.clear();
        self.geometry_roots.clear();
        self.topology_roots.clear();
        self.removed_node_ids.clear();
        self.scene_dirty_nodes.clear();
        self.scene_full_dirty = false;
        self.scene_scroll_roots.clear();
        let start = Instant::now();
        let full = self.nodes.is_empty()
            || (changes.contains(plico::Changes::STRUCTURE) && declared.is_empty());
        let structural = full || changes.contains(plico::Changes::STRUCTURE);
        let mut dirty = std::mem::take(&mut self.dirty_scratch);
        dirty.clear();
        if self.geometry_dirty {
            dirty.extend(self.nodes.keys().copied());
        }
        if changes.intersects(
            plico::Changes::STRUCTURE
                | plico::Changes::LAYOUT
                | plico::Changes::PAINT
                | plico::Changes::SEMANTICS
                | plico::Changes::HIT_TEST
                | plico::Changes::TRANSFORM,
        ) {
            dirty.extend(declared.iter().copied());
        }
        let previous_focus = self.focused;
        for state in [&mut self.hovered, &mut self.pressed] {
            if state.is_some_and(|e| {
                engine.node(e).is_none_or(|n| {
                    n.style.disabled
                        || n.style.checkbox_read_only
                        || (!n.interactive()
                            && n.style.gesture_input.is_none()
                            && !n.style.tracks_pointer_drag
                            && !n.style.input_field_focus
                            && engine.text_input_client(e).is_none()
                            && n.label_target.is_none())
                })
            }) {
                *state = None;
            }
        }
        if let Some(focused) = self.focused
            && engine.node(focused).is_none()
            && let Some(branch) = self.tree_focus_after_removal(engine, focused)
        {
            self.focused = Some(branch);
            self.reveal_focus = true;
        }
        if self.focused.is_some_and(|e| {
            engine.node(e).is_none_or(|n| {
                (!n.capabilities().contains(Capabilities::FOCUS)
                    && self.hosted_focus_target != Some(e)
                    && !n.style.layout.focus_target
                    && !engine.has_activatable_inline_links(e))
                    || (n.style.disabled
                        && !(crate::drawn_menu::REACH_UNAVAILABLE
                            && self.unavailable_menu_row(engine, e) == Some(e)))
                    || n.style.checkbox_read_only
            })
        }) {
            self.focused = None;
        }
        self.sync_modal_focus(engine, previous_focus);
        let autofocus = self.requested_autofocus.take().filter(|_| {
            // Mounting content must not interrupt navigation from a retained
            // sidebar. Modal focus changes were resolved just above.
            !self.focused.is_some_and(|owner| {
                engine
                    .node(owner)
                    .is_some_and(|node| node.style.sidebar_owner)
            })
        });
        if let Some((entity, from_pointer)) = self
            .requested_focus
            .take()
            .or(autofocus.map(|entity| (entity, false)))
            && engine.node(entity).is_some_and(|n| {
                (n.capabilities().contains(Capabilities::FOCUS) || n.style.layout.focus_target)
                    && !n.style.disabled
                    && !n.style.checkbox_read_only
            })
            && self.modal_allows(engine, entity)
        {
            if self.is_select_option(engine, entity) {
                self.highlight_select(Some(entity));
            } else {
                self.focused = Some(Self::sidebar_owner(engine, entity).unwrap_or(entity));
                self.focus_visible = !from_pointer && engine.input(entity).is_none();
                self.reveal_focus = true;
            }
        }
        if self
            .slider_drag
            .is_some_and(|(entity, _)| !self.slider_is_live(engine, entity))
        {
            self.slider_drag = None;
            self.slider_pointer_anchor = None;
            self.pressed = None;
        }
        if previous_focus != self.focused
            && let Some((buffer, _)) = previous_focus.and_then(|e| engine.input(e))
            && buffer.is_composing()
        {
            buffer.edit(plico::InputEdit::ClearPreedit);
        }
        if self.keyboard_pressed != self.focused {
            self.keyboard_pressed = None;
        }
        let interaction = [
            self.hovered,
            self.pressed.or(self.keyboard_pressed),
            self.focused.filter(|_| self.focus_visible),
            self.focused,
        ];
        for (old, new) in self.interaction_synced.into_iter().zip(interaction) {
            if old != new {
                dirty.extend(old);
                dirty.extend(new);
            }
        }
        let resized = self.viewport != Some((width, height));
        if resized {
            // Snapping in whole DIPs can erase the last device pixel of a fractional viewport.
            if width.fract() != 0. || height.fract() != 0. {
                self.tree.disable_rounding();
            } else {
                self.tree.enable_rounding();
            }
        }
        if resized {
            dirty.insert(engine.root());
            self.geometry_dirty = true;
        }
        let theme_changed = self.last_theme != Some(engine.theme());
        if theme_changed {
            self.motions.snap_theme();
            dirty.extend(self.nodes.keys().copied());
        }
        let retained_presentation =
            changes.is_empty() && !full && !self.geometry_dirty && !theme_changed;
        if retained_presentation {
            while let Some(entity) = self.motions.pop_dirty() {
                if !dirty.contains(&entity) && !self.sync_style_presentation(entity) {
                    dirty.insert(entity);
                }
            }
        } else {
            dirty.extend(self.motions.drain_dirty());
        }
        {
            let semantic = self.semantic.get_mut();
            if full {
                semantic.nodes.clear();
            } else {
                for entity in &dirty {
                    semantic.nodes.remove(entity);
                }
            }
        }
        let mut tab_dirty = structural;
        let mut synced = std::mem::take(&mut self.synced_scratch);
        synced.clear();
        if full {
            self.tab_order.clear();
            self.sync(
                engine,
                engine.root(),
                &mut synced,
                width,
                height,
                SyncMode::Full,
            );
        } else {
            for &e in &dirty {
                if let Some(node) = engine.node(e) {
                    if let Some(previous) = self.nodes.get(&e) {
                        tab_dirty |= previous.paint_key.style.disabled != node.style.disabled
                            || previous.paint_key.style.tab_stop != node.style.tab_stop
                            || previous.paint_key.style.selected != node.style.selected
                            || previous.paint_key.style.role != node.style.role
                            || previous.paint_key.style.focus_axis != node.style.focus_axis
                            || previous.paint_key.kind != node.kind;
                    }
                    self.sync(
                        engine,
                        e,
                        &mut synced,
                        width,
                        height,
                        if structural {
                            SyncMode::Structure
                        } else {
                            SyncMode::Node
                        },
                    );
                }
            }
        }
        self.synced_scratch = synced;
        if structural {
            // The engine already knows exactly which entities were removed,
            // accumulated across declaration passes; no full-arena rescan.
            let stale: Vec<_> = if full {
                // A compatibility sync may follow simulated frames or another adapter.
                self.nodes
                    .keys()
                    .copied()
                    .filter(|e| engine.node(*e).is_none())
                    .collect()
            } else {
                Vec::new()
            };
            for e in engine.drain_removed().chain(stale) {
                let Some(n) = self.nodes.remove(&e) else {
                    // Created and removed between syncs; never retained here.
                    continue;
                };
                self.motions.remove(e);
                self.picture_motions.remove(&n.id);
                self.input_layouts.remove(&e);
                self.input_scroll_motions.remove(&e);
                self.control_metrics.remove(&n.id);
                self.control_align_nodes.remove(&e);
                self.input_align_nodes.remove(&e);
                self.collection_editors.remove(&e);
                self.selection_paragraphs_dirty |= self.selectable_nodes.remove(&e);
                self.slider_nodes.remove(&e);
                self.range_slider_nodes.remove(&e);
                self.slider_thumbs.remove(&e);
                self.shader_nodes.remove(&e);
                self.tooltip_nodes.remove(&e);
                self.toolbar_nodes.remove(&e);
                self.reverse.remove(&n.id);
                self.semantic.get_mut().nodes.remove(&e);
                self.semantic.get_mut().input_text.remove(&e);
                self.removed_node_ids.push(n.id);
                self.scroll_offsets.remove(&n.id);
                self.scroll_snap_rest.remove(&(n.id, 0));
                self.scroll_snap_rest.remove(&(n.id, 1));
                self.scroll_snap_quiet.remove(&(n.id, 0));
                self.scroll_snap_quiet.remove(&(n.id, 1));
                self.scroll_motions.remove(&(n.id, 0));
                self.scroll_motions.remove(&(n.id, 1));
                self.tracked_scroll_motions.remove(&n.id);
                self.scrollbars.remove(n.id);
                self.refresh_nodes.remove(&e);
                if self.scrollbar_drag.is_some_and(|(id, ..)| id == n.id) {
                    self.scrollbar_drag = None;
                }
                self.tree.remove(n.id).unwrap();
                self.stats.removed += 1;
                self.geometry_dirty = true;
            }
        }
        if structural || theme_changed || self.stats.svg_parses > 0 {
            #[cfg(feature = "profiling")]
            let _span = tracing::trace_span!(target: "plico::layout", "backend.assets").entered();
            self.resource_generation = self.resource_generation.wrapping_add(1);
            self.prune_asset_caches();
        }
        self.dirty_scratch = dirty;
        self.sync_sampled_drawings(engine);
        self.last_theme = Some(engine.theme());
        if self.viewport != Some((width, height)) {
            self.reveal_focus = true;
        }
        self.viewport = Some((width, height));
        self.interaction_synced = interaction;
        self.stats.sync_micros = start.elapsed().as_micros();
        self.scroll_motions.retain(|(id, axis), _| {
            self.reverse
                .get(id)
                .and_then(|e| engine.node(*e))
                .is_some_and(|n| [n.style.scroll_x, n.style.scroll_y][*axis])
        });
        if self
            .scroll_elastic
            .as_ref()
            .is_some_and(|elastic| !self.elastic_allowed(engine, elastic.port))
        {
            self.clear_scroll_elastic();
        }
        for (axis, requests) in [
            std::mem::take(&mut self.requested_inline_scroll),
            std::mem::take(&mut self.requested_scroll),
        ]
        .into_iter()
        .enumerate()
        {
            for (entity, offset) in requests {
                if engine
                    .node(entity)
                    .is_some_and(|n| [n.style.scroll_x, n.style.scroll_y][axis])
                    && let Some(node) = self.nodes.get(&entity)
                {
                    if axis == 1
                        && engine.take_virtual_snap_rebase(entity)
                        && self
                            .scroll_snap_rest
                            .get(&(node.id, axis))
                            .is_some_and(Option::is_some)
                    {
                        let current = self.scroll_offsets.get(&node.id).map_or(0., |p| p[axis]);
                        if let Some(motion) = self.scroll_motions.get_mut(&(node.id, axis)) {
                            motion.rebase_snap(offset - current);
                        }
                        self.scroll_dirty |= current != offset;
                        self.scroll_offsets.set_axis(node.id, axis, offset);
                        continue;
                    }
                    // Immediate reveal must mount and display the same virtual rows.
                    if engine.node(entity).unwrap().style.layout.scroll_snap != plico::Snap::None {
                        self.scroll_snap_rest.insert((node.id, axis), None);
                    }
                    self.scroll_to(node.id, axis, offset, false, engine.time().now);
                }
            }
        }
        let snap_targets_changed = engine.take_virtual_snap_targets_changed();
        self.scroll_dirty |= snap_targets_changed;
        let start = Instant::now();
        let mut presentation_composed = false;
        let mut scroll_patches = Vec::new();
        let mut stable_selection_slots = !self.geometry_dirty && !self.scroll_dirty;
        if self.geometry_dirty {
            let root = self.nodes[&engine.root()].id;
            let probes = self.prepare_toolbar_probes(engine);
            self.compute_engine_layout(engine, tcx, [width, height]);
            self.stats.layout_runs = 1;
            let (relayout, overflow_changed) = self.finish_toolbar_probes(engine, probes);
            self.toolbar_overflow_changed |= overflow_changed;
            tab_dirty |= overflow_changed;
            if relayout {
                self.compute_engine_layout(engine, tcx, [width, height]);
                self.stats.layout_runs += 1;
            }
            self.rebase_rtl_scroll();
            let wide_structure = self.placed.len() >= 32
                && (self.stats.created + self.stats.removed) * 4 >= self.placed.len();
            let attempt_patch = !full
                && !overflow_changed
                && !resized
                && !theme_changed
                // Layout candidates only describe Taffy box changes. A
                // simultaneous scroll can move an unrelated subtree whose
                // boxes did not change; patching candidates alone leaves its
                // placed offset stale and writes it back below, freezing scroll.
                && !self.scroll_dirty
                && self.scroll_elastic.is_none()
                && !wide_structure
                && !self.geometry_roots.is_empty();
            let patch = attempt_patch
                .then(|| self.patch_dirty_geometry(engine))
                .flatten();
            stable_selection_slots = patch == Some(layout::GeometryPatch::StableSlots);
            let incremental =
                stable_selection_slots || patch == Some(layout::GeometryPatch::Subtrees);
            if !incremental {
                self.scene_full_dirty = full || patch.is_none();
                presentation_composed = self.rebuild_placed(root);
                self.cache_all_layouts();
            } else {
                if !stable_selection_slots && self.stats.flatten_patches > 0 {
                    self.reindex_placed();
                }
                // A fixed-size measurement change can leave every Taffy box
                // unchanged. Its resolved Paint still needs to reach `placed`.
                self.patch_placed_paint();
            }
            // geometry_dirty deliberately stays set: tall centered controls
            // realign their text every frame through the geometry branch
            // (alignment.rs); treating the flag as a consumed latch breaks
            // those frames once nothing new sets it. Observers must not read
            // it as "this frame did layout work" - check stats instead.
        } else if self.scroll_dirty {
            scroll_patches = self.project_changed_scrollports();
            if !scroll_patches.is_empty() {
                self.patch_placed_paint();
            }
            presentation_composed =
                !scroll_patches.is_empty() || self.rebuild_placed(self.nodes[&engine.root()].id);
        } else {
            self.patch_placed_paint();
        }
        if self.align_indices_dirty {
            self.reindex_placed();
        }
        let stable_projection_visits = stable_selection_slots.then_some(self.stats.flatten_visits);
        if self.apply_tracked_scroll_requests(engine) {
            scroll_patches.clear();
            presentation_composed = self.rebuild_placed(self.nodes[&engine.root()].id);
            self.scroll_dirty = true;
        }
        if resized || theme_changed || self.scroll_dirty && scroll_patches.is_empty() {
            self.scene_full_dirty = true;
        }
        let mut input_aligned_outside_scroll = false;
        if self.geometry_dirty || self.scroll_dirty {
            #[cfg(feature = "profiling")]
            let _span =
                tracing::trace_span!(target: "plico::layout", "backend.geometry_post").entered();
            self.position_popovers(engine, tcx, width, height);
            let local_offsets = self.popup_placements.is_empty() && !snap_targets_changed;
            let mut clamped =
                self.reconcile_scroll_offsets(if local_offsets { &scroll_patches } else { &[] });
            if self.geometry_dirty || snap_targets_changed {
                clamped |= self.sync_scroll_snap_layout(engine);
            }
            if clamped {
                scroll_patches.clear();
                self.scene_full_dirty = true;
                presentation_composed = self.rebuild_placed(self.nodes[&engine.root()].id);
            }
            self.scroll_offsets.clear_changes();
            self.scroll_dirty = false;
            self.scene_scroll_roots.extend(
                scroll_patches
                    .iter()
                    .map(|range| self.placed[range.start].node_id),
            );
            {
                #[cfg(feature = "profiling")]
                let _span =
                    tracing::trace_span!(target: "plico::layout", "backend.align").entered();
                let all = 0..self.placed.len();
                let projected = (!self.geometry_dirty
                    && self.popup_placements.is_empty()
                    && (!scroll_patches.is_empty()
                        || self.stats.sync_visits == 0
                            && self.paint_dirty.is_empty()
                            && self.shifted_vertical_sticky.is_empty()))
                .then_some(if scroll_patches.is_empty() {
                    std::slice::from_ref(&all)
                } else {
                    &scroll_patches
                });
                input_aligned_outside_scroll = self.align_controls(tcx, engine, projected);
            }
        } else {
            #[cfg(feature = "profiling")]
            let _span = tracing::trace_span!(target: "plico::layout", "backend.align").entered();
            for dirty in 0..self.paint_dirty.len() {
                if let Some(&index) = self.placed_indices.get(&self.paint_dirty[dirty]) {
                    self.align_control_text(index, tcx);
                    self.align_input(index, tcx, engine);
                }
            }
        }
        self.apply_input_scroll_requests(engine);
        while let Some(id) = self.input_scroll_dirty.pop() {
            if let Some(&index) = self.placed_indices.get(&id) {
                input_aligned_outside_scroll |= !scroll_patches.is_empty()
                    && !scroll_patches.iter().any(|range| range.contains(&index));
                self.align_input(index, tcx, engine);
                self.scene_dirty_nodes.insert(id);
                self.stats.paint_writes += 1;
            }
        }
        if tab_dirty {
            if let Some(proxy) = self.focused.and_then(|e| engine.toolbar_overflow_proxy(e)) {
                self.focused = Some(proxy);
            }
            self.roving_focus.retain(|group, entity| {
                self.reverse.contains_key(group) && self.nodes.contains_key(entity)
            });
            let candidates = self.logical_tab_candidates(engine);
            self.tab_order = self.roving_tab_order(engine, candidates);
        }
        self.remember_roving_focus(engine);
        if self.focused.is_some_and(|e| {
            !self.tab_order.contains(&e)
                && engine.node(e).is_none_or(|n| {
                    n.kind != Kind::Dialog
                        && !((n.style.layout.focus_target
                            || (n.style.tab_stop
                                && n.capabilities().contains(Capabilities::TAB_STOP)
                                && self.roving_container_of(engine, e).is_some()))
                            && self
                                .backend_id(e)
                                .is_some_and(|id| self.placed_indices.contains_key(&id)))
                })
        }) {
            self.focused = None;
        }
        let active_suggestion = self.active_suggestion(engine);
        if self.active_suggestion != active_suggestion {
            self.active_suggestion = active_suggestion;
            if self.reveal_target.is_none() {
                self.reveal_target = active_suggestion;
            }
        }
        let focus = std::mem::take(&mut self.reveal_focus)
            .then_some(self.focused)
            .flatten()
            .map(|owner| {
                self.select_owner(engine)
                    .filter(|&trigger| trigger == owner)
                    .and(self.select_highlight)
                    .or_else(|| self.sidebar_selection(engine, owner))
                    .unwrap_or(owner)
            });
        let fallback = self.reveal_target.take().or(focus);
        let reveal_scroll = self.reveal_scroll_targets(engine, fallback);
        if let Some(composed) = reveal_scroll {
            presentation_composed = composed;
            self.scene_full_dirty = true;
            self.position_popovers(engine, tcx, width, height);
            #[cfg(feature = "profiling")]
            let _span = tracing::trace_span!(target: "plico::layout", "backend.align").entered();
            self.align_controls(tcx, engine, None);
        }
        let presentation_changed = self.presentation_dirty;
        if self.presentation_dirty {
            // Transform/opacity motion changes Scene output without necessarily
            // rewriting Paint. Invalidate the containing cached Region while
            // keeping unrelated retained subtrees reusable.
            self.scene_dirty_nodes
                .extend(self.presentation_roots.iter().copied());
        }
        let stable_projection = stable_projection_visits == Some(self.stats.flatten_visits);
        // A stable patch registered its changed roots. Include any authored
        // transform updates and recompose from the outermost affected roots.
        if self.geometry_dirty
            && !self.placed_indices_changed
            && stable_projection
            && !presentation_composed
        {
            self.update_presentation_roots();
        } else if self.geometry_dirty || self.stats.flatten_visits > 0 || self.presentation_dirty {
            self.update_presentation(presentation_composed, !scroll_patches.is_empty());
        }
        self.scene_dirty_nodes
            .extend(self.paint_dirty.iter().copied());
        if !self.geometry_dirty
            && (self.popup_motion_changed || presentation_changed && self.popup_anchor_moved())
        {
            self.reposition_moving_popovers(engine, tcx, width, height);
        }
        // A local scroll can move its descendants under a stationary pointer.
        // Editors, popups and authored transforms can also change bars outside it.
        let scrollbar_global_geometry = !changes.is_empty()
            || self.geometry_dirty
            || self.placed_indices_changed
            || presentation_changed
            || input_aligned_outside_scroll
            || self.popup_motion_changed
            || !self.shared_matches.flights.is_empty()
            || reveal_scroll.is_some();
        let scrollbar_patches = if !scrollbar_global_geometry && self.popup_placements.is_empty() {
            scroll_patches.as_slice()
        } else {
            &[]
        };
        let scrollbar_geometry_changed = scrollbar_global_geometry
            || self.stats.flatten_visits != 0
            || self.stats.presentation_visits != 0
            || self.stats.input_align_checks != 0;
        self.update_scrollbar_frame(engine, scrollbar_geometry_changed, scrollbar_patches);
        self.sync_custom_input_focus(engine);
        self.sync_scroll_refresh(engine);
        // Paragraph selection uses layout-local coordinates. A pure scroll
        // with the same placed slots moves origins and clips only.
        let projected_with_changes = self.stats.flatten_visits > 0
            && (self.placed_indices_changed
                || self.stats.sync_visits != 0
                || !self.paint_dirty.is_empty());
        let selection_geometry_changed = projected_with_changes
            || self.stats.layout_runs > 0
            || self.stats.created > 0
            || self.stats.removed > 0
            || self.stats.text_measure_invalidations > 0;
        self.reconcile_inline_focus(engine);
        let refresh_paragraphs =
            self.selection_paragraphs_need_refresh(engine, selection_geometry_changed);
        if refresh_paragraphs
            && !(stable_projection && self.patch_selection_paragraphs(engine, tcx))
        {
            self.refresh_selection_paragraphs(engine, tcx);
        }
        if self.stats.flatten_visits > 0 {
            self.retarget_text_selection_drag(engine);
        }
        if refresh_paragraphs || self.selection_dirty {
            self.refresh_selection_rects(engine);
            self.selection_dirty = false;
        }
        self.selection_paragraphs_dirty = false;
        self.align_sliders(engine);
        self.present_popovers(engine);
        self.present_shared_matches(engine);
        self.present_picture_replacements(engine);
        self.update_shaders(engine, tcx);
        self.stats.changes |= changes
            & (plico::Changes::SEMANTICS
                | plico::Changes::MEASURE
                | plico::Changes::TRANSFORM
                | plico::Changes::HIT_TEST);
        if structural {
            self.stats.changes.insert(plico::Changes::STRUCTURE);
        }
        if self.geometry_dirty {
            self.stats.changes |= plico::Changes::LAYOUT | plico::Changes::PAINT;
        }
        if self.stats.paint_writes > 0 || self.stats.flatten_visits > 0 {
            self.stats.changes.insert(plico::Changes::PAINT);
        }
        self.update_tooltip(engine, tcx, width, height);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.scene_scroll_ranges = scroll_patches;
        }
        self.stats.layout_micros = start.elapsed().as_micros();
        #[cfg(feature = "profiling")]
        tracing::trace!(target: "plico::perf", placed = self.placed.len(),
            created = self.stats.created, removed = self.stats.removed, sync_visits = self.stats.sync_visits,
            style_writes = self.stats.style_writes, paint_writes = self.stats.paint_writes,
            child_writes = self.stats.child_writes, layout_runs = self.stats.layout_runs,
            flatten_visits = self.stats.flatten_visits, paint_patches = self.stats.paint_patches,
            presentation_visits = self.stats.presentation_visits,
            selection_visits = self.stats.selection_visits, selection_rect_builds = self.stats.selection_rect_builds, slider_visits = self.stats.slider_visits,
            shader_visits = self.stats.shader_visits, tooltip_visits = self.stats.tooltip_visits, input_rebuilds = self.stats.input_rebuilds,
            input_reuses = self.stats.input_reuses, input_scroll_reuses = self.stats.input_scroll_reuses, scroll_visits = self.stats.scroll_visits,
            control_align_checks = self.stats.control_align_checks, input_align_checks = self.stats.input_align_checks,
            control_metric_builds = self.stats.control_metric_builds, control_metric_reuses = self.stats.control_metric_reuses,
            text_measure_invalidations = self.stats.text_measure_invalidations,
            sync_us = self.stats.sync_micros as u64, backend_update_us = self.stats.layout_micros as u64,
            changes = self.stats.changes.bits(), "backend.work");
    }
}

/// Full layout and paint-only refreshes must agree on which controls own a themed face.
fn aligns_control_text(kind: Kind, style: &plico::Style) -> bool {
    kind == Kind::Button || (style.control_chrome && matches!(kind, Kind::Switch | Kind::Checkbox))
}
