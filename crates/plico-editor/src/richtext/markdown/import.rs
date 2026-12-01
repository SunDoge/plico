// Adapted from MyGO ui/richtext/markdown_parse.go. See crates/plico/third_party/README.md.
use super::super::{
    Attachment, Attributes, ListKind, OBJECT_REPLACEMENT, Paragraph, ParagraphStyle, Run, Text,
    html::valid_url,
};
use pulldown_cmark::{Event, OffsetIter, Options, Parser, Tag, TagEnd};
use std::{iter::Peekable, ops::Range};

pub(super) fn read(markdown: &str) -> Text {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let mut reader = Reader {
        events: Events {
            inner: Parser::new_ext(markdown, options)
                .into_offset_iter()
                .peekable(),
            range: 0..0,
        },
        source: markdown,
        paragraphs: Vec::new(),
        footnote: String::new(),
    };
    reader.blocks(&ParagraphStyle::default(), 0, 0);
    Text::from_paragraphs(reader.paragraphs)
}

struct Reader<'a> {
    events: Events<'a>,
    source: &'a str,
    paragraphs: Vec<Paragraph>,
    footnote: String,
}

struct Events<'a> {
    inner: Peekable<OffsetIter<'a>>,
    range: Range<usize>,
}

impl<'a> Events<'a> {
    fn peek(&mut self) -> Option<&Event<'a>> {
        self.inner.peek().map(|(event, _)| event)
    }
}

impl<'a> Iterator for Events<'a> {
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let (event, range) = self.inner.next()?;
        self.range = range;
        Some(event)
    }
}

impl Reader<'_> {
    fn push(&mut self, section: &ParagraphStyle, mut runs: Vec<Run>) {
        if !self.footnote.is_empty() {
            runs.insert(
                0,
                Run::new(std::mem::take(&mut self.footnote), Attributes::default()),
            );
        }
        self.paragraphs.push(Paragraph {
            style: section.clone(),
            runs,
            end_attributes: None,
        });
    }

    fn blocks(&mut self, section: &ParagraphStyle, indent: u8, depth: usize) {
        while let Some(event) = self.events.next() {
            if matches!(event, Event::End(_)) {
                break;
            }
            self.block(event, section, indent, depth);
        }
    }

    fn block(&mut self, event: Event<'_>, section: &ParagraphStyle, indent: u8, depth: usize) {
        if depth >= 128 {
            if let Event::Start(tag) = event {
                self.skip(tag.to_end());
            }
            return;
        }
        match event {
            Event::Start(Tag::Paragraph) => self.paragraph(section.clone()),
            Event::Start(Tag::Heading { level, .. }) => {
                let mut heading = section.clone();
                heading.heading = level as u8;
                heading.list = ListKind::None;
                heading.checked = false;
                self.paragraph(heading);
            }
            Event::Start(Tag::BlockQuote(_)) => {
                let mut quote = section.clone();
                quote.quote_depth = if quote.quote {
                    quote.quote_depth.max(1).saturating_add(1)
                } else {
                    0
                };
                quote.quote = true;
                self.blocks(&quote, indent, depth + 1);
            }
            Event::Start(Tag::List(first)) => {
                let kind = if first.is_some() {
                    ListKind::Numbers
                } else {
                    ListKind::Bullets
                };
                while matches!(self.events.peek(), Some(Event::Start(Tag::Item))) {
                    self.events.next();
                    self.item(section, kind, indent, depth + 1);
                }
                self.consume_end();
            }
            Event::Start(Tag::CodeBlock(_)) => {
                let source = self.raw(TagEnd::CodeBlock);
                let mut style = section.clone();
                style.heading = 0;
                style.code_block = true;
                for line in source.strip_suffix('\n').unwrap_or(&source).split('\n') {
                    self.push(&style, vec![Run::new(line, Attributes::default())]);
                }
            }
            Event::Start(Tag::HtmlBlock) => {
                let source = self.raw(TagEnd::HtmlBlock);
                self.html_block(&source, section);
            }
            Event::Start(Tag::Table(_)) => self.table(section),
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let saved = std::mem::take(&mut self.footnote);
                self.footnote = format!("{saved}[{label}] ");
                self.blocks(section, indent, depth + 1);
                if !self.footnote.is_empty() {
                    self.footnote = saved;
                }
            }
            Event::Html(source) => self.html_block(&source, section),
            Event::Start(tag) => self.skip(tag.to_end()),
            _ => {}
        }
    }

    fn html_block(&mut self, source: &str, section: &ParagraphStyle) {
        let fragment = Text::from_html(source);
        if fragment.is_empty()
            && fragment
                .paragraph(0)
                .is_some_and(|p| p.style == ParagraphStyle::default())
        {
            return;
        }
        for paragraph in fragment.paragraphs() {
            let mut style = paragraph.style.clone();
            let outer = if section.quote {
                section.quote_depth.max(1)
            } else {
                0
            };
            let inner = if style.quote {
                style.quote_depth.max(1)
            } else {
                0
            };
            let depth = outer.saturating_add(inner);
            style.quote = depth > 0;
            style.quote_depth = if depth > 1 { depth } else { 0 };
            style.indent = style.indent.saturating_add(section.indent);
            self.push(&style, paragraph.runs.clone());
        }
    }

    fn item(&mut self, section: &ParagraphStyle, kind: ListKind, indent: u8, depth: usize) {
        let mut item = ParagraphStyle {
            list: kind,
            indent,
            quote: section.quote,
            quote_depth: section.quote_depth,
            ..ParagraphStyle::default()
        };
        let mut continuation = item.clone();
        continuation.list = ListKind::None;
        continuation.indent = indent.saturating_add(1);
        if let Some(Event::TaskListMarker(checked)) = self.events.peek() {
            item.list = ListKind::Tasks;
            item.checked = *checked;
            self.events.next();
        }
        match self.events.peek() {
            Some(Event::Start(Tag::Paragraph)) => {
                self.events.next();
                self.paragraph(item);
            }
            Some(Event::Start(Tag::Heading { .. })) => {
                let first = self.events.next().unwrap();
                self.block(first, &item, continuation.indent, depth);
            }
            Some(event) if is_inline(event) => self.paragraph(item),
            _ => self.push(&item, Vec::new()),
        }
        while let Some(event) = self.events.next() {
            if event == Event::End(TagEnd::Item) {
                return;
            }
            self.block(event, &continuation, continuation.indent, depth);
        }
    }

    fn paragraph(&mut self, mut style: ParagraphStyle) {
        if let Some(Event::TaskListMarker(checked)) = self.events.peek() {
            style.list = ListKind::Tasks;
            style.checked = *checked;
            self.events.next();
        }
        let (parts, bare_task) = self.inlines(Attributes::default());
        if matches!(
            self.events.peek(),
            Some(Event::End(TagEnd::Paragraph | TagEnd::Heading(_)))
        ) {
            self.events.next();
        }
        if style.list != ListKind::None
            && style.list != ListKind::Tasks
            && let Some(checked) = bare_task
        {
            style.list = ListKind::Tasks;
            style.checked = checked;
            self.push(&style, Vec::new());
            return;
        }
        for runs in parts {
            self.push(&style, runs);
            if style.list != ListKind::None {
                style.list = ListKind::None;
                style.checked = false;
                style.indent = style.indent.saturating_add(1);
            }
        }
    }

    fn table(&mut self, section: &ParagraphStyle) {
        while let Some(Event::Start(Tag::TableHead | Tag::TableRow)) = self.events.peek() {
            let header = matches!(self.events.next(), Some(Event::Start(Tag::TableHead)));
            let base = Attributes {
                weight: if header { 700 } else { 0 },
                ..Attributes::default()
            };
            let mut row = vec![Vec::new()];
            let mut first = true;
            while matches!(self.events.peek(), Some(Event::Start(Tag::TableCell))) {
                self.events.next();
                if !first {
                    row.last_mut().unwrap().push(Run::new("\t", base.clone()));
                }
                let (parts, _) = self.inlines(base.clone());
                let mut parts = parts.into_iter();
                row.last_mut().unwrap().extend(parts.next().unwrap());
                row.extend(parts);
                self.consume_end();
                first = false;
            }
            self.consume_end();
            for runs in row {
                self.push(section, runs);
            }
        }
        self.consume_end();
    }

    fn inlines(&mut self, base: Attributes) -> (Vec<Vec<Run>>, Option<bool>) {
        let mut inline = Inline {
            attributes: base,
            ..Inline::default()
        };
        let mut lines = vec![Vec::new()];
        let mut marker_start = None;
        let mut marker_end = 0;
        let mut only_marker = true;
        while self.events.peek().is_some_and(is_inline) {
            let event = self.events.next().unwrap();
            let line = lines.last_mut().unwrap();
            match event {
                Event::Text(text) => {
                    marker_start.get_or_insert(self.events.range.start);
                    marker_end = self.events.range.end;
                    inline.emit(line, &text);
                }
                Event::SoftBreak => {
                    only_marker = false;
                    inline.emit(line, " ");
                }
                Event::HardBreak => {
                    only_marker = false;
                    lines.push(Vec::new());
                }
                Event::Code(text) => {
                    only_marker = false;
                    let mut attributes = inline.effective();
                    attributes.code = true;
                    line.push(Run::new(text.as_ref(), attributes));
                }
                Event::InlineHtml(tag) => {
                    only_marker = false;
                    if inline.html(&tag) {
                        lines.push(Vec::new());
                    }
                }
                Event::FootnoteReference(label) => {
                    only_marker = false;
                    inline.emit(line, &format!("[{label}]"));
                }
                Event::Start(Tag::Image { dest_url, .. }) => {
                    only_marker = false;
                    let name = self.image_name();
                    let mut attributes = inline.effective();
                    attributes.attachment = Some(Attachment {
                        image: None,
                        width: 0.,
                        height: 0.,
                        name,
                        url: valid_url(&dest_url).unwrap_or_default().to_owned(),
                    });
                    line.push(Run::new(OBJECT_REPLACEMENT.to_string(), attributes));
                }
                Event::Start(tag) => {
                    only_marker = false;
                    inline.open(tag);
                }
                Event::End(_) => inline.close(),
                _ => {}
            }
        }
        let bare_task = marker_start
            .filter(|&start| only_marker && !self.source[..start].ends_with('\\'))
            .and_then(|start| match self.source[start..marker_end].trim() {
                "[ ]" => Some(false),
                "[x]" | "[X]" => Some(true),
                _ => None,
            });
        (lines, bare_task)
    }

    fn image_name(&mut self) -> String {
        let mut name = String::new();
        let mut nested = 0;
        for event in self.events.by_ref() {
            match event {
                Event::Start(Tag::Image { .. }) => nested += 1,
                Event::End(TagEnd::Image) if nested == 0 => break,
                Event::End(TagEnd::Image) => nested -= 1,
                Event::Text(text) | Event::Code(text) => name.push_str(&text),
                Event::HardBreak | Event::SoftBreak => name.push(' '),
                _ => {}
            }
        }
        name
    }

    fn raw(&mut self, end: TagEnd) -> String {
        let mut source = String::new();
        for event in self.events.by_ref() {
            if event == Event::End(end) {
                break;
            }
            if let Event::Text(text) | Event::Html(text) = event {
                source.push_str(&text);
            }
        }
        source
    }

    fn consume_end(&mut self) {
        if matches!(self.events.peek(), Some(Event::End(_))) {
            self.events.next();
        }
    }

    fn skip(&mut self, end: TagEnd) {
        let mut nested = 0;
        for event in self.events.by_ref() {
            match event {
                Event::End(tag) if tag == end && nested == 0 => return,
                Event::Start(tag) if tag.to_end() == end => nested += 1,
                Event::End(tag) if tag == end => nested -= 1,
                _ => {}
            }
        }
    }
}

fn is_inline(event: &Event<'_>) -> bool {
    match event {
        Event::Start(tag) => matches!(
            tag.to_end(),
            TagEnd::Link
                | TagEnd::Image
                | TagEnd::Emphasis
                | TagEnd::Strong
                | TagEnd::Strikethrough
        ),
        Event::End(tag) => matches!(
            tag,
            TagEnd::Link | TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough
        ),
        _ => matches!(
            event,
            Event::Text(_)
                | Event::Code(_)
                | Event::HardBreak
                | Event::SoftBreak
                | Event::InlineHtml(_)
                | Event::FootnoteReference(_)
        ),
    }
}

#[derive(Default)]
struct Inline {
    attributes: Attributes,
    stack: Vec<Attributes>,
    html: [usize; 5],
}

impl Inline {
    fn emit(&self, runs: &mut Vec<Run>, text: &str) {
        runs.push(Run::new(text, self.effective()));
    }

    fn effective(&self) -> Attributes {
        let mut a = self.attributes.clone();
        if self.html[0] > 0 {
            a.weight = 700;
        }
        a.italic |= self.html[1] > 0;
        a.underline |= self.html[2] > 0;
        a.strikethrough |= self.html[3] > 0;
        a.code |= self.html[4] > 0;
        a
    }

    fn open(&mut self, tag: Tag<'_>) {
        self.stack.push(self.attributes.clone());
        match tag {
            Tag::Strong => self.attributes.weight = 700,
            Tag::Emphasis => self.attributes.italic = true,
            Tag::Strikethrough => self.attributes.strikethrough = true,
            Tag::Link { dest_url, .. } => {
                self.attributes.link = valid_url(&dest_url).unwrap_or_default().to_owned()
            }
            _ => {}
        }
    }

    fn close(&mut self) {
        if let Some(previous) = self.stack.pop() {
            self.attributes = previous;
        }
    }

    fn html(&mut self, tag: &str) -> bool {
        let Some(tag) = tag.strip_prefix('<').and_then(|tag| tag.strip_suffix('>')) else {
            return false;
        };
        let (tag, close) = tag
            .strip_prefix('/')
            .map_or((tag, false), |tag| (tag, true));
        let name = tag
            .split(|c: char| c.is_ascii_whitespace() || c == '/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let index = match name.as_str() {
            "br" => return !close,
            "b" | "strong" => 0,
            "i" | "em" => 1,
            "u" | "ins" => 2,
            "s" | "del" | "strike" => 3,
            "code" => 4,
            _ => return false,
        };
        if close {
            self.html[index] = self.html[index].saturating_sub(1);
        } else if !tag.ends_with('/') {
            self.html[index] += 1;
        }
        false
    }
}
