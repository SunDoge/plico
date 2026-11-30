// Source offsets and boundary repair follow MyGO ui/markdown/copy.go.
// See crates/plico/third_party/README.md.
use super::{Block, BlockKind, footnotes, options, parse};
use plico::{ClipboardContent, SelectedText, SelectionCopyMode, document_link};
use pulldown_cmark::{CodeBlockKind, Event, LinkType, Parser, Tag, TagEnd, html};
use std::{collections::BTreeMap, ops::Range};

const MARKDOWN: &str = "text/markdown";

pub(super) fn payload(
    source: &str,
    parts: &[SelectedText<'_>],
    mode: SelectionCopyMode,
) -> Option<ClipboardContent> {
    let (markdown, plain) = if parts.is_empty() {
        (mode == SelectionCopyMode::Source && !source.is_empty())
            .then(|| (source.to_owned(), String::new()))?
    } else {
        selected(source, parts)?
    };
    let (text, html) = match mode {
        SelectionCopyMode::Source => (markdown.clone(), None),
        SelectionCopyMode::Display => (plain, Some(clipboard_html(&markdown))),
    };
    Some(ClipboardContent {
        text: Some(text),
        html,
        formats: BTreeMap::from([(MARKDOWN.to_owned(), markdown.into_bytes())]),
        ..Default::default()
    })
}

#[derive(Default)]
struct Offsets {
    atoms: Vec<Atom>,
    spans: Vec<Span>,
    references: Vec<(Range<usize>, String)>,
    code_info: Option<String>,
    autolinks: Vec<Autolink>,
    notes: Vec<(Range<usize>, String)>,
}

struct Atom {
    shown: Range<usize>,
    raw: Range<usize>,
    // Content range can exclude an escape, code fence or code padding.
    body: Range<usize>,
    code: bool,
}

struct Autolink {
    raw: Range<usize>,
    shown: Range<usize>,
    url: String,
}

struct Span {
    raw: Range<usize>,
    open: String,
    close: String,
    flanking: bool,
    reference_tail: Option<(Range<usize>, String)>,
}

#[derive(Clone, Copy)]
struct Cell<'a> {
    table: usize,
    row: &'a super::TableRow,
    row_index: usize,
    column: usize,
    columns: usize,
}

#[derive(Clone, Copy)]
struct Fragment<'a> {
    block: &'a Block,
    cell: Option<Cell<'a>>,
    group: usize,
    note: Option<usize>,
    prefix: usize,
}

impl Cell<'_> {
    fn row_start(self) -> bool {
        self.row.cells[..self.column]
            .iter()
            .all(|cell| cell.text.is_empty())
    }

    fn row_end(self) -> bool {
        self.row.cells[self.column + 1..]
            .iter()
            .all(|cell| cell.text.is_empty())
    }
}

fn text_nodes(blocks: &[Block]) -> Vec<Fragment<'_>> {
    let mut nodes = Vec::new();
    for block in blocks {
        collect_nodes(
            block,
            block.source.start,
            block.source.start,
            None,
            &mut nodes,
        );
    }
    for note in footnotes::definitions(blocks) {
        for (index, child) in note.children.iter().enumerate() {
            let prefix = if index == 0 {
                note.source.start
            } else {
                child.source.start
            };
            collect_nodes(
                child,
                note.source.start,
                prefix,
                Some(note.source.start),
                &mut nodes,
            );
        }
    }
    nodes
}

fn collect_nodes<'a>(
    block: &'a Block,
    group: usize,
    prefix: usize,
    note: Option<usize>,
    nodes: &mut Vec<Fragment<'a>>,
) {
    if block.kind == BlockKind::Footnote {
        return;
    }
    if let Some(table) = &block.table {
        for (row_index, row) in table.rows.iter().enumerate() {
            nodes.extend(
                row.cells
                    .iter()
                    .enumerate()
                    .filter(|(_, cell)| !cell.text.is_empty())
                    .map(|(column, cell)| Fragment {
                        block: cell,
                        group,
                        prefix,
                        note,
                        cell: Some(Cell {
                            table: block.source.start,
                            row,
                            row_index,
                            column,
                            columns: table.alignments.len(),
                        }),
                    }),
            );
        }
    } else if !block.children.is_empty() {
        for (index, child) in block.children.iter().enumerate() {
            let prefix = if index == 0 {
                prefix
            } else {
                child.source.start
            };
            collect_nodes(child, group, prefix, note, nodes);
        }
    } else if !block.text.is_empty() {
        nodes.push(Fragment {
            block,
            cell: None,
            group,
            prefix,
            note,
        });
    }
}

fn quote_prefix(source: &str, offset: usize) -> usize {
    let line = source[..offset]
        .rfind(['\r', '\n'])
        .map_or(0, |line| line + 1);
    let prefix = &source[line..offset];
    if prefix.contains('>') && prefix.bytes().all(|b| matches!(b, b'>' | b' ' | b'\t')) {
        line
    } else {
        offset
    }
}

fn plain_separator(out: &mut String, previous: Fragment<'_>, next: Fragment<'_>) {
    match (previous.cell, next.cell) {
        (Some(a), Some(b)) if a.table == b.table && a.row_index == b.row_index => {
            out.push_str(&"\t".repeat(b.column.saturating_sub(a.column)));
        }
        (Some(a), Some(b)) if a.table == b.table => {
            out.push_str(&"\t".repeat(a.columns.saturating_sub(a.column + 1)));
            for _ in a.row_index + 1..b.row_index {
                out.push('\n');
                out.push_str(&"\t".repeat(a.columns.saturating_sub(1)));
            }
            out.push('\n');
            out.push_str(&"\t".repeat(b.column));
        }
        _ if previous.group == next.group => out.push('\n'),
        _ => out.push_str("\n\n"),
    }
}

fn selected(source: &str, parts: &[SelectedText<'_>]) -> Option<(String, String)> {
    let mut offsets = BTreeMap::<usize, Offsets>::new();
    let blocks = parse(source, 0, |block, event, raw, before| {
        offsets
            .entry(block.source.start)
            .or_default()
            .observe(source, block, event, raw, before);
    });
    let fragments = text_nodes(&blocks);
    let selected = parts
        .iter()
        .map(|part| {
            let node = *fragments.get(part.index)?;
            (part.text == node.block.text
                && !part.range.is_empty()
                && part.text.get(part.range.clone()).is_some())
            .then_some((node, part.range.clone()))
        })
        .collect::<Option<Vec<_>>>()?;
    let mut plain = String::new();
    for (index, (node, range)) in selected.iter().enumerate() {
        if index > 0 {
            plain_separator(&mut plain, selected[index - 1].0, *node);
        }
        plain.push_str(&node.block.text[range.clone()]);
    }
    let notes = footnotes::definitions(&blocks);
    let source_notes = footnotes::all_definitions(&blocks);
    let mut markdown = Vec::new();
    let mut named = std::collections::HashSet::new();
    let mut supplied = std::collections::HashSet::new();
    for section in selected.chunk_by(|a, b| a.0.note == b.0.note) {
        for (fragment, range) in section {
            if let Some(offset) = offsets.get(&fragment.block.source.start) {
                for (shown, key) in &offset.notes {
                    if shown.start < range.end && range.start < shown.end {
                        named.insert(key.as_str());
                    }
                }
            }
        }
        let (chunk, raw) = source_chunk(source, section, &offsets, &source_notes)?;
        if let Some(start) = section[0].0.note
            && let Some(note) = notes.iter().find(|note| note.source.start == start)
            && raw.start <= note.source.start
        {
            supplied.insert(note.footnote_label.as_deref()?);
        }
        if !chunk.is_empty() {
            markdown.push(chunk);
        }
    }
    for note in notes {
        let key = note.footnote_label.as_deref()?;
        if named.contains(key) && !supplied.contains(key) {
            markdown.push(
                source[note.source.clone()]
                    .trim_end_matches(['\r', '\n'])
                    .to_owned(),
            );
        }
    }
    Some((markdown.join("\n\n"), plain))
}

fn source_chunk(
    source: &str,
    selected: &[(Fragment<'_>, Range<usize>)],
    offsets: &BTreeMap<usize, Offsets>,
    notes: &[&Block],
) -> Option<(String, Range<usize>)> {
    let (first_node, first_range) = selected.first()?;
    let (last_node, last_range) = selected.last()?;
    let first = first_node.block;
    let last = last_node.block;
    let first_offsets = offsets.get(&first.source.start)?;
    let last_offsets = offsets.get(&last.source.start)?;
    let mut start = if first_range.start == 0 {
        match first_node.cell {
            Some(cell) if selected.len() > 1 && cell.row_start() => {
                let row_start = if cell.row_index == 0 {
                    cell.row.source.start.min(first_node.prefix)
                } else {
                    cell.row.source.start
                };
                quote_prefix(source, row_start)
            }
            Some(_) => first.source.end - source[first.source.clone()].trim_start().len(),
            None => quote_prefix(source, first_node.prefix),
        }
    } else {
        first_offsets.boundary(source, &first.text, first_range.start, false)?
    };
    let mut end = if last_range.end == last.text.len() {
        match last_node.cell {
            Some(cell) if selected.len() > 1 && cell.row_end() => cell.row.source.end,
            Some(_) => last.source.start + source[last.source.clone()].trim_end().len(),
            None => last.source.end,
        }
    } else {
        last_offsets.boundary(source, &last.text, last_range.end, true)?
    };

    let mut code_prefix = String::new();
    let mut code_suffix = String::new();
    let starts_in_code = first.kind == BlockKind::Code
        && (first_range.start != 0
            || (first.source == last.source && last_range.end < last.text.len()));
    let ends_in_code = last.kind == BlockKind::Code
        && (last_range.end != last.text.len()
            || (first.source == last.source && first_range.start > 0));
    if starts_in_code {
        let last_byte = if first.source == last.source {
            last_range.end
        } else {
            first.text.len()
        };
        code_prefix = fenced(
            &first.text[first_range.start..last_byte],
            first_offsets.code_info.as_deref(),
        );
        start = first.source.end;
    }
    if ends_in_code {
        if first.source == last.source {
            return Some((code_prefix, first.source.clone()));
        }
        code_suffix = fenced(
            &last.text[..last_range.end],
            last_offsets.code_info.as_deref(),
        );
        end = last.source.start;
    }

    let mut clipped = Vec::new();
    if !starts_in_code {
        first_offsets.clipped_atoms(source, first, first_range, &mut clipped);
    }
    if first.source != last.source && !ends_in_code {
        last_offsets.clipped_atoms(source, last, last_range, &mut clipped);
    }
    if let Some((first, _)) = clipped.first() {
        start = start.min(first.start);
    }
    if let Some((last, _)) = clipped.last() {
        end = end.max(last.end);
    }
    for span in &first_offsets.spans {
        if span.raw.start < start
            && start < span.raw.end
            && span.raw.end <= end
            && let Some(rewrite) = &span.reference_tail
        {
            clipped.push(rewrite.clone());
        }
    }
    if first_node.note.is_none() {
        clipped.extend(
            notes
                .iter()
                .filter(|note| start <= note.source.start && note.source.end <= end)
                .map(|note| (note.source.clone(), String::new())),
        );
    }
    clipped.sort_unstable_by_key(|(range, _)| range.start);
    let mut body = String::new();
    let mut cursor = start;
    for (raw, replacement) in clipped {
        body.push_str(source.get(cursor..raw.start)?);
        body.push_str(&replacement);
        cursor = raw.end;
    }
    body.push_str(source.get(cursor..end)?);
    let mut openings = first_offsets
        .spans
        .iter()
        .filter(|span| span.raw.start < start && start < span.raw.end && end > span.raw.start);
    let mut closings = last_offsets
        .spans
        .iter()
        .rev()
        .filter(|span| span.raw.start < end && end < span.raw.end && start < span.raw.end);
    let prefix: String = openings.clone().map(|span| span.open.as_str()).collect();
    let suffix: String = closings.clone().map(|span| span.close.as_str()).collect();
    let markdown = rewrap(
        &body,
        &prefix,
        &suffix,
        openings.next_back().is_some_and(|span| span.flanking),
        closings.next().is_some_and(|span| span.flanking),
    );
    let mut markdown = [code_prefix.as_str(), &markdown, code_suffix.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_matches(['\r', '\n']))
        .collect::<Vec<_>>()
        .join("\n\n");

    supply_references(source, start..end, offsets, &mut markdown);
    Some((markdown, start..end))
}

impl Offsets {
    fn observe(
        &mut self,
        source: &str,
        block: &Block,
        event: &Event<'_>,
        mut raw: Range<usize>,
        before: usize,
    ) {
        match event {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                self.code_info = Some(info.to_string());
            }
            Event::Start(Tag::Strong | Tag::Emphasis | Tag::Strikethrough) => {
                let delimiter = match event {
                    Event::Start(Tag::Emphasis) => 1,
                    Event::Start(Tag::Strikethrough) if !source[raw.clone()].starts_with("~~") => 1,
                    _ => 2,
                };
                let open = source[raw.start..raw.start + delimiter].to_owned();
                let close = source[raw.end - delimiter..raw.end].to_owned();
                self.spans.push(Span {
                    raw,
                    open,
                    close,
                    flanking: true,
                    reference_tail: None,
                });
                return;
            }
            Event::Start(
                Tag::Link {
                    link_type,
                    id,
                    dest_url,
                    ..
                }
                | Tag::Image {
                    link_type,
                    id,
                    dest_url,
                    ..
                },
            ) => {
                if matches!(link_type, LinkType::Autolink | LinkType::Email) {
                    let shown = before..before + raw.len().saturating_sub(2);
                    self.autolinks.push(Autolink {
                        raw,
                        shown,
                        url: dest_url.to_string(),
                    });
                    return;
                }
                if matches!(
                    link_type,
                    LinkType::Reference | LinkType::Collapsed | LinkType::Shortcut
                ) {
                    self.references.push((raw.clone(), id.to_string()));
                }
                let open = if matches!(event, Event::Start(Tag::Image { .. })) {
                    "!["
                } else {
                    "["
                };
                let (close, reference_tail) = match link_type {
                    LinkType::Collapsed | LinkType::Shortcut => {
                        let label = format!("[{id}]");
                        let tail = if *link_type == LinkType::Collapsed {
                            raw.end - 2..raw.end
                        } else {
                            raw.end..raw.end
                        };
                        (format!("]{label}"), Some((tail, label)))
                    }
                    _ => (link_close(&source[raw.clone()], open.len()), None),
                };
                self.spans.push(Span {
                    raw,
                    open: open.to_owned(),
                    close,
                    flanking: false,
                    reference_tail,
                });
                return;
            }
            _ => {}
        }
        if before == block.text.len() {
            return;
        }
        let shown = before..block.text.len();
        if let Event::FootnoteReference(label) = event {
            self.notes.push((shown.clone(), footnotes::key(label)));
        }

        let body = raw.clone();
        if matches!(event, Event::Text(_))
            && source[..raw.start]
                .bytes()
                .rev()
                .take_while(|c| *c == b'\\')
                .count()
                % 2
                != 0
        {
            // OffsetIter places an escaped literal after its escaping slash.
            raw.start -= 1;
        }
        self.atoms.push(Atom {
            shown,
            raw,
            body,
            code: matches!(event, Event::Code(_)),
        });
    }

    fn boundary(&self, source: &str, display: &str, position: usize, end: bool) -> Option<usize> {
        let atom = self.atoms.iter().find(|atom| {
            if end {
                atom.shown.start < position && position <= atom.shown.end
            } else {
                atom.shown.start <= position && position < atom.shown.end
            }
        })?;
        let raw = &source[atom.body.clone()];
        let displayed = &display[atom.shown.clone()];
        let offset = position - atom.shown.start;
        if offset == 0 {
            return Some(atom.raw.start);
        }
        if offset == displayed.len() {
            return Some(atom.raw.end);
        }
        if raw == displayed {
            return Some(atom.body.start + offset);
        }
        Some(if end { atom.raw.end } else { atom.raw.start })
    }
    fn clipped_atoms(
        &self,
        source: &str,
        block: &Block,
        selection: &Range<usize>,
        output: &mut Vec<(Range<usize>, String)>,
    ) {
        for atom in self.atoms.iter().filter(|atom| atom.code) {
            let clipped = atom.shown.start.max(selection.start)..atom.shown.end.min(selection.end);
            if !clipped.is_empty() && clipped != atom.shown {
                let original_fence = source[atom.raw.clone()]
                    .bytes()
                    .take_while(|byte| *byte == b'`')
                    .count();
                output.push((
                    atom.raw.clone(),
                    inline_code(&block.text[clipped], original_fence),
                ));
            }
        }
        for link in &self.autolinks {
            let clipped = link.shown.start.max(selection.start)..link.shown.end.min(selection.end);
            if !clipped.is_empty()
                && clipped != link.shown
                && let Some(label) = block.text.get(clipped)
            {
                let mut caption = String::new();
                for c in label.chars() {
                    if c.is_ascii_punctuation() {
                        caption.push('\\');
                    }
                    caption.push(c);
                }
                let url = link
                    .url
                    .replace('\\', "%5C")
                    .replace('<', "%3C")
                    .replace('>', "%3E")
                    .replace('&', "&amp;");
                output.push((link.raw.clone(), format!("[{caption}](<{url}>)")));
            }
        }
        output.sort_unstable_by_key(|(range, _)| range.start);
    }
}

fn link_close(raw: &str, opening: usize) -> String {
    let mut depth = 0;
    let mut chars = raw[opening..].char_indices();
    while let Some((index, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '[' => depth += 1,
            ']' if depth == 0 => return raw[opening + index..].to_owned(),
            ']' => depth -= 1,
            _ => {}
        }
    }
    "]".into()
}

fn inline_code(body: &str, original_fence: usize) -> String {
    let longest = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(original_fence.max(longest + 1));
    let pad = body.starts_with('`')
        || body.ends_with('`')
        || (body.starts_with(' ') && body.ends_with(' ') && !body.trim_matches(' ').is_empty());
    let pad = if pad { " " } else { "" };
    format!("{fence}{pad}{body}{pad}{fence}")
}

fn fenced(body: &str, info: Option<&str>) -> String {
    let fence = if info.is_some_and(|info| info.contains('`')) {
        '~'
    } else {
        '`'
    };
    let count = body.split(|c| c != fence).map(str::len).max().unwrap_or(0);
    let fence = fence.to_string().repeat((count + 1).max(3));
    let newline = if body.ends_with('\n') { "" } else { "\n" };
    format!(
        "{fence}{}\n{body}{newline}{fence}",
        info.unwrap_or_default()
    )
}

fn rewrap(body: &str, prefix: &str, suffix: &str, leading: bool, trailing: bool) -> String {
    let lead = if leading {
        body.len() - body.trim_start().len()
    } else {
        0
    };
    let tail = if trailing {
        body.trim_end().len()
    } else {
        body.len()
    };
    if tail <= lead {
        return body.to_owned();
    }
    format!(
        "{}{prefix}{}{suffix}{}",
        &body[..lead],
        &body[lead..tail],
        &body[tail..]
    )
}

fn supply_references(
    source: &str,
    range: Range<usize>,
    offsets: &BTreeMap<usize, Offsets>,
    markdown: &mut String,
) {
    let ids = offsets
        .values()
        .flat_map(|offset| &offset.references)
        .filter(|(raw, _)| range.start < raw.end && raw.start < range.end)
        .map(|(_, id)| id);
    let mut ids = ids.peekable();
    if ids.peek().is_none() {
        return;
    }
    let parser = Parser::new_ext(source, options());
    let definitions = parser.reference_definitions();
    let spans: std::collections::BTreeSet<_> = ids
        .filter_map(|id| definitions.get(id))
        .map(|def| (def.span.start, def.span.end))
        .filter(|&(start, end)| start < range.start || end > range.end)
        .collect();
    for (start, end) in spans {
        markdown.push_str("\n\n");
        markdown.push_str(source[start..end].trim_end_matches(['\r', '\n']));
    }
}

fn clipboard_html(markdown: &str) -> String {
    let mut output = String::from("<meta charset=\"utf-8\">");
    let alerts: BTreeMap<_, _> = if markdown.contains("[!") {
        parse(markdown, 0, |_, _, _, _| {})
            .into_iter()
            .filter_map(|block| {
                block
                    .alert
                    .filter(|alert| !alert.marker_only)
                    .map(|alert| (block.source.start, alert))
            })
            .collect()
    } else {
        BTreeMap::new()
    };
    let mut active = None;
    let events = Parser::new_ext(markdown, options()).into_offset_iter().filter_map(|(event, range)| {
        match event {
            Event::Start(Tag::BlockQuote(_)) if alerts.contains_key(&range.start) => {
                let alert = alerts[&range.start];
                active = Some((range.start, alert.marker_end));
                Some(Event::Html(format!(
                    "<div class=\"markdown-alert markdown-alert-{}\">\n<p class=\"markdown-alert-title\">{}</p>\n",
                    alert.kind.class(), alert.kind.title(),
                ).into()))
            }
            Event::End(TagEnd::BlockQuote(_)) if active.is_some_and(|(start, _)| start == range.start) => {
                active = None;
                Some(Event::Html("</div>\n".into()))
            }
            _ if active.is_some_and(|(_, cutoff)| range.start < cutoff && range.end <= cutoff) => None,
            Event::Html(text) | Event::InlineHtml(text) => Some(Event::Text(text)),
            Event::Start(mut tag) => {
                if let Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } = &mut tag
                    && document_link(dest_url).is_none()
                {
                    *dest_url = "".into();
                }
                Some(Event::Start(tag))
            }
            other => Some(other),
        }
    });
    html::push_html(&mut output, events);
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selections<'a>(blocks: &'a [Block], terms: &[(usize, &str)]) -> Vec<SelectedText<'a>> {
        terms
            .iter()
            .map(|&(index, term)| {
                let fragments = text_nodes(blocks);
                let text = fragments[index].block.text.as_str();
                let start = text
                    .find(term)
                    .unwrap_or_else(|| panic!("{term:?} absent from {text:?}"));
                SelectedText {
                    index,
                    text,
                    range: start..start + term.len(),
                }
            })
            .collect()
    }

    #[test]
    fn cut_delimiters_preserve_nested_marks_links_code_and_whitespace() {
        for (source, term, expected) in [
            ("Some **bold text** here", "bold ", "**bold** "),
            ("Some **bold text** here", " text", " **text**"),
            ("Some *a **b c** d* here", "b ", "***b*** "),
            ("Some ~~old text~~ here", "old ", "~~old~~ "),
            ("Some [the guide](u) here", "the ", "[the ](u)"),
            ("x `hello world` y", "world", "`world`"),
            ("x `` a ` b `` y", "a `", "`` a ` ``"),
            ("x `a b` y", "a ", "`a `"),
            ("foo *bar* baz", "foo ", "foo "),
            ("Tom &amp; Jerry *ran* home", "Jerry", "Jerry"),
            ("Tom &amp; Jerry *ran* home", "&", "&amp;"),
            ("1\\. first thing *here*", ".", "\\."),
            ("**甲乙丙**", "乙", "**乙**"),
        ] {
            let blocks = parse(source, 0, |_, _, _, _| {});
            let parts = selections(&blocks, &[(0, term)]);
            assert_eq!(selected(source, &parts).unwrap().0, expected, "{source:?}");
        }
    }

    #[test]
    fn cross_block_source_includes_full_structure_and_missing_reference_definitions() {
        let source = "## 标题\r\n\r\nFirst **bold** and [链接][docs].\r\n\r\n---\r\n\r\n```rust\r\nlet x = 2;\r\nlet y = 3;\r\n```\r\n\r\n[docs]: /guide";
        let blocks = parse(source, 0, |_, _, _, _| {});
        let parts = selections(&blocks, &[(1, "bold and 链接."), (2, "let x = 2;")]);
        let data = payload(source, &parts, SelectionCopyMode::Display).unwrap();
        assert_eq!(data.text.as_deref(), Some("bold and 链接.\n\nlet x = 2;"));
        let markdown = std::str::from_utf8(&data.formats[MARKDOWN]).unwrap();
        assert!(
            markdown.starts_with("**bold** and [链接][docs]."),
            "{markdown:?}"
        );
        assert!(markdown.contains("---"), "{markdown:?}");
        assert!(
            markdown.contains("```rust\nlet x = 2;\n```"),
            "{markdown:?}"
        );
        assert!(markdown.ends_with("[docs]: /guide"), "{markdown:?}");
        let html = data.html.unwrap();
        assert!(html.contains("<strong>bold</strong>"), "{html}");
        assert!(html.contains("<a href=\"/guide\">链接</a>"), "{html}");
        assert!(
            html.contains("<pre><code class=\"language-rust\">let x = 2;"),
            "{html}"
        );
    }

    #[test]
    fn partial_reference_labels_keep_the_original_destination() {
        for (reference, term, expected) in [
            ("[guide words][]", "guide", "[guide][guide words]"),
            ("[guide words]", "words, then", "[words][guide words], then"),
            (
                "<https://guide.example/docs>",
                "docs, then",
                "[docs](<https://guide.example/docs>), then",
            ),
        ] {
            let source = format!("Read {reference}, then stop.\n\n[guide words]: /docs");
            let blocks = parse(&source, 0, |_, _, _, _| {});
            let parts = selections(&blocks, &[(0, term)]);
            let (markdown, text) = selected(&source, &parts).unwrap();
            assert_eq!(text, term);
            assert!(markdown.starts_with(expected), "{markdown:?}");
            assert!(clipboard_html(&markdown).contains("<a href="));
        }
    }

    #[test]
    fn copy_formats_keep_list_syntax_but_omit_rendered_markers_from_plain_text() {
        let source = "# Title\n\n- [x] one\n- **two**\n";
        let blocks = parse(source, 0, |_, _, _, _| {});
        let parts = selections(&blocks, &[(0, "Title"), (1, "one"), (2, "two")]);
        let content = payload(source, &parts, SelectionCopyMode::Display).unwrap();
        assert_eq!(content.text.as_deref(), Some("Title\n\none\ntwo"));
        assert_eq!(content.formats[MARKDOWN], source.trim_end().as_bytes());
        assert!(content.html.unwrap().contains("<strong>two</strong>"));
    }

    #[test]
    fn copy_as_source_uses_original_markdown_and_standard_copy_sanitizes_html() {
        let source = "[bad](javascript:alert(1)) with <img src=x onerror=alert(1)>";
        let blocks = parse(source, 0, |_, _, _, _| {});
        let parts = selections(&blocks, &[(0, &blocks[0].text)]);
        assert!(payload(source, &[], SelectionCopyMode::Display).is_none());
        let source_only = payload(source, &[], SelectionCopyMode::Source).unwrap();
        assert_eq!(source_only.text.as_deref(), Some(source));
        assert_eq!(source_only.formats[MARKDOWN], source.as_bytes());
        assert!(source_only.html.is_none());
        let html = payload(source, &parts, SelectionCopyMode::Display)
            .unwrap()
            .html
            .unwrap();
        assert!(!html.contains("javascript:"), "{html}");
        assert!(html.contains("&lt;img"), "{html}");
        assert!(!html.contains("<img"), "{html}");
    }
}
