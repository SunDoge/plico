// HTML exchange follows MyGO ui/richtext/html.go.
use super::{
    Attachment, Attributes, ListKind, OBJECT_REPLACEMENT, Paragraph, ParagraphStyle, Run, Text,
};
use html5ever::{parse_document, tendril::TendrilSink};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use plico::{Align, Color, Theme};
use std::fmt::Write;

impl Text {
    /// Export rich text as HTML. Semantic colors are resolved in this theme.
    pub fn to_html(&self, theme: Theme) -> String {
        let mut html = String::from("<meta charset=\"utf-8\">");
        let paragraphs: Vec<_> = self.paragraphs().collect();
        write_blocks(&mut html, &paragraphs, 0, theme);
        html
    }

    /// Import the document content of an HTML fragment. Scripts, embedded
    /// documents and their attributes are never interpreted as editor data.
    pub fn from_html(html: &str) -> Self {
        let dom = parse_document(RcDom::default(), Default::default()).one(html);
        let mut parser = Import {
            space: true,
            ..Import::default()
        };
        parser.visit(&dom.document, &Attributes::default(), 0);
        parser.flush();
        while parser.output.len() > 1
            && parser.output.last().is_some_and(|last| {
                last.is_empty() && !last.style.code_block && last.style.list == ListKind::None
            })
        {
            parser.output.pop();
        }
        Self::from_paragraphs(parser.output)
    }
}

fn quote_depth(style: &ParagraphStyle) -> u8 {
    if style.quote {
        style.quote_depth.max(1)
    } else {
        0
    }
}

fn write_blocks(html: &mut String, mut paragraphs: &[&Paragraph], quote: u8, theme: Theme) {
    while let Some((first, rest)) = paragraphs.split_first() {
        let style = &first.style;
        if quote_depth(style) > quote {
            let count = paragraphs
                .iter()
                .take_while(|p| quote_depth(&p.style) > quote)
                .count();
            html.push_str("<blockquote>");
            write_blocks(html, &paragraphs[..count], quote + 1, theme);
            html.push_str("</blockquote>");
            paragraphs = &paragraphs[count..];
        } else if style.list != ListKind::None {
            let count = paragraphs
                .iter()
                .take_while(|p| quote_depth(&p.style) == quote && p.style.list != ListKind::None)
                .count();
            let mut remaining = &paragraphs[..count];
            while !remaining.is_empty() {
                remaining = write_list(html, remaining, theme);
            }
            paragraphs = &paragraphs[count..];
        } else if style.code_block {
            let count = paragraphs
                .iter()
                .take_while(|p| {
                    quote_depth(&p.style) == quote
                        && p.style.code_block
                        && p.style.indent == style.indent
                        && p.style.list == ListKind::None
                })
                .count();
            html.push_str("<pre");
            block_attributes(html, style, true);
            html.push_str("><code>");
            for (index, paragraph) in paragraphs[..count].iter().enumerate() {
                if index != 0 {
                    html.push('\n');
                }
                write_runs(html, paragraph, theme);
            }
            html.push_str("</code></pre>");
            paragraphs = &paragraphs[count..];
        } else {
            let tag = if style.heading == 0 {
                "p".to_owned()
            } else {
                format!("h{}", style.heading)
            };
            let _ = write!(html, "<{tag}");
            block_attributes(html, style, true);
            html.push('>');
            write_runs(html, first, theme);
            let _ = write!(html, "</{tag}>");
            paragraphs = rest;
        }
    }
}

fn write_list<'a>(
    html: &mut String,
    mut paragraphs: &'a [&'a Paragraph],
    theme: Theme,
) -> &'a [&'a Paragraph] {
    let style = &paragraphs[0].style;
    let tag = if style.list == ListKind::Numbers {
        "ol"
    } else {
        "ul"
    };
    let _ = write!(html, "<{tag}>");
    while let Some((first, rest)) = paragraphs.split_first() {
        let item = &first.style;
        if item.indent != style.indent || item.list != style.list {
            break;
        }
        html.push_str("<li");
        block_attributes(html, item, true);
        html.push('>');
        if item.list == ListKind::Tasks {
            html.push_str("<input type=\"checkbox\" disabled");
            if item.checked {
                html.push_str(" checked");
            }
            html.push_str("> ");
        }
        write_runs(html, first, theme);
        paragraphs = rest;
        while paragraphs
            .first()
            .is_some_and(|next| next.style.indent > item.indent)
        {
            paragraphs = write_list(html, paragraphs, theme);
        }
        html.push_str("</li>");
    }
    let _ = write!(html, "</{tag}>");
    paragraphs
}

fn block_attributes(html: &mut String, style: &ParagraphStyle, indent: bool) {
    if indent && style.indent != 0 {
        let _ = write!(html, " data-plico-indent=\"{}\"", style.indent);
    }
    match style.align {
        Align::Center => html.push_str(" style=\"text-align:center\""),
        Align::End => html.push_str(" style=\"text-align:right\""),
        _ => {}
    }
}

fn write_runs(html: &mut String, paragraph: &Paragraph, theme: Theme) {
    for run in &paragraph.runs {
        let a = &run.attributes;
        let link = valid_url(&a.link);
        if let Some(link) = link {
            html.push_str("<a href=\"");
            escape(html, link);
            html.push_str("\">");
        }
        for (enabled, tag) in [
            (a.bold(), "strong"),
            (a.italic, "em"),
            (a.underline, "u"),
            (a.strikethrough, "s"),
            (a.code, "code"),
        ] {
            if enabled {
                let _ = write!(html, "<{tag}>");
            }
        }
        let span = a.weight != 0
            || a.size > 0.
            || a.color.is_some()
            || a.background.is_some()
            || (!a.font.is_empty()
                && a.font
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '-' | '_')));
        if span {
            html.push_str("<span style=\"");
            if a.weight != 0 {
                let _ = write!(html, "font-weight:{};", a.weight);
            }
            if a.size > 0. {
                let _ = write!(html, "font-size:{}px;", a.size);
            }
            if let Some(color) = a.color {
                let _ = write!(html, "color:#{:06x};", theme.resolve(color));
            }
            if let Some(color) = a.background {
                let _ = write!(html, "background-color:#{:06x};", theme.resolve(color));
            }
            if !a.font.is_empty()
                && a.font
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, ' ' | ',' | '-' | '_'))
            {
                html.push_str("font-family:");
                escape(html, &a.font);
                html.push(';');
            }
            html.push_str("\">");
        }
        if let Some(attachment) = &a.attachment {
            html.push_str("<img alt=\"");
            escape(html, &attachment.name);
            html.push('"');
            if let Some(url) = valid_url(&attachment.url) {
                html.push_str(" src=\"");
                escape(html, url);
                html.push('"');
            }
            if attachment.width > 0. {
                let _ = write!(html, " width=\"{}\"", attachment.width);
            }
            if attachment.height > 0. {
                let _ = write!(html, " height=\"{}\"", attachment.height);
            }
            html.push('>');
        } else {
            escape(html, &run.text);
        }
        if span {
            html.push_str("</span>");
        }
        for (enabled, tag) in [
            (a.code, "code"),
            (a.strikethrough, "s"),
            (a.underline, "u"),
            (a.italic, "em"),
            (a.bold(), "strong"),
        ] {
            if enabled {
                let _ = write!(html, "</{tag}>");
            }
        }
        if link.is_some() {
            html.push_str("</a>");
        }
    }
}

pub(super) fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

pub(super) use plico::document_link as valid_url;

#[derive(Default)]
struct Import {
    output: Vec<Paragraph>,
    style: ParagraphStyle,
    current: Option<Paragraph>,
    lists: Vec<ListKind>,
    pre: bool,
    space: bool,
    br: bool,
}

impl Import {
    fn begin(&mut self) -> &mut Paragraph {
        self.current.get_or_insert_with(|| Paragraph {
            style: self.style.clone(),
            ..Paragraph::default()
        })
    }

    fn flush(&mut self) {
        self.br = false;
        let Some(mut current) = self.current.take() else {
            return;
        };
        if !self.pre
            && let Some(run) = current.runs.last_mut()
        {
            run.text.truncate(run.text.trim_end_matches(' ').len());
            if run.text.is_empty() {
                current.runs.pop();
            }
        }
        self.output.push(current);
        self.space = true;
    }

    fn text(&mut self, text: &str, attributes: &Attributes) {
        if self.pre {
            for (index, line) in text.split('\n').enumerate() {
                if index > 0 {
                    self.begin();
                    self.flush();
                }
                self.begin().runs.push(Run::new(line, attributes.clone()));
            }
            return;
        }
        let mut collapsed = String::new();
        for c in text.chars() {
            if matches!(c, ' ' | '\n' | '\r' | '\t' | '\u{c}') {
                if !self.space {
                    collapsed.push(' ');
                }
                self.space = true;
            } else {
                collapsed.push(if c == '\u{a0}' { ' ' } else { c });
                self.space = false;
            }
        }
        if !collapsed.is_empty() {
            self.begin()
                .runs
                .push(Run::new(collapsed, attributes.clone()));
        }
    }

    fn visit(&mut self, node: &Handle, attributes: &Attributes, depth: usize) {
        if depth >= 128 {
            return;
        }
        let NodeData::Element { name, attrs, .. } = &node.data else {
            if let NodeData::Text { contents } = &node.data {
                self.text(&contents.borrow(), attributes);
            } else {
                self.children(node, attributes, depth);
            }
            return;
        };
        let tag = name.local.as_ref();
        let attrs = attrs.borrow();
        let attr = |key: &str| {
            attrs
                .iter()
                .find(|a| a.name.local.as_ref() == key)
                .map(|a| a.value.as_ref())
        };
        let mut run = attributes.clone();
        let saved = self.style.clone();
        let pre = self.pre;
        if matches!(
            tag,
            "script" | "style" | "head" | "title" | "template" | "noscript" | "iframe" | "object"
        ) {
            return;
        }
        match tag {
            "br" => {
                self.begin();
                self.flush();
                self.br = true;
                return;
            }
            "img" => {
                let mut object = run.extending();
                object.attachment = Some(Attachment {
                    image: None,
                    name: attr("alt").unwrap_or_default().into(),
                    url: attr("src").and_then(valid_url).unwrap_or_default().into(),
                    width: attr("width").and_then(css_size).unwrap_or(0.),
                    height: attr("height").and_then(css_size).unwrap_or(0.),
                });
                self.begin()
                    .runs
                    .push(Run::new(OBJECT_REPLACEMENT.to_string(), object));
                self.space = false;
                return;
            }
            "input" => {
                if attr("type").is_some_and(|kind| kind.eq_ignore_ascii_case("checkbox")) {
                    let style = &mut self.begin().style;
                    style.list = ListKind::Tasks;
                    style.checked = attr("checked").is_some();
                }
                return;
            }
            "ul" | "ol" => {
                self.flush();
                self.lists.push(if tag == "ol" {
                    ListKind::Numbers
                } else {
                    ListKind::Bullets
                });
                self.children(node, &run, depth);
                self.lists.pop();
                self.flush();
                self.style = saved;
                return;
            }
            "b" | "strong" => run.weight = 700,
            "i" | "em" | "cite" | "dfn" => run.italic = true,
            "u" | "ins" => run.underline = true,
            "s" | "strike" | "del" => run.strikethrough = true,
            "code" | "kbd" | "samp" | "tt" if !pre => run.code = true,
            "a" => run.link = attr("href").and_then(valid_url).unwrap_or_default().into(),
            "td" | "th" => self.text(" ", &run),
            _ => {}
        }
        let heading = tag
            .strip_prefix('h')
            .and_then(|level| level.parse::<u8>().ok())
            .filter(|n| (1..=6).contains(n));
        let block = heading.is_some()
            || matches!(
                tag,
                "li" | "p"
                    | "div"
                    | "section"
                    | "article"
                    | "header"
                    | "footer"
                    | "main"
                    | "aside"
                    | "nav"
                    | "figure"
                    | "figcaption"
                    | "tr"
                    | "dt"
                    | "dd"
                    | "address"
                    | "center"
                    | "blockquote"
                    | "pre"
            );
        if block {
            self.flush();
            match tag {
                "li" => {
                    self.style.heading = 0;
                    self.style.list = self.lists.last().copied().unwrap_or(ListKind::Bullets);
                    self.style.indent = self.lists.len().saturating_sub(1).min(8) as u8;
                    self.style.checked = false;
                }
                "blockquote" => {
                    self.style.quote_depth = quote_depth(&self.style).saturating_add(1);
                    self.style.quote = true;
                }
                "pre" => {
                    self.style.code_block = true;
                    self.pre = true;
                }
                "center" => self.style.align = Align::Center,
                _ => {}
            }
            if let Some(level) = heading {
                self.style.heading = level;
                self.style.list = ListKind::None;
            }
            if let Some(indent) = attr("data-plico-indent").and_then(|n| n.parse::<u8>().ok()) {
                self.style.indent = indent.min(8);
            }
            if let Some(align) = attr("align").and_then(css_align) {
                self.style.align = align;
            }
        }
        if let Some(css) = attr("style") {
            apply_css(css, &mut run, block.then_some(&mut self.style));
        }
        let initial_count = self.output.len();
        self.children(node, &run, depth);
        if block {
            if self.current.is_none()
                && !self.br
                && self.output.len() == initial_count
                && matches!(tag, "p" | "li" | "pre")
            {
                self.begin();
            }
            self.flush();
            self.style = saved;
        }
        self.pre = pre;
    }

    fn children(&mut self, node: &Handle, attributes: &Attributes, depth: usize) {
        for child in node.children.borrow().iter() {
            self.visit(child, attributes, depth + 1);
        }
    }
}

fn css_align(value: &str) -> Option<Align> {
    Some(match value.trim().to_ascii_lowercase().as_str() {
        "center" => Align::Center,
        "right" | "end" => Align::End,
        "left" | "start" | "justify" => Align::Start,
        _ => return None,
    })
}

fn css_size(value: &str) -> Option<f32> {
    let value = value.trim();
    let (value, scale) = if let Some(points) = value.strip_suffix("pt") {
        (points, 4. / 3.)
    } else {
        (value.strip_suffix("px").unwrap_or(value), 1.)
    };
    let size = value.trim().parse::<f32>().ok()? * scale;
    (size.is_finite() && size > 0.).then_some(size.min(4096.))
}

fn css_color(value: &str) -> Option<Color> {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        let rgb = u32::from_str_radix(hex, 16).ok()?;
        return match hex.len() {
            3 => Some(Color::Literal(
                ((((rgb >> 8) & 15) * 17) << 16)
                    | ((((rgb >> 4) & 15) * 17) << 8)
                    | ((rgb & 15) * 17),
            )),
            6 => Some(Color::Literal(rgb)),
            _ => None,
        };
    }
    let rgb = value.strip_prefix("rgb(")?.strip_suffix(')')?;
    let mut values = rgb.split(',').map(|value| value.trim().parse::<u8>().ok());
    let r = values.next()??;
    let g = values.next()??;
    let b = values.next()??;
    values
        .next()
        .is_none()
        .then_some(Color::Literal(u32::from_be_bytes([0, r, g, b])))
}

fn apply_css(css: &str, run: &mut Attributes, mut style: Option<&mut ParagraphStyle>) {
    for declaration in css.split(';') {
        let Some((name, value)) = declaration.split_once(':') else {
            continue;
        };
        let value = value.trim().trim_end_matches("!important").trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "font-weight" => {
                run.weight = match value {
                    "bold" | "bolder" => 700,
                    "normal" | "lighter" => 0,
                    value => value.parse::<u16>().unwrap_or(run.weight),
                };
            }
            "font-style" => run.italic = value == "italic" || value.starts_with("oblique"),
            "text-decoration" | "text-decoration-line" => {
                run.underline = value != "none" && (run.underline || value.contains("underline"));
                run.strikethrough =
                    value != "none" && (run.strikethrough || value.contains("line-through"));
            }
            "font-size" => {
                if let Some(size) = css_size(value) {
                    run.size = size;
                }
            }
            "font-family" => run.font = value.to_owned(),
            "color" => {
                if let Some(color) = css_color(value) {
                    run.color = Some(color);
                }
            }
            "background-color" => {
                if let Some(color) = css_color(value) {
                    run.background = Some(color);
                }
            }
            "text-align" => {
                if let Some(style) = style.as_deref_mut()
                    && let Some(align) = css_align(value)
                {
                    style.align = align;
                }
            }
            _ => {}
        }
    }
}
