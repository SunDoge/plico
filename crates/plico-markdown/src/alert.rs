//! Alert rules and dimensions follow MyGO ui/markdown.
use plico::{Color, SvgAsset};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl AlertKind {
    const ALL: [Self; 5] = [
        Self::Note,
        Self::Tip,
        Self::Important,
        Self::Warning,
        Self::Caution,
    ];

    pub fn title(self) -> &'static str {
        ["Note", "Tip", "Important", "Warning", "Caution"][self as usize]
    }

    pub(super) fn class(self) -> &'static str {
        ["note", "tip", "important", "warning", "caution"][self as usize]
    }

    pub(super) fn color(self, dark: bool) -> Color {
        let colors = if dark {
            [0x4493f8, 0x3fb950, 0xab7df8, 0xd29922, 0xf85149]
        } else {
            [0x0969da, 0x1a7f37, 0x8250df, 0x9a6700, 0xd1242f]
        };
        Color::Literal(colors[self as usize])
    }

    pub(super) fn icon(self) -> &'static SvgAsset {
        static ICONS: [SvgAsset; 5] = [
            plico::svg_asset!("../assets/alerts/note.svg"),
            plico::svg_asset!("../assets/alerts/tip.svg"),
            plico::svg_asset!("../assets/alerts/important.svg"),
            plico::svg_asset!("../assets/alerts/warning.svg"),
            plico::svg_asset!("../assets/alerts/caution.svg"),
        ];
        &ICONS[self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Alert {
    pub kind: AlertKind,
    pub marker_end: usize,
    pub marker_only: bool,
}

pub(super) fn marker(
    source: &str,
    paragraph: Range<usize>,
) -> Option<(AlertKind, Range<usize>, usize)> {
    let contents = &source[paragraph.clone()];
    let line_end = contents.find(['\r', '\n']).unwrap_or(contents.len());
    let line = &contents[..line_end];
    let marker = line.trim_matches([' ', '\t']);
    let kind_name = marker.strip_prefix("[!")?.strip_suffix(']')?;
    let kind = AlertKind::ALL
        .into_iter()
        .find(|kind| kind.title().eq_ignore_ascii_case(kind_name))?;
    let start = paragraph.start + line.len() - line.trim_start_matches([' ', '\t']).len();
    let tail = &contents[line_end..];
    let break_len = if tail.starts_with("\r\n") {
        2
    } else {
        usize::from(!tail.is_empty())
    };
    Some((
        kind,
        start..start + marker.len(),
        paragraph.start + line_end + break_len,
    ))
}
