// Adapted from MyGO ui/richtext/rtf.go. See crates/plico/third_party/README.md.
use super::{Attributes, ListKind, Paragraph, Run, Text, html::valid_url};
use plico::Align;
use std::{mem, rc::Rc};

impl Text {
    /// Import RTF paragraphs, alignment, lists, emphasis and hyperlinks.
    /// Fonts, sizes and colors use the destination editor's styling.
    /// Returns empty text for an invalid RTF envelope.
    pub fn from_rtf(bytes: &[u8]) -> Self {
        let mut input = trim_trailing_padding(bytes.trim_ascii_start());
        let Some(header) = input.strip_prefix(b"{\\rtf") else {
            return Self::default();
        };
        if !header.first().is_some_and(u8::is_ascii_digit) {
            return Self::default();
        }
        let mut reader = Reader::default();
        reader.groups.push(Group::default());
        input = &input[1..];
        if !reader.read(input) {
            return Self::default();
        }
        while reader.paragraphs.len() > 1
            && reader
                .paragraphs
                .last()
                .is_some_and(|paragraph| paragraph.runs.is_empty())
        {
            reader.paragraphs.pop();
        }
        Self::from_paragraphs(reader.paragraphs)
    }
}

fn trim_trailing_padding(mut bytes: &[u8]) -> &[u8] {
    while bytes
        .last()
        .is_some_and(|byte| *byte == 0 || byte.is_ascii_whitespace())
    {
        bytes = &bytes[..bytes.len() - 1];
    }
    bytes
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Destination {
    #[default]
    Body,
    Ignored,
    Instruction,
    Result,
    ListMarker,
}

#[derive(Clone)]
struct Group {
    style: InlineStyle,
    align: Align,
    has_list: bool,
    indent: u8,
    destination: Destination,
    link: Rc<str>,
    hidden: bool,
    starred: bool,
    fallback: usize,
}

impl Default for Group {
    fn default() -> Self {
        Self {
            style: InlineStyle::default(),
            align: Align::Start,
            has_list: false,
            indent: 0,
            destination: Destination::Body,
            link: Rc::from(""),
            hidden: false,
            starred: false,
            fallback: 1,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct InlineStyle {
    weight: u16,
    italic: bool,
    underline: bool,
    strikethrough: bool,
}

#[derive(Default)]
struct Reader {
    group: Group,
    groups: Vec<Group>,
    paragraphs: Vec<Paragraph>,
    paragraph: Paragraph,
    instruction: String,
    marker: Option<String>,
    surrogate: Option<u16>,
    last_style: InlineStyle,
}

impl Reader {
    fn read(&mut self, mut input: &[u8]) -> bool {
        while let Some((&byte, tail)) = input.split_first() {
            input = tail;
            match byte {
                b'{' => {
                    self.flush_surrogate();
                    self.groups.push(self.group.clone());
                }
                b'}' => {
                    self.flush_surrogate();
                    let Some(parent) = self.groups.pop() else {
                        return false;
                    };
                    if self.groups.is_empty() {
                        self.end_paragraph(false);
                        return trim_trailing_padding(input).is_empty();
                    }
                    let finished_instruction = self.group.destination == Destination::Instruction
                        && parent.destination != Destination::Instruction;
                    self.group = parent;
                    if finished_instruction {
                        let instruction = mem::take(&mut self.instruction);
                        let url = hyperlink(&instruction);
                        self.group.link = Rc::from(valid_url(&url).unwrap_or(""));
                    }
                }
                b'\\' => {
                    let Some((&escape, rest)) = input.split_first() else {
                        return false;
                    };
                    input = rest;
                    match escape {
                        b'\'' => {
                            let [high, low, rest @ ..] = input else {
                                return false;
                            };
                            input = rest;
                            if let Some(byte) = hex(*high).zip(hex(*low)).map(|(a, b)| a * 16 + b) {
                                self.emit(cp1252(byte));
                            }
                        }
                        b'*' => self.group.starred = true,
                        b'\\' | b'{' | b'}' => self.emit(char::from(escape)),
                        b'~' => self.emit('\u{a0}'),
                        b'_' => self.emit('\u{2011}'),
                        b'\r' | b'\n' => self.control(b"par", None),
                        letter if letter.is_ascii_alphabetic() => {
                            let (word, number) = control_word(&mut input, tail);
                            if word == b"bin" {
                                let Some(size) =
                                    number.and_then(|value| usize::try_from(value).ok())
                                else {
                                    return false;
                                };
                                let Some(rest) = input.get(size..) else {
                                    return false;
                                };
                                input = rest;
                            }
                            self.control(word, number);
                            if word == b"u" {
                                skip_fallback(&mut input, self.group.fallback);
                            }
                        }
                        _ => {}
                    }
                }
                b'\r' | b'\n' => {}
                byte => self.emit(cp1252(byte)),
            }
        }
        false
    }

    fn control(&mut self, word: &[u8], value: Option<i32>) {
        if mem::take(&mut self.group.starred) && word != b"fldinst" {
            self.group.destination = Destination::Ignored;
        }
        if self.group.destination == Destination::Ignored {
            // Unicode fallback length is still scoped inside this group.
            if word == b"uc" {
                self.group.fallback = value.unwrap_or(1).max(0) as usize;
            }
            return;
        }
        let on = value != Some(0);
        match word {
            b"fonttbl"
            | b"colortbl"
            | b"stylesheet"
            | b"info"
            | b"pict"
            | b"header"
            | b"headerl"
            | b"headerr"
            | b"headerf"
            | b"footer"
            | b"footerl"
            | b"footerr"
            | b"footerf"
            | b"footnote"
            | b"listtable"
            | b"listoverridetable"
            | b"expandedcolortbl"
            | b"themedata"
            | b"colorschememapping"
            | b"latentstyles"
            | b"datastore"
            | b"xmlnstbl"
            | b"rsidtbl"
            | b"generator"
            | b"object"
            | b"shppict"
            | b"nonshppict" => self.group.destination = Destination::Ignored,
            b"field" => self.group.link = Rc::from(""),
            b"fldinst" => self.group.destination = Destination::Instruction,
            b"fldrslt" => self.group.destination = Destination::Result,
            b"listtext" | b"pntext" => {
                self.group.destination = Destination::ListMarker;
                self.marker.get_or_insert_with(String::new);
            }
            b"ls" => self.group.has_list = on,
            b"ilvl" => self.group.indent = value.unwrap_or(0).clamp(0, i32::from(u8::MAX)) as u8,
            b"par" | b"line" | b"sect" | b"page" | b"row" => {
                if matches!(
                    self.group.destination,
                    Destination::Body | Destination::Result
                ) && !self.group.hidden
                {
                    self.end_paragraph(true);
                }
            }
            b"pard" => {
                self.group.align = Align::Start;
                self.group.has_list = false;
                self.group.indent = 0;
            }
            b"ql" | b"qj" => self.group.align = Align::Start,
            b"qc" => self.group.align = Align::Center,
            b"qr" => self.group.align = Align::End,
            b"plain" => {
                self.group.style = InlineStyle::default();
                self.group.hidden = false;
            }
            b"b" => self.group.style.weight = if on { 700 } else { 0 },
            b"i" => self.group.style.italic = on,
            b"ul" | b"uld" | b"uldb" | b"ulw" | b"ulth" => self.group.style.underline = on,
            b"ulnone" => self.group.style.underline = false,
            b"strike" | b"striked" => self.group.style.strikethrough = on,
            b"v" => self.group.hidden = on,
            b"tab" | b"cell" => self.emit('\t'),
            b"emdash" => self.emit('—'),
            b"endash" => self.emit('–'),
            b"bullet" => self.emit('•'),
            b"lquote" => self.emit('‘'),
            b"rquote" => self.emit('’'),
            b"ldblquote" => self.emit('“'),
            b"rdblquote" => self.emit('”'),
            b"uc" => self.group.fallback = value.unwrap_or(1).max(0) as usize,
            b"u" => {
                if let Some(value) = value.filter(|&v| (-32768..=65535).contains(&v)) {
                    self.emit_utf16(value as u16);
                }
            }
            _ => {}
        }
    }

    fn emit_utf16(&mut self, unit: u16) {
        if let Some(high) = self.surrogate.take() {
            if (0xdc00..=0xdfff).contains(&unit) {
                let scalar =
                    0x10000 + ((u32::from(high) - 0xd800) << 10) + (u32::from(unit) - 0xdc00);
                self.push_char(char::from_u32(scalar).unwrap_or(char::REPLACEMENT_CHARACTER));
                return;
            }
            self.push_char(char::REPLACEMENT_CHARACTER);
        }
        if (0xd800..=0xdbff).contains(&unit) {
            self.surrogate = Some(unit);
        } else {
            self.push_char(char::from_u32(u32::from(unit)).unwrap_or(char::REPLACEMENT_CHARACTER));
        }
    }

    fn flush_surrogate(&mut self) {
        if self.surrogate.take().is_some() {
            self.push_char(char::REPLACEMENT_CHARACTER);
        }
    }

    fn emit(&mut self, ch: char) {
        self.flush_surrogate();
        self.push_char(ch);
    }

    fn push_char(&mut self, ch: char) {
        match self.group.destination {
            Destination::Ignored => return,
            Destination::Instruction => {
                self.instruction.push(ch);
                return;
            }
            Destination::ListMarker => {
                self.marker.get_or_insert_with(String::new).push(ch);
                return;
            }
            _ if self.group.hidden => return,
            _ => {}
        }
        let link = if self.group.destination == Destination::Result {
            &*self.group.link
        } else {
            ""
        };
        let style = self.group.style;
        if style == self.last_style
            && let Some(run) = self.paragraph.runs.last_mut()
            && run.attributes.link == link
        {
            run.text.push(ch);
            return;
        }
        self.last_style = style;
        let attributes = Attributes {
            weight: style.weight,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
            link: link.to_owned(),
            ..Attributes::default()
        };
        self.paragraph
            .runs
            .push(Run::new(ch.to_string(), attributes));
    }

    fn end_paragraph(&mut self, always: bool) {
        self.flush_surrogate();
        let marker = self.marker.take();
        if !always && self.paragraph.runs.is_empty() && marker.is_none() {
            return;
        }
        let mut paragraph = mem::take(&mut self.paragraph);
        paragraph.style.align = self.group.align;
        if self.group.has_list || marker.is_some() {
            let marker = marker.as_deref().unwrap_or("").trim();
            paragraph.style.list = if marker.as_bytes().first().is_some_and(u8::is_ascii_digit)
                || (marker.len() > 1 && marker.ends_with('.'))
            {
                ListKind::Numbers
            } else {
                ListKind::Bullets
            };
            paragraph.style.indent = self.group.indent;
        }
        self.paragraphs.push(paragraph);
    }
}

fn control_word<'a>(input: &mut &'a [u8], start: &'a [u8]) -> (&'a [u8], Option<i32>) {
    let word_end = start.iter().take_while(|b| b.is_ascii_alphabetic()).count();
    let rest = &start[word_end..];
    let digits = usize::from(rest.starts_with(b"-"));
    let end = digits
        + rest[digits..]
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
    let number = std::str::from_utf8(&rest[..end])
        .ok()
        .and_then(|s| s.parse().ok());
    let rest = &rest[end..];
    *input = rest.strip_prefix(b" ").unwrap_or(rest);
    (&start[..word_end], number)
}

fn skip_fallback(input: &mut &[u8], mut count: usize) {
    while count > 0 {
        *input = match *input {
            [] | [b'{' | b'}', ..] => return,
            [b'\r' | b'\n', rest @ ..] => {
                *input = rest;
                continue;
            }
            [b'\\', b'\'', _, _, rest @ ..] => rest,
            [b'\\', letter, ..] if letter.is_ascii_alphabetic() => {
                // A complete control word counts as one fallback character.
                let mut rest = &input[1..];
                let (word, number) = control_word(&mut rest, &input[1..]);
                if word == b"bin"
                    && let Some(length) = number.and_then(|number| usize::try_from(number).ok())
                {
                    rest = rest.get(length..).unwrap_or_default();
                }
                rest
            }
            [b'\\', _, rest @ ..] | [_, rest @ ..] => rest,
        };
        count -= 1;
    }
}

fn hyperlink(instruction: &str) -> String {
    let Some((command, value)) = instruction.trim().split_once(char::is_whitespace) else {
        return String::new();
    };
    if !command.eq_ignore_ascii_case("HYPERLINK") {
        return String::new();
    }
    let value = value.trim_start();
    let (bookmark, value) = match value.strip_prefix("\\l") {
        Some(value) => (true, value.trim_start()),
        None => (false, value),
    };
    let target = if let Some(value) = value.strip_prefix('"') {
        value.split_once('"').map_or("", |(target, _)| target)
    } else {
        value.split_whitespace().next().unwrap_or("")
    };
    if bookmark && !target.is_empty() {
        format!("#{target}")
    } else {
        target.to_owned()
    }
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).map(|digit| digit as u8)
}

fn cp1252(byte: u8) -> char {
    const SPECIAL: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if (0x80..0xa0).contains(&byte) {
        SPECIAL[usize::from(byte - 0x80)]
    } else {
        char::from(byte)
    }
}
