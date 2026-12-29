//! Composable surfaces and state for small interactive workflows.
use crate::Component;
use std::time::Duration;

mod photo_reveal;
mod sliding_segments;
mod word_reveal;
pub use photo_reveal::photo_reveal;
pub use sliding_segments::sliding_segments;
pub use word_reveal::WordReveal;

use crate::{
    Elevation, FULL, Ui, component,
    widgets::{Flex, box_, column},
};

/// A constrained, elevated surface that leaves its content and theme to the caller.
pub fn interaction_card(width: f32) -> Flex {
    column()
        .width_full()
        .max_width(width)
        .padding(20.)
        .gap(12.)
        .radius(20.)
        .background(crate::Color::Panel)
        .elevation(Elevation::FLOATING)
}

/// A motion cue sampled against the host clock. The final value is returned
/// immediately when the system requests reduced motion.
#[derive(Clone, Copy, Debug)]
pub struct InteractionCue {
    started: Duration,
    duration: Duration,
}

impl InteractionCue {
    pub fn new(started: Duration, duration: Duration) -> Self {
        Self { started, duration }
    }

    pub fn sample(self, ui: &mut Ui<'_>) -> f32 {
        if ui.reduced_motion() || self.duration.is_zero() {
            return 1.;
        }
        let elapsed = ui.now().saturating_sub(self.started);
        if elapsed >= self.duration {
            return 1.;
        }
        ui.request_animation_frame();
        let fraction = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        1. - (1. - fraction).powi(3)
    }

    /// Reveal content while retaining its layout footprint.
    #[component]
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>)) {
        let progress = self.sample(ui);
        column().width_full().opacity(progress).translate(0., 8. * (1. - progress)).show(ui, content);
    }
}

/// One pending removal that can be restored before its deadline. Restoration
/// carries the original data, so a caller can put it back in its original order.
pub struct UndoRemoval<T> {
    value: T,
    expires: Duration,
}

impl<T> UndoRemoval<T> {
    pub fn new(value: T, now: Duration, timeout: Duration) -> Self {
        Self {
            value,
            expires: now.saturating_add(timeout),
        }
    }

    plico::field_getters! {
        (&self);
        expires: Duration,
        value: &T => &self.value,
    }

    pub fn restore(self, now: Duration) -> Option<T> {
        (now < self.expires).then_some(self.value)
    }
}

/// Visual feedback for a code entry.
#[derive(Clone, Copy, Debug, Default)]
pub enum CodeFeedback {
    #[default]
    Normal,
    /// One left-to-right emphasis pass, sampled between zero and one.
    Checking(f32),
    Rejected,
    Accepted(f32),
}

/// A read-only code display. Use [`one_time_code_input`] for editable fields.
#[derive(plico::Defaults)]
#[required(value, length)]
#[must_use]
pub struct CodeSlots<'a> {
    value: &'a str,
    length: usize,
    feedback: CodeFeedback,
    active: Option<usize>,
    presence: Option<&'a [f32]>,
    style: SlotStyle,
}

pub fn code_slots(value: &str, length: usize) -> CodeSlots<'_> {
    CodeSlots::with_defaults(value, length)
}

#[derive(plico::Defaults)]
struct SlotStyle {
    group: Option<usize>,
    selection: (usize, usize),
    #[initial(66.)]
    height: f32,
    #[initial(9.)]
    gap: f32,
    #[initial(7.)]
    separator: f32,
    #[initial(14.)]
    radius: f32,
    success: Option<u32>,
}

impl<'a> CodeSlots<'a> {
    plico::builder_setters! {
        feedback(feedback: CodeFeedback);
        /// Show the caret in this empty slot.
        active(slot: Option<usize>) => active = slot;
        /// Sample a recording or scrubber without starting new digit animations.
        sampled(presence: &'a [f32]) => presence = Some(presence);
    }

    #[component]
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) {
        let Self {
            value,
            length,
            feedback,
            active,
            presence,
            style,
        } = self;
        use crate::{
            Color,
            widgets::{box_, row, text},
        };
        let mut digits = value.chars();
        let theme = ui.theme();
        let reduced = ui.reduced_motion();
        let (tone, strength) = match feedback {
            CodeFeedback::Normal | CodeFeedback::Checking(_) => (Color::Foreground, 0.),
            CodeFeedback::Rejected => (Color::Danger, 0.10),
            CodeFeedback::Accepted(progress) => (
                Color::Success,
                0.15 + (if style.success.is_some() { 0.85 } else { 0.74 }) * progress.clamp(0., 1.),
            ),
        };
        let tint = style.success.filter(|_| tone == Color::Success).map_or(tone, Color::Literal);
        let background = theme.blend(Color::Surface, tint, strength);
        let group = style.group.unwrap_or(if length == 6 { 3 } else { 0 });
        row().direction(plico::Direction::Ltr).width_full().gap(style.gap).show(ui, |ui| {
            for slot in 0..length {
                if group != 0 && slot > 0 && slot.is_multiple_of(group) {
                    column().key(("separator", slot)).size(style.separator, style.height).clip(true).center().child(
                        text("–").selectable(false).semantic_hidden().font_size(12.).color(Color::Muted)).show(ui);
                }
                let digit = digits.next();
                let presence = if reduced {
                    f32::from(digit.is_some())
                } else if let Some(presence) = presence {
                    presence.get(slot).copied().unwrap_or(1.).clamp(0., 1.)
                } else {
                    ui.animate_to_keyed(("code slot", slot), f32::from(digit.is_some()), plico::Animation::SNAPPY)
                };
                column().key(slot).flex_width().height(style.height).radius(style.radius).center()
                    .background(if (style.selection.0..style.selection.1).contains(&slot) {
                        Color::Selection
                    } else if digit.is_some() { background } else { Color::Surface }).border(
                        if active == Some(slot) { 1.7 } else { 0. }, Color::Foreground).show(ui, |ui| {
                            if let Some(digit) = digit {
                                column().translate(0., 7. * (1. - presence)).opacity(presence).show(ui, |ui| {
                                    let opacity = match feedback {
                                        CodeFeedback::Accepted(progress) => {
                                            let range =
                                                if style.success.is_some() { 0.56 } else { 1. };
                                            1. - (progress / range).clamp(0., 1.)
                                        }
                                        CodeFeedback::Checking(progress) => {
                                            let center = 1.56 * progress.clamp(0., 1.) - 0.28;
                                            let position = (slot as f32 + 0.5) / length as f32;
                                            let distance = (position - center) / 0.28;
                                            1. - 0.46
                                                * (1. - distance * distance).max(0.).powi(2)
                                        }
                                        _ => 1.,
                                    };
                                    text(digit.to_string()).selectable(false).semantic_hidden().font_size(28.)
                                        .weight(570).color(tone).opacity(opacity).show(ui);
                                });
                            } else if active == Some(slot) {
                                box_().size(1., 21.).background(Color::Foreground).show(ui);
                            }
                        });
            }
        });
    }
}

leaf_component!(CodeSlots<'_> => ());

/// Three coordinated phases of a confirmation transition, normalized to 0–1.
pub struct CodeResultPose {
    pub fill: f32,
    pub gather: f32,
    pub label: f32,
}

/// Gather the colored code slots into a pill, retaining the code's footprint.
/// `success_rgb` is an sRGB color packed as `0xRRGGBB`.
#[component]
#[rustfmt::skip]
pub fn code_result(
    ui: &mut Ui<'_>,
    value: &str,
    label: &str,
    success_rgb: u32,
    pose: CodeResultPose,
) {
    use crate::{Color, Length, Position, widgets::text};
    let gather = pose.gather.clamp(0., 1.);
    let mut style = SlotStyle::default();
    let full_height = style.height;
    let height = full_height - 10. * gather;
    let seam = ((gather - 0.32) / 0.45).clamp(0., 1.);
    let edge = ((gather - 0.46) / 0.44).clamp(0., 1.);
    style.height = height;
    style.gap *= 1. - seam;
    style.separator *= 1. - seam;
    style.radius -= style.radius * seam;
    style.success = Some(success_rgb);
    column().size(FULL, full_height).position(Position::Relative).show(ui, |ui| {
        column().absolute(0., (full_height - height) * 0.5).size(Length::Percent(100. - 60. * gather), height)
            .radius(height * 0.5 * edge).clip(true).show(ui, |ui| {
                if pose.label < 1. {
                    let mut slots = code_slots(value, value.chars().count())
                        .feedback(CodeFeedback::Accepted(pose.fill)).sampled(&[]);
                    slots.style = style;
                    slots.show(ui);
                }
                if gather >= 0.78 {
                    let solid = ((gather - 0.78) / 0.12).clamp(0., 1.);
                    box_().absolute_fill().background(Color::Literal(success_rgb)).opacity(solid).show(ui);
                }
                if pose.label > 0.005 {
                    column().absolute_fill().opacity(pose.label).center().child(
                        text(label).font_size(15.).weight(650).color(Color::Literal(0xffffff))).show(ui);
                }
            });
    });
}

#[derive(Clone, Copy, Debug)]
pub struct CodeResponse {
    pub input: super::TextInputResponse,
    /// A user edit filled the final slot or replaced the whole code.
    pub completed: bool,
}

#[must_use]
pub struct OneTimeCodeInput<'a> {
    label: &'a str,
    value: &'a mut String,
    options: super::input::code::CodeOptions,
    feedback: CodeFeedback,
    autofocus: bool,
}

/// Edit a numeric code in individual slots backed by one text input.
/// Changing feedback preserves the input node, selection, paste and IME handling.
pub fn one_time_code_input<'a>(label: &'a str, value: &'a mut String) -> OneTimeCodeInput<'a> {
    OneTimeCodeInput {
        label,
        value,
        options: super::input::code::CodeOptions {
            length: 6,
            letters: false,
            group_size: None,
        },
        feedback: CodeFeedback::Normal,
        autofocus: false,
    }
}

impl OneTimeCodeInput<'_> {
    plico::builder_setters! {
        length(length: usize) => options.length = length.max(1);
        /// Insert a separator after every group. Zero disables separators.
        group_size(size: usize) => options.group_size = Some(size);
        alphanumeric(enabled: bool) => options.letters = enabled;
        autofocus(enabled: bool);
        feedback(feedback: CodeFeedback);
    }
    #[rustfmt::skip]
    pub fn show(self, ui: &mut Ui<'_>) -> CodeResponse {
        let options = self.options;
        if self.value.len() > options.length
            || !self.value.bytes().all(|b| b.is_ascii_digit() || (options.letters && b.is_ascii_alphabetic()))
        {
            *self.value = options.filter(self.value);
        }
        column().size(FULL, SlotStyle::default().height).position(crate::Position::Relative).show(ui, |ui| {
            let label = if self.label.is_empty() {
                let unit = if options.letters { "character" } else { "digit" };
                std::borrow::Cow::Owned(format!("{}-{unit} code", options.length))
            } else {
                std::borrow::Cow::Borrowed(self.label)
            };
            let mut editor = super::text_input(label, self.value).absolute_fill().rebuild_on_focus(true)
                .autofocus(self.autofocus);
            editor.code = Some(options);
            let input = editor.show(ui);
            let (head, anchor) = input.code_selection;
            let caret = (input.focused
                && head == anchor
                && !matches!(
                    self.feedback,
                    CodeFeedback::Checking(_) | CodeFeedback::Accepted(_)
                )).then_some(head.min(self.value.len()).min(options.length - 1));
            let selection = if input.focused { (head.min(anchor), head.max(anchor)) } else { (0, 0) };
            let mut slots = code_slots(self.value, options.length).feedback(self.feedback).active(caret);
            slots.style.group = Some(options.group());
            slots.style.selection = selection;
            slots.show(ui);
            CodeResponse {
                completed: input.code_completed,
                input,
            }
        }).inner
    }
}

leaf_component!(OneTimeCodeInput<'_> => CodeResponse);
