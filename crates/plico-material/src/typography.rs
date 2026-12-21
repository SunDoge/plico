use plico_tree::widgets::{Text, text};
use std::borrow::Cow;

/// Material type scale, using the platform font and shaping engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    DisplayLarge,
    DisplayMedium,
    DisplaySmall,
    HeadlineLarge,
    HeadlineMedium,
    HeadlineSmall,
    TitleLarge,
    TitleMedium,
    TitleSmall,
    BodyLarge,
    BodyMedium,
    BodySmall,
    LabelLarge,
    LabelMedium,
    LabelSmall,
}

impl Type {
    /// The parent control already exposes the label to assistive technology.
    pub(crate) fn control_label(self, label: &str, ink: plico_tree::Color) -> Text<'_> {
        self.text(label).color(ink).semantic_hidden()
    }

    pub fn text<'a>(self, label: impl Into<Cow<'a, str>>) -> Text<'a> {
        let (size, line, weight) = match self {
            Self::DisplayLarge => (57.0, 64.0, 400),
            Self::DisplayMedium => (45.0, 52.0, 400),
            Self::DisplaySmall => (36.0, 44.0, 400),
            Self::HeadlineLarge => (32.0, 40.0, 400),
            Self::HeadlineMedium => (28.0, 36.0, 400),
            Self::HeadlineSmall => (24.0, 32.0, 400),
            Self::TitleLarge => (22.0, 28.0, 400),
            Self::TitleMedium => (16.0, 24.0, 500),
            Self::TitleSmall => (14.0, 20.0, 500),
            Self::BodyLarge => (16.0, 24.0, 400),
            Self::BodyMedium => (14.0, 20.0, 400),
            Self::BodySmall => (12.0, 16.0, 400),
            Self::LabelLarge => (14.0, 20.0, 500),
            Self::LabelMedium => (12.0, 16.0, 500),
            Self::LabelSmall => (11.0, 16.0, 500),
        };
        text(label).font_size(size).line_height(line).weight(weight)
    }
}
