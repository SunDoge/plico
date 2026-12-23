//! Convert once at declaration time. Retained replays borrow the same native
//! slices for layout, selection, pointer hit testing and keyboard activation.
use super::{UiColor, UiProperty};
use crate::ScriptError;
use plico::{InlineLink, TextSpan};
use plico_tree::widgets::TextHighlight;
use tyle::Tyle;

#[derive(Tyle)]
pub(crate) struct UiTextSpan {
    start: u32,
    end: u32,
    weight: u16,
    italic: bool,
    strikethrough: bool,
    font_size_percent: Option<u16>,
    color: Option<UiColor>,
}

#[derive(Tyle)]
pub(crate) struct UiHighlight {
    start: u32,
    end: u32,
    color: UiColor,
    radius: f32,
}

#[derive(Tyle)]
pub(crate) struct UiLink {
    start: u32,
    end: u32,
    action: String,
    title: String,
}

#[derive(Default)]
pub(super) struct Decorations {
    pub spans: Vec<TextSpan>,
    pub highlights: Vec<TextHighlight>,
    pub links: Vec<InlineLink>,
}

impl Decorations {
    pub fn prepare(
        content: &str,
        properties: &mut [UiProperty],
    ) -> Result<Option<Box<Self>>, ScriptError> {
        let mut result = None;
        for property in properties {
            match property {
                UiProperty::Spans(values) => {
                    let spans = &mut result.get_or_insert_with(Box::<Self>::default).spans;
                    spans.clear();
                    for value in std::mem::take(values) {
                        let span = TextSpan {
                            range: value.start as usize..value.end as usize,
                            weight: value.weight,
                            italic: value.italic,
                            strikethrough: value.strikethrough,
                            font_size_percent: value.font_size_percent,
                            color: value.color.map(Into::into),
                        };
                        if !span.valid_for(content) {
                            return Err(ScriptError::invalid("invalid styled text span"));
                        }
                        spans.push(span);
                    }
                }
                UiProperty::Highlights(values) => {
                    let highlights =
                        &mut result.get_or_insert_with(Box::<Self>::default).highlights;
                    highlights.clear();
                    for value in std::mem::take(values) {
                        let range = value.start as usize..value.end as usize;
                        if content.get(range.clone()).is_none()
                            || !value.radius.is_finite()
                            || value.radius < 0.
                        {
                            return Err(ScriptError::invalid("invalid text highlight"));
                        }
                        highlights.push(TextHighlight {
                            range,
                            color: value.color.into(),
                            radius: value.radius,
                        });
                    }
                }
                UiProperty::InlineLinks(values) => {
                    let links = &mut result.get_or_insert_with(Box::<Self>::default).links;
                    links.clear();
                    for value in std::mem::take(values) {
                        let range = value.start as usize..value.end as usize;
                        if content.get(range.clone()).is_none() || value.action.is_empty() {
                            return Err(ScriptError::invalid("invalid inline link"));
                        }
                        let link = InlineLink::scoped(range, &value.action, &value.title)
                            .ok_or_else(|| ScriptError::invalid("empty inline link"))?;
                        links.push(link.with_tooltip_description(false));
                    }
                }
                _ => {}
            }
        }
        Ok(result)
    }
}
