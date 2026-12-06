// Adapted from MyGO ui/richtext/markdown.go. See crates/plico/third_party/README.md.
use super::super::{Attributes, ListKind, Paragraph, ParagraphStyle, Run, Text, html::valid_url};
use std::fmt::Write as _;

#[cfg(test)]
mod profile;

pub(super) fn write(text: &Text) -> String {
    let mut output = String::new();
    let mut paragraphs = text.paragraphs().peekable();
    let mut previous: Option<&ParagraphStyle> = None;
    let mut numbers = Vec::new();
    while let Some(paragraph) = paragraphs.next() {
        let style = &paragraph.style;
        let in_list = style.list != ListKind::None;
        let prefix = "> ".repeat(quote(style).into());
        if let Some(previous) = previous {
            output.push('\n');
            if !in_list || previous.list == ListKind::None || quote(previous) != quote(style) {
                for _ in 0..quote(previous).min(quote(style)) {
                    output.push_str("> ");
                }
                output.push('\n');
            }
        }
        if (!in_list && style.indent == 0)
            || previous
                .as_ref()
                .is_some_and(|previous| quote(previous) != quote(style))
        {
            numbers.clear();
        }
        previous = Some(style);
        if style.code_block {
            let mut lines = vec![plain(paragraph)];
            while paragraphs.peek().is_some_and(|next| {
                next.style.code_block
                    && quote(&next.style) == quote(style)
                    && next.style.indent == style.indent
            }) {
                lines.push(plain(paragraphs.next().unwrap()));
            }
            let longest = lines
                .iter()
                .map(|line| backticks(line))
                .max()
                .unwrap_or_default();
            let fence = "`".repeat((longest + 1).max(3));
            let indent = "    ".repeat(style.indent.into());
            let _ = writeln!(output, "{prefix}{indent}{fence}");
            for line in lines {
                let _ = writeln!(output, "{prefix}{indent}{line}");
            }
            let _ = write!(output, "{prefix}{indent}{fence}");
            continue;
        }
        output.push_str(&prefix);
        if style.heading > 0 {
            output.push_str(&"    ".repeat(style.indent.into()));
            output.push_str(&"#".repeat(style.heading.into()));
            output.push(' ');
        } else if in_list {
            let level = usize::from(style.indent);
            numbers.resize(level + 1, 0);
            output.push_str(&"    ".repeat(level));
            match style.list {
                ListKind::Numbers => {
                    numbers[level] += 1;
                    let _ = write!(output, "{}. ", numbers[level]);
                }
                ListKind::Tasks => {
                    numbers[level] = 0;
                    output.push_str(if style.checked { "- [x] " } else { "- [ ] " });
                }
                ListKind::Bullets => {
                    numbers[level] = 0;
                    output.push_str("- ");
                }
                ListKind::None => unreachable!(),
            }
        } else {
            output.push_str(&"    ".repeat(style.indent.into()));
        }
        let mut body = inline(&paragraph.runs);
        if style.heading > 0 {
            let end = body.trim_end_matches('#').len();
            let before = &body[..end];
            if end < body.len() && (end - before.trim_end_matches('\\').len()).is_multiple_of(2) {
                body.insert(end, '\\');
            }
        }
        output.push_str(&body);
    }
    output
}

fn quote(style: &ParagraphStyle) -> u8 {
    if style.quote {
        style.quote_depth.max(1)
    } else {
        0
    }
}

fn plain(paragraph: &Paragraph) -> String {
    paragraph.runs.iter().map(|run| run.text.as_str()).collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark<'a> {
    Link(&'a str),
    Bold,
    Italic,
    Strike,
    Underline,
}

fn marks(attributes: &Attributes) -> impl Iterator<Item = Mark<'_>> + Clone {
    [
        valid_url(&attributes.link)
            .filter(|url| !url.is_empty())
            .map(Mark::Link),
        attributes.bold().then_some(Mark::Bold),
        attributes.italic.then_some(Mark::Italic),
        attributes.strikethrough.then_some(Mark::Strike),
        attributes.underline.then_some(Mark::Underline),
    ]
    .into_iter()
    .flatten()
}

impl Mark<'_> {
    fn open(self, html: bool) -> &'static str {
        match (self, html) {
            (Self::Link(_), _) => "[",
            (Self::Bold, false) => "**",
            (Self::Italic, false) => "*",
            (Self::Strike, false) => "~~",
            (Self::Bold, true) => "<strong>",
            (Self::Italic, true) => "<em>",
            (Self::Strike, true) => "<del>",
            (Self::Underline, _) => "<u>",
        }
    }

    fn close(self, output: &mut String, html: bool) {
        match (self, html) {
            (Self::Link(url), _) => {
                output.push_str("](");
                write_destination(output, url);
                output.push(')');
            }
            (Self::Bold, true) => output.push_str("</strong>"),
            (Self::Italic, true) => output.push_str("</em>"),
            (Self::Strike, true) => output.push_str("</del>"),
            (Self::Underline, _) => output.push_str("</u>"),
            _ => output.push_str(self.open(false)),
        }
    }
}

fn inline(runs: &[Run]) -> String {
    let markdown = render(runs, false);
    if runs.iter().any(|run| {
        run.attributes.bold()
            || run.attributes.italic
            || run.attributes.strikethrough
            || run.attributes.code
    }) && !reads_as(&markdown, runs)
    {
        return render(runs, true);
    }
    markdown
}

fn render(runs: &[Run], html: bool) -> String {
    let mut output = String::new();
    let mut open: Vec<Mark<'_>> = Vec::new();
    let mut whitespace = String::new();
    for run in runs {
        let attributes = &run.attributes;
        if let Some(image) = &attributes.attachment {
            for mark in open.drain(..).rev() {
                mark.close(&mut output, html);
            }
            output.push_str(&whitespace);
            whitespace.clear();
            let url = valid_url(&image.url).unwrap_or_default();
            output.push_str("![");
            write_escaped(&mut output, &image.name);
            output.push_str("](");
            write_destination(&mut output, url);
            output.push(')');
            continue;
        }

        let body = if attributes.code {
            &run.text
        } else {
            run.text.trim()
        };
        if body.is_empty() {
            whitespace.push_str(&run.text);
            continue;
        }
        let leading = if attributes.code {
            0
        } else {
            run.text.len() - run.text.trim_start().len()
        };
        whitespace.push_str(&run.text[..leading]);
        let wanted = marks(attributes);
        let common = open
            .iter()
            .copied()
            .zip(wanted.clone())
            .take_while(|(a, b)| a == b)
            .count();
        for mark in open.drain(common..).rev() {
            mark.close(&mut output, html);
        }
        let first = output.is_empty();
        if first {
            output.push_str(&whitespace.replace(' ', "&#32;").replace('\t', "&#9;"));
        } else {
            output.push_str(&whitespace);
        }
        whitespace.clear();
        for mark in wanted.skip(common) {
            output.push_str(mark.open(html));
            open.push(mark);
        }
        if attributes.code {
            if html {
                output.push_str("<code>");
                write_escaped(&mut output, body);
                output.push_str("</code>");
            } else {
                code_span(&mut output, body);
            }
        } else {
            let start = output.len();
            write_escaped(&mut output, body);
            if first {
                escape_block_start(&mut output, start);
            }
        }
        whitespace.push_str(&run.text[leading + body.len()..]);
    }
    for mark in open.into_iter().rev() {
        mark.close(&mut output, html);
    }
    output.push_str(&whitespace);
    output
}

fn reads_as(markdown: &str, runs: &[Run]) -> bool {
    let parsed = Text::from_markdown(markdown);
    let mut paragraphs = parsed.paragraphs();
    let Some(paragraph) = paragraphs.next() else {
        return false;
    };
    paragraphs.next().is_none() && normalized(&paragraph.runs).eq(normalized(runs))
}

fn normalized(runs: &[Run]) -> impl Iterator<Item = (char, bool, bool, bool, bool, bool, &str)> {
    // Spaces outside code may be emitted outside a delimiter so it can flank a word.
    let last = runs
        .iter()
        .rposition(|run| run.attributes.code || !run.text.trim().is_empty());
    runs.iter().enumerate().flat_map(move |(index, run)| {
        let a = &run.attributes;
        let text = if index == last.unwrap_or(0) && !a.code {
            run.text.trim_end_matches([' ', '\t'])
        } else if last.is_some_and(|last| index <= last) {
            &run.text
        } else {
            ""
        };
        // Like MyGO's mark scanner, resolve the run's marks once.
        let (bold, italic, strike, underline, code) =
            (a.bold(), a.italic, a.strikethrough, a.underline, a.code);
        let link = valid_url(&a.link).unwrap_or_default();
        let attachment = a.attachment.is_some();
        text.chars().map(move |c| {
            if (!code && c.is_whitespace()) || attachment {
                (c, false, false, false, false, false, "")
            } else {
                (c, bold, italic, strike, underline, code, link)
            }
        })
    })
}

fn backticks(text: &str) -> usize {
    text.as_bytes()
        .split(|&byte| byte != b'`')
        .map(<[u8]>::len)
        .max()
        .unwrap_or_default()
}

fn code_span(output: &mut String, text: &str) {
    let fence = "`".repeat(backticks(text) + 1);
    let padding = if text.starts_with('`')
        || text.ends_with('`')
        || (text.starts_with(' ') && text.ends_with(' ') && !text.trim_matches(' ').is_empty())
    {
        " "
    } else {
        ""
    };
    let _ = write!(output, "{fence}{padding}{text}{padding}{fence}");
}

fn write_escaped(output: &mut String, text: &str) {
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '\\' | '*' | '_' | '`' | '[' | ']' | '<' | '~' | '!')
            || (c == '&'
                && chars
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphabetic() || *c == '#'))
        {
            output.push('\\');
        }
        output.push(c);
    }
}

fn escape_block_start(output: &mut String, start: usize) {
    let text = &output[start..];
    if text.starts_with(['#', '>', '-', '+', '=']) {
        output.insert(start, '\\');
        return;
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && matches!(text.as_bytes().get(digits), Some(b'.' | b')')) {
        output.insert(start + digits, '\\');
    }
}

fn write_destination(output: &mut String, url: &str) {
    let delimited = url.contains([' ', '(', ')']);
    if delimited {
        output.push('<');
    }
    for c in url.chars() {
        match c {
            '\\' => output.push_str("%5C"),
            '<' => output.push_str("%3C"),
            '>' => output.push_str("%3E"),
            '\r' => output.push_str("%0D"),
            '\n' => output.push_str("%0A"),
            '\t' => output.push_str("%09"),
            '&' => output.push_str("&amp;"),
            _ => output.push(c),
        }
    }
    if delimited {
        output.push('>');
    }
}
