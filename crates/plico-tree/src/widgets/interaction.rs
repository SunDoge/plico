//! Composable surfaces and state for small interactive workflows.
use std::time::Duration;

mod photo_reveal;
mod sliding_segments;
mod word_reveal;
pub use photo_reveal::photo_reveal;
pub use sliding_segments::sliding_segments;
pub use word_reveal::WordReveal;

use crate::{
    Elevation, Ui, component,
    widgets::{Flex, column},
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
        if ui.display_preferences().reduce_motion || self.duration.is_zero() {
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
    pub fn show(self, ui: &mut Ui<'_>, content: impl FnOnce(&mut Ui<'_>)) {
        let progress = self.sample(ui);
        column()
            .width_full()
            .opacity(progress)
            .translate(0., 8. * (1. - progress))
            .show(ui, content);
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

    pub fn expires(&self) -> Duration {
        self.expires
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn restore(self, now: Duration) -> Option<T> {
        (now < self.expires).then_some(self.value)
    }
}

/// Paint a numeric code as individual slots, with a visual insertion marker.
/// The display can also be used as read-only output in a preview.
#[component]
pub fn code_slots(ui: &mut Ui<'_>, value: &str, length: usize, invalid: bool) {
    code_slots_with_caret(ui, value, length, invalid, Some(value.chars().count()));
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

/// Draw the code with an explicit active slot for demos, pasted codes and status states.
#[component]
pub fn code_slots_with_caret(
    ui: &mut Ui<'_>,
    value: &str,
    length: usize,
    invalid: bool,
    active: Option<usize>,
) {
    code_slots_feedback(
        ui,
        value,
        length,
        if invalid {
            CodeFeedback::Rejected
        } else {
            CodeFeedback::Normal
        },
        active,
    );
}

/// Render individual slots with feedback from an asynchronous verifier.
#[component]
pub fn code_slots_feedback(
    ui: &mut Ui<'_>,
    value: &str,
    length: usize,
    feedback: CodeFeedback,
    active: Option<usize>,
) {
    render_code_slots(
        ui,
        value,
        length,
        feedback,
        active,
        SlotStyle::DEFAULT,
        None,
    );
}

/// Draw the same code slots at explicit digit poses from a recording or
/// a scrubber. Drawing a middle frame does not start a new digit animation.
#[component]
pub fn code_slots_sampled(
    ui: &mut Ui<'_>,
    value: &str,
    length: usize,
    feedback: CodeFeedback,
    active: Option<usize>,
    presence: &[f32],
) {
    render_code_slots(
        ui,
        value,
        length,
        feedback,
        active,
        SlotStyle::DEFAULT,
        Some(presence),
    );
}

#[derive(Clone, Copy)]
struct SlotStyle {
    group: Option<usize>,
    selection: (usize, usize),
    height: f32,
    gap: f32,
    separator: f32,
    radius: f32,
    success: Option<u32>,
}

impl SlotStyle {
    const DEFAULT: Self = Self {
        group: None,
        selection: (0, 0),
        height: 66.,
        gap: 9.,
        separator: 7.,
        radius: 14.,
        success: None,
    };
}

#[component]
fn render_code_slots(
    ui: &mut Ui<'_>,
    value: &str,
    length: usize,
    feedback: CodeFeedback,
    active: Option<usize>,
    style: SlotStyle,
    presence: Option<&[f32]>,
) {
    use crate::{
        Align, Color, Justify,
        widgets::{box_, row, text},
    };
    let mut digits = value.chars();
    let theme = ui.theme();
    let reduced = ui.display_preferences().reduce_motion;
    let (tone, strength) = match feedback {
        CodeFeedback::Normal | CodeFeedback::Checking(_) => (Color::Foreground, 0.),
        CodeFeedback::Rejected => (Color::Danger, 0.10),
        CodeFeedback::Accepted(progress) => (
            Color::Success,
            0.15 + (if style.success.is_some() { 0.85 } else { 0.74 }) * progress.clamp(0., 1.),
        ),
    };
    let tint = match tone {
        Color::Danger => theme.danger,
        Color::Success => style.success.unwrap_or(theme.success),
        _ => theme.foreground,
    };
    let background = Color::Literal(mix_rgb(theme.surface, tint, strength));
    let group = style.group.unwrap_or(if length == 6 { 3 } else { 0 });
    row()
        .direction(plico::Direction::Ltr)
        .width_full()
        .gap(style.gap)
        .show(ui, |ui| {
            for slot in 0..length {
                if group != 0 && slot > 0 && slot.is_multiple_of(group) {
                    column()
                        .key(("separator", slot))
                        .width(style.separator)
                        .height(style.height)
                        .clip(true)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .show(ui, |ui| {
                            text("–")
                                .selectable(false)
                                .semantic_hidden()
                                .font_size(12.)
                                .color(Color::Muted)
                                .show(ui);
                        });
                }
                let digit = digits.next();
                let presence = if reduced {
                    f32::from(digit.is_some())
                } else if let Some(presence) = presence {
                    presence.get(slot).copied().unwrap_or(1.).clamp(0., 1.)
                } else {
                    ui.animate_to_keyed(
                        ("code slot", slot),
                        f32::from(digit.is_some()),
                        plico::Animation::SNAPPY,
                    )
                };
                column()
                    .key(slot)
                    .width(0.)
                    .grow(1.)
                    .height(style.height)
                    .radius(style.radius)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .background(if (style.selection.0..style.selection.1).contains(&slot) {
                        Color::Selection
                    } else if digit.is_some() {
                        background
                    } else {
                        Color::Surface
                    })
                    .border(
                        if active == Some(slot) { 1.7 } else { 0. },
                        Color::Foreground,
                    )
                    .show(ui, |ui| {
                        if let Some(digit) = digit {
                            column()
                                .translate(0., 7. * (1. - presence))
                                .opacity(presence)
                                .show(ui, |ui| {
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
                                            1. - 0.46 * (1. - distance * distance).max(0.).powi(2)
                                        }
                                        _ => 1.,
                                    };
                                    text(digit.to_string())
                                        .selectable(false)
                                        .semantic_hidden()
                                        .font_size(28.)
                                        .weight(570)
                                        .color(tone)
                                        .opacity(opacity)
                                        .show(ui);
                                });
                        } else if active == Some(slot) {
                            box_()
                                .width(1.)
                                .height(21.)
                                .background(Color::Foreground)
                                .show(ui);
                        }
                    });
            }
        });
}

/// Three coordinated phases of a confirmation transition, normalized to 0–1.
pub struct CodeResultPose {
    pub fill: f32,
    pub gather: f32,
    pub label: f32,
}

/// Gather the colored code slots into a pill, retaining the code's footprint.
/// `success_rgb` is an sRGB color packed as `0xRRGGBB`.
#[component]
pub fn code_result(
    ui: &mut Ui<'_>,
    value: &str,
    label: &str,
    success_rgb: u32,
    pose: CodeResultPose,
) {
    use crate::{Align, Color, Justify, Length, Position, widgets::text};
    let gather = pose.gather.clamp(0., 1.);
    let height = 66. - 10. * gather;
    let seam = ((gather - 0.32) / 0.45).clamp(0., 1.);
    let edge = ((gather - 0.46) / 0.44).clamp(0., 1.);
    let style = SlotStyle {
        height,
        gap: 9. * (1. - seam),
        separator: 7. * (1. - seam),
        radius: 14. - 14. * seam,
        success: Some(success_rgb),
        ..SlotStyle::DEFAULT
    };
    column()
        .width_full()
        .height(66.)
        .position(Position::Relative)
        .show(ui, |ui| {
            column()
                .absolute(0., (66. - height) * 0.5)
                .width(Length::Percent(100. - 60. * gather))
                .height(height)
                .radius(height * 0.5 * edge)
                .clip(true)
                .show(ui, |ui| {
                    if pose.label < 1. {
                        render_code_slots(
                            ui,
                            value,
                            value.chars().count(),
                            CodeFeedback::Accepted(pose.fill),
                            None,
                            style,
                            Some(&[]),
                        );
                    }
                    if gather >= 0.78 {
                        let solid = ((gather - 0.78) / 0.12).clamp(0., 1.);
                        column()
                            .absolute(0., 0.)
                            .size_full()
                            .background(Color::Literal(success_rgb))
                            .opacity(solid)
                            .show(ui, |_| {});
                    }
                    if pose.label > 0.005 {
                        column()
                            .absolute(0., 0.)
                            .size_full()
                            .opacity(pose.label)
                            .align(Align::Center)
                            .justify(Justify::Center)
                            .show(ui, |ui| {
                                text(label)
                                    .font_size(15.)
                                    .weight(650)
                                    .color(Color::Literal(0xffffff))
                                    .show(ui);
                            });
                    }
                });
        });
}

/// Edit a numeric code using one native text field, which preserves normal
/// keyboard navigation, accessibility, paste and IME commit behavior.
#[component]
pub fn numeric_code(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut String,
    length: usize,
    invalid: bool,
) -> crate::widgets::TextInputResponse {
    numeric_code_with_feedback(
        ui,
        label,
        value,
        length,
        if invalid {
            CodeFeedback::Rejected
        } else {
            CodeFeedback::Normal
        },
    )
}

/// Edit a code while keeping the input node mounted through feedback states.
#[component]
pub fn numeric_code_with_feedback(
    ui: &mut Ui<'_>,
    label: &str,
    value: &mut String,
    length: usize,
    feedback: CodeFeedback,
) -> crate::widgets::TextInputResponse {
    one_time_code_input(label, value)
        .length(length)
        .feedback(feedback)
        .show(ui)
        .input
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
    pub fn length(mut self, length: usize) -> Self {
        self.options.length = length.max(1);
        self
    }
    /// Insert a separator after every group. Zero disables separators.
    pub fn group_size(mut self, size: usize) -> Self {
        self.options.group_size = Some(size);
        self
    }
    pub fn alphanumeric(mut self, enabled: bool) -> Self {
        self.options.letters = enabled;
        self
    }
    pub fn autofocus(mut self, enabled: bool) -> Self {
        self.autofocus = enabled;
        self
    }
    pub fn feedback(mut self, feedback: CodeFeedback) -> Self {
        self.feedback = feedback;
        self
    }
    pub fn show(self, ui: &mut Ui<'_>) -> CodeResponse {
        let options = self.options;
        if self.value.len() > options.length
            || !self
                .value
                .bytes()
                .all(|b| b.is_ascii_digit() || (options.letters && b.is_ascii_alphabetic()))
        {
            *self.value = options.filter(self.value);
        }
        column()
            .width_full()
            .height(SlotStyle::DEFAULT.height)
            .position(crate::Position::Relative)
            .show(ui, |ui| {
                let label = if self.label.is_empty() {
                    let unit = if options.letters {
                        "character"
                    } else {
                        "digit"
                    };
                    std::borrow::Cow::Owned(format!("{}-{unit} code", options.length))
                } else {
                    std::borrow::Cow::Borrowed(self.label)
                };
                let mut editor = super::text_input(label, self.value)
                    .absolute(0., 0.)
                    .size_full()
                    .rebuild_on_focus(true)
                    .autofocus(self.autofocus);
                editor.code = Some(options);
                let input = editor.show(ui);
                let (head, anchor) = input.code_selection;
                let caret = (input.focused
                    && head == anchor
                    && !matches!(
                        self.feedback,
                        CodeFeedback::Checking(_) | CodeFeedback::Accepted(_)
                    ))
                .then_some(head.min(self.value.len()).min(options.length - 1));
                let selection = if input.focused {
                    (head.min(anchor), head.max(anchor))
                } else {
                    (0, 0)
                };
                let style = SlotStyle {
                    group: Some(options.group()),
                    selection,
                    ..SlotStyle::DEFAULT
                };
                render_code_slots(
                    ui,
                    self.value,
                    options.length,
                    self.feedback,
                    caret,
                    style,
                    None,
                );
                CodeResponse {
                    completed: input.code_completed,
                    input,
                }
            })
            .inner
    }
}

fn mix_rgb(from: u32, to: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let a = (from >> shift & 255u32) as f32;
        let b = (to >> shift & 255u32) as f32;
        ((a + (b - a) * amount).round() as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// A progress ring that preserves the gaps between steps while the fill moves.
#[component]
pub fn step_progress_ring(
    ui: &mut Ui<'_>,
    steps: u16,
    fraction: f32,
    size: f32,
    fill: crate::Color,
    track: crate::Color,
) {
    step_progress_ring_with_gap(ui, steps, fraction, size, fill, track, 1.);
}

/// Draw a stepped progress ring whose segment gaps can close into a full circle.
/// A gap of one uses the standard spacing. Zero joins adjacent segments.
#[component]
pub fn step_progress_ring_with_gap(
    ui: &mut Ui<'_>,
    steps: u16,
    fraction: f32,
    size: f32,
    fill: crate::Color,
    track: crate::Color,
    gap: f32,
) {
    let steps = steps.clamp(1, 32);
    let fraction = if fraction.is_finite() {
        fraction.clamp(0., 1.)
    } else {
        0.
    };
    let label = format!("{:.0}% complete", 100. * fraction);
    let gap = if gap.is_finite() {
        gap.clamp(0., 1.)
    } else {
        1.
    };
    crate::widgets::canvas((steps, fraction, fill, track, gap), paint_step_ring)
        .size(size, size)
        .named_semantics(plico_renderer::SemanticRole::ProgressBar, &label)
        .show(ui);
}

fn paint_step_ring(
    &(steps, progress, fill, track, gap_factor): &(u16, f32, crate::Color, crate::Color, f32),
    frame: crate::widgets::CanvasFrame,
    drawing: &mut plico::drawing::Drawing,
) -> bool {
    use kurbo::{Arc, Cap, Point, Vec2};
    use std::f64::consts::{FRAC_PI_2, TAU};
    let center = Point::new(
        f64::from(frame.size.width) * 0.5,
        f64::from(frame.size.height) * 0.5,
    );
    let radius = center.x.min(center.y) - 2.4;
    if radius <= 0. {
        return false;
    }
    let stride = TAU / f64::from(steps);
    let gap = (7. / radius).min(stride * 0.32) * f64::from(gap_factor);
    for index in 0..steps {
        let angle = -FRAC_PI_2 + stride * f64::from(index) + gap * 0.5;
        let arc = |portion| {
            Arc::new(
                center,
                Vec2::new(radius, radius),
                angle,
                (stride - gap) * portion,
                0.,
            )
        };
        drawing.stroke_arc(arc(1.), track, 1., 4.2, Cap::Round);
        let filled = (f64::from(progress) * f64::from(steps) - f64::from(index)).clamp(0., 1.);
        if filled > 0. {
            drawing.stroke_arc(arc(filled), fill, 1., 4.2, Cap::Round);
        }
    }
    false
}
