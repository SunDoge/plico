//! Element previews from MyGO ui/inspector_panel.go at 74c3f26d.
use crate::{Color, Key, TextSpan};

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub tag: Color,
    pub property: Color,
    attr: Color,
    value: Color,
    pub text: Color,
    pub string: Color,
    pub literal: Color,
    pub muted: Color,
    pub hover: Color,
    pub selected: Color,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        let color = |light, night| Color::Literal(if dark { night } else { light });
        Self {
            property: color(0xc80000, 0x5cd5fb),
            tag: color(0x881280, 0x5db0d7),
            attr: color(0x994500, 0x9bbbdc),
            value: color(0x1a1aa6, 0xf29766),
            text: color(0x202124, 0xe8eaed),
            string: color(0xc41a16, 0xf28b54),
            literal: color(0x1a1aa6, 0x9980ff),
            muted: color(0x5f6368, 0x9aa0a6),
            hover: color(0xebf1fb, 0x2f3237),
            selected: color(0xcfe8fc, 0x0f3a66),
        }
    }
}

#[derive(Default)]
pub(super) struct Markup {
    pub label: String,
    pub spans: Vec<TextSpan>,
}

impl Markup {
    pub fn push(&mut self, s: &str, color: Color) {
        if s.is_empty() {
            return;
        }
        let start = self.label.len();
        self.label.push_str(s);
        self.spans.push(TextSpan {
            range: start..self.label.len(),
            weight: 400,
            italic: false,
            font_size_percent: None,
            strikethrough: false,
            color: Some(color),
        });
    }

    pub fn closing(name: &str, palette: Palette) -> Self {
        let mut markup = Self::default();
        markup.push(&format!("</{name}>"), palette.tag);
        markup
    }
}

pub(super) fn clip(value: &str, limit: usize) -> String {
    let (line, multiline) = value
        .split_once('\n')
        .map_or((value, false), |(first, _)| (first, true));
    let mut chars = line.chars();
    let mut preview: String = chars.by_ref().take(limit).collect();
    if multiline || chars.next().is_some() {
        preview.push('…');
    }
    preview
}

pub(super) fn text(node: &crate::model::Node) -> &str {
    if matches!(node.kind, crate::Kind::Text | crate::Kind::Button) {
        &node.text
    } else {
        ""
    }
}

pub(super) fn attributes(
    key: Key,
    label: Option<&str>,
    text: &str,
    mut attribute: impl FnMut(&str, &str),
) {
    match key {
        Key::Static(key) if !key.is_empty() => attribute("key", key),
        Key::Number(key) => attribute("key", &key.to_string()),
        _ => {}
    }
    if let Some(label) = label.filter(|label| !label.is_empty() && *label != text) {
        attribute("label", label);
    }
}

pub(super) fn title(
    name: &str,
    key: Key,
    label: Option<&str>,
    text: &str,
    expanded: Option<bool>,
    palette: Palette,
) -> Markup {
    let mut title = Markup::default();
    title.push(&format!("<{name}"), palette.tag);
    attributes(key, label, text, |name, value| {
        title.push(&format!(" {name}"), palette.attr);
        title.push("=", palette.tag);
        title.push(&format!("\"{}\"", clip(value, 40)), palette.value);
    });
    title.push(">", palette.tag);
    match expanded {
        Some(true) => return title,
        Some(false) => title.push("…", palette.muted),
        None => title.push(&clip(text, 80), palette.text),
    }
    title.push(&format!("</{name}>"), palette.tag);
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_palettes_keep_attribute_values_and_fold_markers_distinct() {
        for dark in [false, true] {
            let p = Palette::new(dark);
            let markup = title("Row", Key::Static("日本語"), None, "", Some(false), p);
            let tokens: Vec<_> = markup
                .spans
                .iter()
                .map(|span| (&markup.label[span.range.clone()], span.color.unwrap()))
                .collect();
            assert_eq!(
                tokens,
                [
                    ("<Row", p.tag),
                    (" key", p.attr),
                    ("=", p.tag),
                    ("\"日本語\"", p.value),
                    (">", p.tag),
                    ("…", p.muted),
                    ("</Row>", p.tag)
                ]
            );
            assert_ne!(p.attr, p.value);
            assert_ne!(p.tag, p.muted);
        }
    }

    #[test]
    fn previews_clip_by_unicode_character_and_omit_redundant_labels() {
        let line = "漫".repeat(81);
        assert_eq!(
            title(
                "Text",
                Key::Number(1),
                Some(&line),
                &line,
                None,
                Palette::new(false)
            )
            .label,
            format!("<Text key=\"1\">{}…</Text>", "漫".repeat(80))
        );
        assert_eq!(clip("第一行\n第二行", 40), "第一行…");
        assert_eq!(clip("短", 1), "短");
    }
}
