//! Element previews from MyGO ui/inspector_panel.go at 74c3f26d.
use crate::Key;

fn clip(value: &str, limit: usize) -> String {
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

pub(super) fn title(
    name: &str,
    key: Key,
    label: Option<&str>,
    text: &str,
    expanded: Option<bool>,
) -> String {
    let mut title = format!("<{name}");
    let mut attribute = |name: &str, value: &str| {
        title.push_str(&format!(" {name}=\"{}\"", clip(value, 40)));
    };
    match key {
        Key::Static(key) if !key.is_empty() => attribute("key", key),
        Key::Number(key) => attribute("key", &key.to_string()),
        _ => {}
    }
    if let Some(label) = label.filter(|label| !label.is_empty() && *label != text) {
        attribute("label", label);
    }
    title.push('>');
    match expanded {
        Some(true) => return title,
        Some(false) => title.push('…'),
        None => title.push_str(&clip(text, 80)),
    }
    title.push_str(&format!("</{name}>"));
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previews_clip_by_unicode_character_and_omit_redundant_labels() {
        let line = "漫".repeat(81);
        assert_eq!(
            title("Text", Key::Number(1), Some(&line), &line, None),
            format!("<Text key=\"1\">{}…</Text>", "漫".repeat(80))
        );
        assert_eq!(clip("第一行\n第二行", 40), "第一行…");
        assert_eq!(clip("短", 1), "短");
    }
}
