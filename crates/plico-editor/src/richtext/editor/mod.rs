//! Rich text editor for an explicitly sized hosted widget.
mod accessibility;
mod attachment_windows;
mod clipboard;
mod ime;
mod input;
mod layout;
#[cfg(test)]
mod measured_tests;
mod measurements;
mod menu;
mod paint;
mod selection_paint;
#[cfg(test)]
mod test_fixture;
mod text_positions;

use super::{Document, Text, sequence::Tree};
use clipboard::Clipboard;
use layout::{Shaped, padding, shape};
use parley::{Affinity, Cursor};
use plico::{FrameTime, Theme};
use plico_renderer::platform::EffectQueue;
use plico_renderer::{
    MultiClickSettings, PaintContext, Point, SemanticRole, TextContext, UiEvent, Widget,
    WidgetAccessibility, WidgetChanges, WidgetEventResult, WidgetGeometry, WidgetImeState,
    WidgetRasterImage,
};
use plico_text_core::ParagraphHeights;
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet, HashMap},
    ops::Range,
    time::Duration,
};

struct Measured {
    leaf: Tree,
    height: f32,
    shaped: Option<Shaped>,
}

#[derive(Default)]
struct Composition {
    anchor: usize,
    text: String,
    cursor: usize,
    decorations: Vec<(Range<usize>, plico_renderer::preedit::PreeditStyle)>,
}

struct View {
    composition_base: Option<(Text, [usize; 2])>,
    text: Text,
    selection: [usize; 2],
    caret: usize,
    marked: Option<Range<usize>>,
}

type LinkHandler = Box<dyn FnMut(&str)>;

/// Native attributed text editor. The document owns text, selection and
/// history; this surface owns its viewport, composition and shaped paragraphs.
pub struct RichTextEditor {
    document: Document,
    accessibility_text: RefCell<Option<accessibility::CachedText>>,
    clipboard: Clipboard,
    effects: EffectQueue,
    menu: menu::EditMenu,
    markdown_shortcuts: bool,
    read_only: bool,
    read_only_changed: bool,
    theme: Theme,
    size: [f32; 2],
    layout_width: f32,
    heights: ParagraphHeights,
    measured: BTreeMap<usize, Measured>,
    shaped_indices: BTreeSet<usize>,
    shown: Option<Text>,
    shown_epoch: u64,
    prepared_composition: Option<(Text, [usize; 2], String)>,
    font_generation: Option<usize>,
    visible: Range<usize>,
    visible_tops: Vec<f64>,
    scroll: f64,
    reveal: bool,
    focused: bool,
    pointer_selection: input::PointerSelection,
    affinity: Affinity,
    preferred_x: Option<f32>,
    caret: Option<[f32; 4]>,
    last_selection: Option<[usize; 2]>,
    composition: Composition,
    link_handler: Option<LinkHandler>,
    link_command: Option<Box<dyn FnMut()>>,
    pressed_link: Option<String>,
    now: Duration,
    images: HashMap<String, WidgetRasterImage>,
}

impl RichTextEditor {
    pub fn new(document: Document) -> Self {
        Self {
            document,
            accessibility_text: RefCell::new(None),
            clipboard: Clipboard::default(),
            effects: EffectQueue::default(),
            menu: menu::EditMenu::default(),
            markdown_shortcuts: true,
            read_only: false,
            read_only_changed: false,
            theme: Theme::default(),
            size: [0.; 2],
            layout_width: 0.,
            heights: ParagraphHeights::default(),
            measured: BTreeMap::new(),
            shaped_indices: BTreeSet::new(),
            shown: None,
            shown_epoch: 0,
            prepared_composition: None,
            font_generation: None,
            visible: 0..0,
            visible_tops: Vec::new(),
            scroll: 0.,
            reveal: true,
            focused: false,
            pointer_selection: input::PointerSelection::default(),
            affinity: Affinity::Downstream,
            preferred_x: None,
            caret: None,
            last_selection: None,
            composition: Composition::default(),
            link_handler: None,
            link_command: None,
            pressed_link: None,
            now: Duration::ZERO,
            images: HashMap::new(),
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Enable the Markdown shortcuts applied while typing. Paste remains an
    /// independent operation. Enabled by default.
    pub fn set_markdown_shortcuts(&mut self, enabled: bool) {
        self.markdown_shortcuts = enabled;
    }

    /// Keep the view selectable and links active while preventing user edits.
    /// The application can still update the shared document.
    pub fn set_read_only(&mut self, read_only: bool) {
        if self.read_only == read_only {
            return;
        }
        self.read_only = read_only;
        self.read_only_changed = true;
        if read_only {
            self.composition = Composition::default();
            self.clipboard.cancel_paste();
            self.caret = None;
        }
    }

    /// Paint with the same semantic colors and type scale as the hosting view.
    pub fn set_theme(&mut self, theme: Theme) {
        if self.theme != theme {
            self.theme = theme;
            self.shown = None;
        }
    }

    /// Register an already decoded local attachment. URLs are attachment
    /// identifiers here; the editor never fetches them.
    pub fn set_attachment_image(&mut self, url: impl Into<String>, image: WidgetRasterImage) {
        self.images.insert(url.into(), image);
    }

    /// Override the default host handling of a click on a linked run.
    pub fn on_link(&mut self, handler: impl FnMut(&str) + 'static) {
        self.link_handler = Some(Box::new(handler));
    }

    /// Handle Cmd+K (Ctrl+K on other platforms), for example by opening a URL
    /// popover. The selection remains available through the document.
    /// By default the shortcut links a selected URL to itself.
    pub fn on_link_command(&mut self, handler: impl FnMut() + 'static) {
        self.link_command = Some(Box::new(handler));
    }

    /// The paragraph indices currently intersecting the viewport.
    pub fn visible_paragraphs(&self) -> Range<usize> {
        self.visible.clone()
    }

    fn view(&self) -> View {
        if self.composition.text.is_empty() || !self.focused {
            let (text, selection) = self.document.view_snapshot();
            return View {
                composition_base: None,
                text,
                selection,
                caret: selection[1],
                marked: None,
            };
        }
        let (text, selection, attributes) = self.document.composition_snapshot();
        let range = ordered(selection);
        let marked = range.start..range.start + self.composition.text.chars().count();
        let caret = marked.start + self.composition.cursor;
        let base = text.clone();
        let text = text.replace_string(range, self.composition.text.as_str(), attributes);
        View {
            composition_base: Some((base, selection)),
            text,
            selection: [caret; 2],
            caret,
            marked: Some(marked),
        }
    }

    fn prepare(&mut self, tcx: &mut TextContext, view: &View) {
        let text = &view.text;
        self.prepared_composition = view
            .composition_base
            .as_ref()
            .map(|(base, selection)| (base.clone(), *selection, self.composition.text.clone()));
        if self.font_generation != Some(tcx.cache_generation()) {
            self.font_generation = Some(tcx.cache_generation());
            self.shown = None;
        }
        let width = self.size[0];
        let resized = self.layout_width != width;
        self.layout_width = width;
        let text_changed = self.shown.as_ref().is_none_or(|shown| !shown.same(text));
        if text_changed {
            self.shown_epoch = self.shown_epoch.wrapping_add(1);
        }
        if resized || text_changed {
            let anchor = self.scroll_anchor();
            let shown = self.shown.take();
            let (anchor, offset) = match &shown {
                Some(shown) if shown.paragraph_count() != text.paragraph_count() => {
                    self.splice_measured(shown, text, resized, anchor)
                }
                Some(shown) if !resized => {
                    self.update_measured(shown, text);
                    anchor
                }
                _ => {
                    self.rebuild_measured(shown.as_ref(), text, resized);
                    anchor
                }
            };
            if self.scroll > 0. {
                self.scroll = self.heights.top(anchor.min(text.paragraph_count() - 1))
                    + offset
                    + f64::from(padding(self.theme)[1]);
            }
            self.shown = Some(text.clone());
        }
        if self.last_selection != Some(view.selection) {
            self.last_selection = Some(view.selection);
            self.reveal |= self.focused;
        }
        let caret = self.focused.then(|| text.locate(view.caret));
        if self.reveal
            && let Some((index, start, _)) = caret
        {
            self.ensure(tcx, text, index);
            let rect = self.caret_rect(index, view.caret - start);
            let (_, _, _, y1) = rect;
            if rect.1 < 0. {
                self.scroll =
                    (self.scroll + f64::from(rect.1) - f64::from(padding(self.theme)[1])).max(0.);
            } else if y1 > self.size[1] {
                self.scroll += f64::from(y1 - self.size[1] + padding(self.theme)[1]);
            }
        }
        self.reveal = false;

        let max_scroll = self.max_scroll(text);
        self.scroll = self.scroll.clamp(0., max_scroll);
        let [_, pad] = padding(self.theme);
        let anchor = self.heights.at((self.scroll - f64::from(pad)).max(0.));
        let bottom = self.scroll + f64::from(self.size[1] + pad);
        self.visible_tops.clear();
        let mut index = anchor;
        while index < text.paragraph_count() {
            let top = self.heights.top(index);
            if top.partial_cmp(&bottom) != Some(std::cmp::Ordering::Less) {
                break;
            }
            self.ensure(tcx, text, index);
            self.visible_tops.push(top);
            index += 1;
        }
        self.visible = anchor..index;
        if self.scroll > self.max_scroll(text) {
            self.scroll = self.max_scroll(text);
            let start = self.heights.at((self.scroll - f64::from(pad)).max(0.));
            for index in start..anchor {
                self.ensure(tcx, text, index);
            }
            self.visible.start = start;
            // Measuring preceding paragraphs can move all previously collected tops.
            if start < anchor {
                self.visible_tops.clear();
                self.visible_tops
                    .extend(self.visible.clone().map(|index| self.heights.top(index)));
            }
        }
        if let Some((index, start, _)) = caret {
            if self.visible.contains(&index) {
                let (x0, y0, x1, y1) = self.caret_rect(index, view.caret - start);
                self.caret = Some([x0, y0, x1, y1]);
            } else {
                self.caret = None;
            }
        } else {
            self.caret = None;
        }

        // Retain metrics after a paragraph leaves the viewport, but release
        // glyph layouts outside the visible range and its navigation margins.
        let cached = self.visible.start.saturating_sub(3)..self.visible.end.saturating_add(3);
        self.shaped_indices.retain(|index| {
            if cached.contains(index) {
                true
            } else {
                self.measured.get_mut(index).unwrap().shaped = None;
                false
            }
        });
    }

    fn ensure(&mut self, tcx: &mut TextContext, text: &Text, index: usize) {
        if self
            .measured
            .get(&index)
            .is_some_and(|old| old.shaped.is_some())
        {
            return;
        }
        let leaf = text.leaf_at(index).1.clone();
        let shaped = shape(tcx, text, index, self.size[0], self.theme);
        let height = shaped.height;
        let old = self.measured.insert(
            index,
            Measured {
                leaf,
                height,
                shaped: Some(shaped),
            },
        );
        self.heights
            .set(index, old.map(|record| record.height), Some(height));
        self.shaped_indices.insert(index);
    }

    fn shaped(&self, index: usize) -> Option<&Shaped> {
        if self.layout_width != self.size[0] {
            return None;
        }
        self.measured.get(&index)?.shaped.as_ref()
    }

    fn vertical_origin(&self, index: usize, paragraph: &Shaped) -> f32 {
        self.vertical_origin_at(self.heights.top(index), paragraph)
    }

    fn vertical_origin_at(&self, top: f64, paragraph: &Shaped) -> f32 {
        (top - self.scroll) as f32 + padding(self.theme)[1] + paragraph.above
    }

    fn scroll_anchor(&self) -> (usize, f64) {
        let offset = (self.scroll - f64::from(padding(self.theme)[1])).max(0.);
        let index = self.heights.at(offset);
        (index, offset - self.heights.top(index))
    }

    fn max_scroll(&self, text: &Text) -> f64 {
        (self.heights.top(text.paragraph_count())
            + f64::from(2. * padding(self.theme)[1] - self.size[1]))
        .max(0.)
    }

    fn caret_rect(&self, index: usize, rune: usize) -> (f32, f32, f32, f32) {
        let paragraph = self.shaped(index).unwrap();
        let geometry = paragraph
            .cursor(rune, self.affinity)
            .geometry(&paragraph.layout, 1.);
        let y = self.vertical_origin(index, paragraph);
        (
            paragraph.left + geometry.x0 as f32,
            y + geometry.y0 as f32,
            paragraph.left + geometry.x1 as f32,
            y + geometry.y1 as f32,
        )
    }

    fn paragraph_at_y(&self, y: f64) -> Option<(usize, &Shaped)> {
        self.shown.as_ref()?;
        let index = self
            .heights
            .at(y + self.scroll - f64::from(padding(self.theme)[1]));
        Some((index, self.shaped(index)?))
    }

    fn hit(&self, point: Point) -> Option<(usize, usize, Affinity)> {
        let (index, paragraph) = self.paragraph_at_y(point.y)?;
        let x = point.x as f32 - paragraph.left;
        let y = point.y as f32 - self.vertical_origin(index, paragraph);
        let cursor = Cursor::from_point(&paragraph.layout, x, y);
        let start = self.shown.as_ref()?.leaf_at(index).0;
        Some((
            start + paragraph.rune_at(cursor.index()),
            index,
            cursor.affinity(),
        ))
    }
}

impl Widget for RichTextEditor {
    fn has_text_edit_menu(&self) -> bool {
        true
    }

    fn set_text_edit_menu(&mut self, labels: &plico::TextEditMenuLabels, right_to_left: bool) {
        if self.menu.labels != *labels {
            self.menu.labels.clone_from(labels);
        }
        self.menu.right_to_left = right_to_left;
    }

    fn layout_changed(&mut self, geometry: WidgetGeometry) {
        self.size = geometry.content_size;
        self.menu.local_to_window = geometry.local_to_window;
    }

    fn prepare_for_event(&mut self, text: &mut TextContext) -> WidgetChanges {
        let view = self.view();
        self.prepare(text, &view);
        if self.focused {
            let index = view.text.locate(view.caret).0;
            for nearby in index.saturating_sub(1)..(index + 2).min(view.text.paragraph_count()) {
                self.ensure(text, &view.text, nearby);
            }
        }
        WidgetChanges::empty()
    }

    fn prepare_for_key_event(&mut self, text: &mut TextContext, key: &plico::KeyEvent) {
        self.prepare_navigation(text, key);
    }

    fn paint(&mut self, cx: &mut PaintContext<'_>) {
        self.size = cx.size();
        let view = self.view();
        self.prepare(cx.text(), &view);
        self.paint_document(cx, &view);
    }

    fn focus_changed(&mut self, focused: bool) -> WidgetChanges {
        self.focused = focused;
        self.reveal = focused;
        if !focused {
            self.clipboard.cancel_focused_paste();
            self.composition = Composition::default();
            self.pointer_selection.cancel();
            self.pressed_link = None;
            self.caret = None;
        }
        WidgetChanges::REDRAW
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn accessibility(&self) -> WidgetAccessibility {
        WidgetAccessibility {
            role: Some(SemanticRole::TextInput),
            value: Some(self.document.text().plain_text()),
            read_only: self.read_only,
            multiline: true,
            ..WidgetAccessibility::default()
        }
    }

    fn accessible_text(&self) -> Option<plico_renderer::platform::accessibility::SemanticText> {
        Some(self.semantic_text())
    }

    fn activate_accessible_text_link(&mut self, revision: u64, start: usize) -> bool {
        self.accessible_link_url(revision, start)
            .is_some_and(|url| self.open_link(url))
    }

    fn set_accessible_text_selection(&mut self, revision: u64, selection: [usize; 2]) -> bool {
        if !self.document.set_accessible_selection(revision, selection) {
            return false;
        }
        self.composition = Composition::default();
        self.affinity = Affinity::Downstream;
        self.preferred_x = None;
        self.reveal = true;
        true
    }

    fn accepts_text_input(&self) -> bool {
        !self.read_only
    }

    fn take_effect(&mut self) -> Option<plico_renderer::EffectRequest> {
        self.effects.pop()
    }

    fn complete_effect(&mut self, completion: plico_renderer::EffectCompletion) {
        if completion.op == plico_renderer::platform::effect::builtin::CONTEXT_MENU_SHOW {
            self.complete_edit_menu(completion);
        } else {
            self.complete_clipboard(completion);
        }
    }

    fn poll_async_changes(&mut self) -> WidgetChanges {
        let mut changes = if self.clipboard.take_changed() {
            WidgetChanges::VALUE | WidgetChanges::SELECTION | WidgetChanges::REDRAW
        } else {
            WidgetChanges::empty()
        };
        if std::mem::take(&mut self.read_only_changed) {
            changes |= WidgetChanges::REDRAW | WidgetChanges::SEMANTICS;
        }
        changes | std::mem::take(&mut self.menu.changes)
    }

    fn set_frame_time(&mut self, time: FrameTime) {
        self.now = time.now;
    }

    fn set_multi_click_settings(&mut self, settings: MultiClickSettings) {
        self.pointer_selection.set_settings(settings);
    }

    fn handle_event(&mut self, event: &UiEvent) -> WidgetEventResult {
        self.input(event)
    }

    fn ime_cursor_area(&self) -> Option<[f32; 4]> {
        self.caret.filter(|_| !self.read_only)
    }

    fn ime_query_text(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<String>> {
        self.query_document(range)
    }
    fn ime_text_for_range(&self, range: Range<usize>) -> Option<String> {
        self.query_document(range).map(|result| result.value)
    }
    fn ime_query_bounds(&self, range: Range<usize>) -> Option<plico::ImeRangeResult<[f32; 4]>> {
        self.query_bounds(range)
    }
    fn ime_bounds_for_range(&self, range: Range<usize>) -> Option<[f32; 4]> {
        self.query_bounds(range).map(|result| result.value)
    }
    fn ime_character_index_for_point(&self, point: Point) -> Option<usize> {
        let text = self.query_layout()?;
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        Some(text.utf16_offset(self.hit(point)?.0))
    }
    fn ime_state(&self) -> Option<WidgetImeState> {
        self.input_method_state()
    }
}

fn ordered([a, b]: [usize; 2]) -> Range<usize> {
    a.min(b)..a.max(b)
}
