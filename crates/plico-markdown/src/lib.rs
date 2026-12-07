//! Cached Markdown paragraphs and a clock-driven append stream. No runtime or renderer.
//! The open top-level block is reparsed; reference syntax conservatively reparses all.
use plico::{InlineLink, InlineLinkActivation, TextSpan, prelude::*};
use pulldown_cmark::{Event, LinkType, Options, Tag, TagEnd};
use std::{ops::Range, sync::Arc, time::Duration};

mod alert;
pub use alert::AlertKind;
mod anchor;
pub use anchor::{AnchorBlock, AnchorResolver};
mod blocks;
mod copy;
mod footnotes;
mod link;
use blocks::parse;
pub use link::{
    LinkHandler, LinkHandlers, LinkMenuHandler, LinkPreview, LinkPreviewContent, LinkPreviewFactory,
};
mod retained;
mod table;
mod task;
pub use table::{Table, TableRow};
pub use task::TaskChange;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BlockKind {
    #[default]
    Paragraph,
    Heading(u8),
    Code,
    Quote,
    List,
    Item,
    Footnote,
    Rule,
    Table,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub source: Range<usize>,
    pub kind: BlockKind,
    pub text: String,
    pub spans: Vec<TextSpan>,
    pub links: Arc<[InlineLink]>,
    heading_anchor: Option<String>,
    alert: Option<alert::Alert>,
    footnote_label: Option<String>,
    /// Nested document blocks under a quotation, list, or list item.
    pub children: Vec<Block>,
    list: Option<blocks::List>,
    task: Option<task::Marker>,
    paragraph_wrapped: bool,
    pub appeared: Duration,
    pub table: Option<Box<Table>>,
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document {
    source: Arc<String>,
    blocks: Vec<Block>,
    /// Bytes submitted to the parser, useful for checking cache effectiveness.
    pub parsed_bytes: usize,
}
impl Document {
    pub fn source(&self) -> &str {
        self.source.as_str()
    }
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }
    pub fn update(&mut self, source: &str, now: Duration) {
        if self.source() == source {
            return;
        }
        // Keep one complete top-level block open. Blank lines do not close lists,
        // quotes or fences. Reference definitions can affect earlier paragraphs.
        let from = if source.starts_with(self.source()) && !source.contains('[') {
            let last = self.blocks.last();
            let previous = self.blocks.iter().rev().nth(1);
            // A partial row such as "|" can be parsed as a separate paragraph
            // until its next character. Keep the immediately preceding table
            // in the reparse window until a blank line closes it.
            match (previous, last) {
                (Some(table), Some(last))
                    if table.kind == BlockKind::Table
                        && !self.source()[table.source.end..last.source.start]
                            .contains(['\r', '\n']) =>
                {
                    table.source.start
                }
                (_, last) => last.map_or(0, |block| block.source.start),
            }
        } else {
            0
        };
        let keep = self
            .blocks
            .iter()
            .take_while(|b| b.source.end <= from)
            .count();
        let old = self.blocks.split_off(keep);
        self.parsed_bytes += source.len() - from;
        for mut block in parse(&source[from..], from, |_, _, _, _| {}) {
            block.appeared = old
                .iter()
                .find(|b| b.source.start == block.source.start)
                .map_or(now, |b| b.appeared);
            self.blocks.push(block);
        }
        let previous = Arc::make_mut(&mut self.source);
        if source.starts_with(previous.as_str()) {
            previous.push_str(&source[previous.len()..]);
        } else {
            previous.clear();
            previous.push_str(source);
        }
    }
}
fn options() -> Options {
    Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
}

impl Block {
    /// GitHub alert kind for a blockquote with a body.
    pub fn alert_kind(&self) -> Option<AlertKind> {
        self.alert
            .filter(|alert| !alert.marker_only)
            .map(|alert| alert.kind)
    }

    fn new(source: Range<usize>, kind: BlockKind) -> Self {
        Self {
            source,
            kind,
            text: String::new(),
            spans: Vec::new(),
            links: Arc::from([]),
            heading_anchor: None,
            alert: None,
            footnote_label: None,
            children: Vec::new(),
            list: None,
            task: None,
            paragraph_wrapped: false,
            appeared: Duration::ZERO,
            table: None,
        }
    }
}

#[derive(Default)]
struct Inline {
    bold: usize,
    italic: usize,
    strike: usize,
    pending_link: Option<(usize, String, String, bool)>,
    links: Vec<InlineLink>,
}
impl Inline {
    fn event(&mut self, block: &mut Block, event: &Event<'_>) {
        match event {
            Event::Start(Tag::Strong) => self.bold += 1,
            Event::Start(Tag::Emphasis) => self.italic += 1,
            Event::Start(Tag::Strikethrough) => self.strike += 1,
            Event::Start(Tag::Link {
                dest_url,
                title,
                link_type,
                ..
            }) => {
                self.pending_link = Some((
                    block.text.len(),
                    dest_url.to_string(),
                    title.to_string(),
                    matches!(link_type, LinkType::Autolink | LinkType::Email),
                ));
            }
            Event::End(TagEnd::Strong) => self.bold = self.bold.saturating_sub(1),
            Event::End(TagEnd::Emphasis) => self.italic = self.italic.saturating_sub(1),
            Event::End(TagEnd::Strikethrough) => self.strike = self.strike.saturating_sub(1),
            Event::End(TagEnd::Link) => {
                if let Some((start, url, title, automatic)) = self.pending_link.take()
                    && let Some(link) = InlineLink::external(start..block.text.len(), &url, &title)
                        .or_else(|| InlineLink::scoped(start..block.text.len(), &url, &title))
                {
                    self.links
                        .push(link.with_tooltip_description(!automatic && !url.starts_with('#')));
                }
            }
            _ => {
                let code = matches!(event, Event::Code(_));
                let text = match event {
                    Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t) => {
                        t.as_ref()
                    }
                    Event::SoftBreak | Event::HardBreak => "\n",
                    _ => return,
                };
                let start = block.text.len();
                block.text.push_str(text);
                if self.bold > 0
                    || self.italic > 0
                    || self.strike > 0
                    || self.pending_link.is_some()
                    || code
                {
                    block.spans.push(TextSpan {
                        range: start..block.text.len(),
                        weight: if self.bold > 0 { 700 } else { 400 },
                        italic: self.italic > 0,
                        font_size_percent: None,
                        strikethrough: self.strike > 0,
                        color: (self.pending_link.is_some() || code).then_some(Color::Accent),
                    });
                }
            }
        }
    }
    fn reference(&mut self, block: &mut Block, label: &str, notes: &footnotes::Notes) {
        let Some((number, target)) = notes.get(label) else {
            block.text.push_str(&format!("[^{label}]"));
            return;
        };
        let start = block.text.len();
        block.text.push_str(&format!("[{number}]"));
        let range = start..block.text.len();
        block.spans.push(TextSpan {
            range: range.clone(),
            weight: if self.bold > 0 { 700 } else { 400 },
            italic: self.italic > 0,
            font_size_percent: Some(75),
            strikethrough: self.strike > 0,
            color: Some(Color::Accent),
        });
        if self.pending_link.is_none()
            && let Some(link) =
                InlineLink::document_reference(range, target, &format!("Footnote {number}"))
        {
            self.links.push(link);
        }
    }

    fn finish(&mut self, block: &mut Block) {
        block.links = std::mem::take(&mut self.links).into();
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RevealUnit {
    #[default]
    Character,
    Word,
    Line,
    AtOnce,
}
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "StreamSnapshot")]
pub struct Stream {
    received: String,
    shown: usize,
    done: bool,
    last: Option<Duration>,
    credit: f64,
    pub unit: RevealUnit,
    pub reduced_motion: bool,
    #[serde(skip)]
    document: Document,
    #[serde(skip)]
    pending_anchor: Option<String>,
    #[serde(skip)]
    pending_reference: Option<usize>,
}
#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct StreamSnapshot {
    received: String,
    shown: usize,
    done: bool,
    last: Option<Duration>,
    credit: f64,
    unit: RevealUnit,
    reduced_motion: bool,
}
impl TryFrom<StreamSnapshot> for Stream {
    type Error = &'static str;
    fn try_from(value: StreamSnapshot) -> Result<Self, Self::Error> {
        if !value.received.is_char_boundary(value.shown) {
            return Err("shown offset must be a UTF-8 boundary inside received text");
        }
        if !value.credit.is_finite() || value.credit < 0. {
            return Err("reveal credit must be finite and nonnegative");
        }
        Ok(Self {
            received: value.received,
            shown: value.shown,
            done: value.done,
            last: value.last,
            credit: value.credit,
            unit: value.unit,
            reduced_motion: value.reduced_motion,
            document: Document::default(),
            pending_anchor: None,
            pending_reference: None,
        })
    }
}
impl Default for Stream {
    fn default() -> Self {
        Self {
            received: String::new(),
            shown: 0,
            done: false,
            last: None,
            credit: 0.,
            unit: RevealUnit::default(),
            reduced_motion: false,
            document: Document::default(),
            pending_anchor: None,
            pending_reference: None,
        }
    }
}
/// Interaction options for a Markdown view.
#[derive(Default)]
pub struct ViewOptions<'links, 'tasks> {
    pub links: LinkHandlers<'links>,
    /// Called after activation of a task checkbox. The source owns the value.
    pub on_task: Option<&'tasks mut dyn FnMut(TaskChange)>,
    /// Resolve a fragment against the displayed document before trying headings.
    /// The name is percent-decoded, without its hash, and keeps its original case.
    pub anchor_block: Option<AnchorResolver<'tasks>>,
}

impl Stream {
    /// Reveal a named block or matching heading, with or without its hash.
    /// A request can wait while the stream is still revealing the destination.
    /// Call again to repeat a completed jump.
    pub fn reveal_anchor(&mut self, name: &str) {
        self.pending_anchor = anchor::normalize(name);
    }

    fn anchor_target(&mut self, resolve: Option<AnchorResolver<'_>>) -> Option<anchor::Target> {
        let name = self.pending_anchor.as_deref()?;
        let open = self.is_receiving() || self.is_revealing();
        let trailing_heading_is_open = open && !self.document.source().ends_with(['\r', '\n']);
        let blocks = self.document.blocks();
        let target = resolve
            .and_then(|resolve| resolve(&self.document, name))
            .and_then(|target| anchor::custom(blocks, target))
            .or_else(|| {
                anchor::heading(
                    blocks,
                    name,
                    trailing_heading_is_open.then(|| self.document.source().len()),
                )
            });
        if target.is_some() || !open {
            self.pending_anchor = None;
        }
        target
    }

    /// Apply a task change from this stream after declaring the view.
    /// The replacement has the same byte length and preserves reveal progress.
    pub fn apply_task(&mut self, change: TaskChange) -> bool {
        change.apply_to(&mut self.received)
    }

    pub fn push(&mut self, chunk: &str) {
        self.received.push_str(chunk);
    }
    pub fn finish(&mut self) {
        self.done = true;
    }
    pub fn received(&self) -> &str {
        &self.received
    }
    pub fn shown(&self) -> &str {
        &self.received[..self.shown]
    }
    pub fn is_receiving(&self) -> bool {
        !self.done
    }
    pub fn is_revealing(&self) -> bool {
        self.shown < self.received.len()
    }
    pub fn document(&self) -> &Document {
        &self.document
    }
    /// Advance using logical time. Network completion does not skip pending reveal.
    pub fn tick(&mut self, now: Duration) {
        self.tick_with_motion_preference(now, false);
    }

    fn tick_with_motion_preference(&mut self, now: Duration, reduce_motion: bool) {
        let dt = self
            .last
            .map_or(0., |last| now.saturating_sub(last).as_secs_f64());
        self.last = Some(now);
        if reduce_motion || self.reduced_motion || self.unit == RevealUnit::AtOnce {
            self.shown = self.received.len();
        } else {
            let pending = &self.received[self.shown..];
            let count = match self.unit {
                RevealUnit::Character => pending.graphemes(true).count(),
                RevealUnit::Word => pending.split_word_bounds().count(),
                RevealUnit::Line => pending.split_inclusive('\n').count(),
                RevealUnit::AtOnce => 0,
            };
            // Smooth bursts, catching up in roughly 250ms; cap elapsed time after pause.
            self.credit += dt.min(0.25) * (count as f64 / 0.25).max(35.);
            let n = self.credit.floor() as usize;
            let mut bytes = 0;
            match self.unit {
                RevealUnit::Character => {
                    for part in pending.graphemes(true).take(n) {
                        bytes += part.len();
                    }
                }
                RevealUnit::Word => {
                    for part in pending.split_word_bounds().take(n) {
                        bytes += part.len();
                    }
                }
                RevealUnit::Line => {
                    for part in pending.split_inclusive('\n').take(n) {
                        if part.ends_with('\n') || self.done {
                            bytes += part.len();
                        } else {
                            break;
                        }
                    }
                }
                RevealUnit::AtOnce => {}
            }
            self.shown += bytes;
            self.credit = if self.shown == self.received.len() {
                0.
            } else if bytes > 0 {
                self.credit.fract()
            } else {
                self.credit.min(1.)
            };
        }
        self.document.update(&self.received[..self.shown], now);
    }
    /// Declare one text node per paragraph, preserving shaping across inline spans.
    #[component]
    pub fn show(&mut self, cx: &mut UiContext) {
        self.show_with_links(cx, LinkHandlers::default());
    }

    /// Show the same preview with application-owned link activation handlers.
    pub fn show_with_links(&mut self, cx: &mut UiContext, links: LinkHandlers<'_>) {
        self.show_with_options(
            cx,
            ViewOptions {
                links,
                ..ViewOptions::default()
            },
        );
    }

    /// Show the preview with optional task and link handlers.
    pub fn show_with_options(&mut self, cx: &mut UiContext, options: ViewOptions<'_, '_>) {
        let ViewOptions {
            links: mut handlers,
            on_task,
            anchor_block,
        } = options;
        self.tick(cx.now());
        let now = cx.now();
        let mut fading = false;
        let copy_source = cx.tr("markdown-copy-source", "Copy as Markdown");
        column(cx)
            .gap(14)
            .width_percent(100.)
            .copy_selection({
                // The provider belongs to this declaration. A weak reference
                // lets streaming appends retain the existing source buffer.
                let source = Arc::downgrade(&self.document.source);
                move |parts, mode| copy::payload(source.upgrade()?.as_str(), parts, mode)
            })
            .copy_source_menu_label(copy_source)
            .children(|cx| {
                let mut reference = None;
                for activation in cx.take_inline_link_actions() {
                    let destination = match activation {
                        InlineLinkActivation::Destination(destination) => destination,
                        InlineLinkActivation::DocumentReference(offset) => {
                            reference = Some(offset);
                            continue;
                        }
                    };
                    if let Some(handle) = &mut handlers.on_link {
                        handle(&destination);
                        cx.request_rebuild();
                    } else if link::anchor_destination(&destination) {
                        reference = None;
                        self.reveal_anchor(&destination);
                    } else if let Some(navigate) = &mut handlers.on_route
                        && link::route_destination(&destination)
                    {
                        navigate(&destination);
                        cx.request_rebuild();
                    }
                }
                let link_policy = link::Policy::from(&handlers);
                if let Some(build) = handlers.menu.take() {
                    cx.inline_link_menu(build);
                }
                if let Some(handle) = handlers.on_menu_command {
                    for selection in cx.take_inline_link_menu_selections() {
                        handle(&selection.destination, &selection.command);
                        cx.request_rebuild();
                    }
                }
                if let Some(preview) = handlers.preview_content {
                    cx.inline_link_preview(preview);
                }
                let anchor_target = if let Some(offset) = reference {
                    self.pending_anchor = None;
                    footnotes::definitions(self.document.blocks())
                        .into_iter()
                        .find(|block| block.source.start == offset)
                        .map(anchor::Target::from)
                } else {
                    self.anchor_target(anchor_block)
                };
                let mut view = blocks::View {
                    now,
                    open_end: (self.is_receiving() || self.is_revealing())
                        .then(|| self.document.source().len()),
                    reduced_motion: self.reduced_motion,
                    anchor: anchor_target,
                    links: link_policy,
                    source: self.document.source(),
                    on_task,
                    fading: false,
                    body_font: blocks::FONT,
                };
                view.show(cx, self.document.blocks());
                fading = view.fading;
            });
        if self.is_revealing() || fading {
            cx.request_animation_frame();
        }
    }
}
