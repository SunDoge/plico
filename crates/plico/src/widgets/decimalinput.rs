//! MyGO DecimalInput port from ui/decimal.go at 74c3f26d8725e839a611e7ce0ef38388a906db20.
//! See third_party/mygo-LICENSE.

use crate::{TextBuffer, numeric::editor_steps, prelude::*};
use num_bigint::{BigInt, Sign};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    Invalid,
    Precision,
    Below,
    Above,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Limits {
    min: Option<BigInt>,
    max: Option<BigInt>,
    step: BigInt,
    scale: usize,
}

impl Limits {
    fn parse(min: &str, max: &str, step: &str) -> Self {
        let scale = step
            .trim()
            .split_once('.')
            .map_or(0, |(_, frac)| frac.len());
        let step = parse_decimal(step, scale)
            .ok()
            .filter(|step| step.sign() == Sign::Plus)
            .expect("decimal input step must be a positive decimal");
        let bound = |bound: &str| {
            (!bound.is_empty()).then(|| {
                parse_decimal(bound, scale)
                    .expect("decimal input bound must follow the step precision")
            })
        };
        let (min, max) = (bound(min), bound(max));
        assert!(
            !matches!((&min, &max), (Some(min), Some(max)) if min > max),
            "decimal input bounds are reversed"
        );
        Self {
            min,
            max,
            step,
            scale,
        }
    }

    fn range(&self, number: &BigInt) -> Result<(), Fault> {
        if self.min.as_ref().is_some_and(|min| number < min) {
            Err(Fault::Below)
        } else if self.max.as_ref().is_some_and(|max| number > max) {
            Err(Fault::Above)
        } else {
            Ok(())
        }
    }

    fn semantic_range(&self, value: Option<&BigInt>) -> crate::NumericTextRange {
        let approximate = |number: &BigInt| {
            format_decimal(number, self.scale)
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
        };
        crate::NumericTextRange {
            min: self.min.as_ref().and_then(approximate),
            max: self.max.as_ref().and_then(approximate),
            value: value.and_then(approximate),
        }
    }

    fn stepped(&self, value: Option<BigInt>, direction: i32) -> BigInt {
        let mut number = value.unwrap_or_default() + &self.step * direction;
        if let Some(min) = self.min.as_ref().filter(|min| number < **min) {
            number.clone_from(min);
        }
        if let Some(max) = self.max.as_ref().filter(|max| number > **max) {
            number.clone_from(max);
        }
        number
    }
}

#[derive(Clone)]
struct Entry {
    buffer: TextBuffer,
    shown: String,
    limits: Limits,
    fault: Option<Fault>,
    focused: bool,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.shown == other.shown
            && self.limits == other.limits
            && self.fault == other.fault
            && self.focused == other.focused
            && self.buffer.revision() == other.buffer.revision()
    }
}

impl std::fmt::Debug for Entry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DecimalEntry")
            .field("shown", &self.shown)
            .field("limits", &self.limits)
            .field("fault", &self.fault)
            .finish_non_exhaustive()
    }
}

impl Entry {
    fn sync(&mut self, value: &str) {
        self.shown = value.into();
        let (display, fault) = if value.trim().is_empty() {
            (value.into(), None)
        } else {
            match parse_decimal(value, self.limits.scale) {
                Ok(number) => (
                    format_decimal(&number, self.limits.scale),
                    self.limits.range(&number).err(),
                ),
                Err(fault) => (value.into(), Some(fault)),
            }
        };
        self.fault = fault;
        if !self.buffer.with_value(|text| text == display) {
            self.buffer.set(display.into());
        }
    }
}

/// Edits an exact, base-10 decimal without rounding. Give an empty string for
/// either unbounded limit. A valid edit updates the controlled value at once.
/// Invalid text stays in the field with an error until it is corrected.
/// Returns whether the numeric value changed, regardless of display spelling.
#[track_caller]
pub fn decimal_input(
    cx: &mut UiContext<'_>,
    label: &str,
    value: &mut String,
    min: &str,
    max: &str,
    step: &str,
) -> bool {
    let limits = Limits::parse(min, max, step);
    let state = cx.state(|| {
        let mut entry = Entry {
            buffer: TextBuffer::new(),
            shown: String::new(),
            limits: limits.clone(),
            fault: None,
            focused: false,
        };
        entry.sync(value);
        entry
    });
    let mut entry = state.get();
    if entry.shown != *value || entry.limits != limits {
        entry.limits = limits.clone();
        entry.sync(value);
    }
    let before = parse_decimal(value, limits.scale).ok();
    let metrics = cx.theme().metrics;
    let old_fault = entry.fault;
    let old_revision = entry.buffer.revision();
    let mut direction = 0_i32;
    let response = column(cx)
        .gap(metrics.space(1))
        .children(|cx| {
            let (editor, input) =
                row(cx)
                    .gap(metrics.space(1))
                    .shrink(0.)
                    .align(Align::Center)
                    .children(|cx| {
                        let input = text_input(cx, label, &entry.buffer)
                            .width(metrics.space(20))
                            .min_width(0.)
                            .shrink(1.)
                            .numeric_editor(limits.semantic_range(before.as_ref()));
                        let response = if old_fault.is_some() {
                            input.invalid()
                        } else {
                            input
                        }
                        .response_with_entity();
                        for (symbol, action, sign, bound) in [
                            ("−", "Decrease", -1, &limits.min),
                            ("+", "Increase", 1, &limits.max),
                        ] {
                            let at_limit = before.as_ref().zip(bound.as_ref()).is_some_and(
                                |(value, bound)| {
                                    if sign < 0 {
                                        value <= bound
                                    } else {
                                        value >= bound
                                    }
                                },
                            );
                            if button(cx)
                                .text(symbol)
                                .aria_label(format!("{action} {label}"))
                                .padding_y(metrics.space(1))
                                .padding_x(metrics.space(2))
                                .disabled(at_limit)
                                .clicked()
                            {
                                direction = sign;
                            }
                        }
                        response
                    })
                    .inner;
            let error = old_fault.map(|fault| {
                let message = match fault {
                    Fault::Invalid => "Enter a decimal number.".into(),
                    Fault::Precision if limits.scale == 0 => "Enter a whole number.".into(),
                    Fault::Precision => format!("Use at most {} decimal places.", limits.scale),
                    Fault::Below => format!(
                        "Enter at least {}.",
                        format_decimal(limits.min.as_ref().unwrap(), limits.scale)
                    ),
                    Fault::Above => format!(
                        "Enter at most {}.",
                        format_decimal(limits.max.as_ref().unwrap(), limits.scale)
                    ),
                };
                text(cx, message)
                    .color(Color::Danger)
                    .font_size(metrics.label_size)
                    .finish_entity()
            });
            cx.engine.set_semantic_description(editor, error);
            input
        })
        .inner;
    let mut current = before.clone();
    if response.changed() {
        let parsed = entry.buffer.with_value(|text| {
            if text.trim().is_empty() {
                Ok(None)
            } else {
                let number = parse_decimal(text, limits.scale)?;
                limits.range(&number)?;
                Ok(Some(number))
            }
        });
        match parsed {
            Ok(number) => {
                entry.fault = None;
                if let Some(number) = number {
                    *value = format_decimal(&number, limits.scale);
                    entry.shown.clone_from(value);
                    current = Some(number);
                }
            }
            Err(fault) => entry.fault = Some(fault),
        }
    }
    // Preserve order when a platform delivers several accessibility actions
    // together. Each action clamps independently, including at a bound.
    let mut stepped = direction != 0;
    if stepped {
        current = Some(limits.stepped(current, direction));
    }
    for direction in editor_steps(&entry.buffer, response) {
        current = Some(limits.stepped(current, direction));
        stepped = true;
    }
    if stepped {
        *value = format_decimal(current.as_ref().expect("stepped decimal"), limits.scale);
        entry.sync(value);
    } else if entry.focused && !response.focused() && entry.fault.is_none() {
        entry.sync(value);
    }
    entry.focused = response.focused();
    if old_fault != entry.fault || before != current || old_revision != entry.buffer.revision() {
        cx.request_rebuild();
    }
    state.set(entry);
    before != current
}

fn parse_decimal(text: &str, scale: usize) -> Result<BigInt, Fault> {
    let text = text.trim();
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty() && fraction.is_empty() {
        return Err(Fault::Invalid);
    }
    if whole.contains(',')
        && whole.split(',').enumerate().any(|(index, group)| {
            group.is_empty() || group.len() > 3 || index > 0 && group.len() != 3
        })
    {
        return Err(Fault::Invalid);
    }
    let whole_digits = whole.bytes().filter(|digit| *digit != b',');
    if !whole_digits
        .clone()
        .chain(fraction.bytes())
        .all(|digit| digit.is_ascii_digit())
    {
        return Err(Fault::Invalid);
    }
    let (fraction, excess) = fraction.split_at(fraction.len().min(scale));
    if excess.bytes().any(|digit| digit != b'0') {
        return Err(Fault::Precision);
    }
    let digits = std::iter::once(b'0')
        .chain(whole_digits)
        .chain(fraction.bytes())
        .chain(std::iter::repeat_n(b'0', scale - fraction.len()))
        .collect::<Vec<_>>();
    let number = BigInt::parse_bytes(&digits, 10).ok_or(Fault::Invalid)?;
    Ok(if text.starts_with('-') {
        -number
    } else {
        number
    })
}

fn format_decimal(number: &BigInt, scale: usize) -> String {
    let mut digits = number.magnitude().to_str_radix(10);
    if scale > 0 {
        if digits.len() <= scale {
            digits = format!("{:0>width$}", digits, width = scale + 1);
        }
        digits.insert(digits.len() - scale, '.');
    }
    if number.sign() == Sign::Minus {
        digits.insert(0, '-');
    }
    digits
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Engine, Entity, InputEdit, InputNavigation};

    fn named(engine: &Engine, entity: Entity, label: &str) -> Option<Entity> {
        let node = engine.node(entity)?;
        if node.text == label {
            Some(entity)
        } else {
            node.children
                .iter()
                .find_map(|child| named(engine, *child, label))
        }
    }

    fn frame(engine: &mut Engine, value: &mut String) -> bool {
        let mut changed = false;
        engine
            .frame_declarations(|cx| {
                changed = decimal_input(cx, "Amount", value, "0", "", "0.01");
            })
            .unwrap();
        changed
    }

    #[test]
    fn decimal_groups_and_precision_match_mygo() {
        for (text, expected) in [
            ("-123,456.0700", "-123456.07"),
            (" +.5 ", "0.50"),
            ("-0.000", "0.00"),
            (
                "9999999999999999999999999999999.99",
                "9999999999999999999999999999999.99",
            ),
        ] {
            assert_eq!(
                format_decimal(&parse_decimal(text, 2).unwrap(), 2),
                expected
            );
        }
        assert_eq!(parse_decimal("1,50", 2), Err(Fault::Invalid));
        assert_eq!(parse_decimal("1.005", 2), Err(Fault::Precision));
        assert_eq!(parse_decimal(".0", 0), Ok(BigInt::from(0)));
    }

    #[test]
    fn external_value_replaces_invalid_draft_and_equivalent_spelling_is_not_a_change() {
        let mut engine = Engine::default();
        let mut value = "1234.50".to_owned();
        frame(&mut engine, &mut value);
        let input = named(&engine, engine.root(), "Amount").unwrap();
        let buffer = engine.input(input).unwrap().0.clone();
        engine.set_focused(Some(input));
        frame(&mut engine, &mut value);
        buffer.set("1,234.500".to_owned().into());
        assert!(!frame(&mut engine, &mut value));
        assert_eq!(value, "1234.50");
        buffer.set("-2".to_owned().into());
        assert!(!frame(&mut engine, &mut value));
        frame(&mut engine, &mut value);
        assert!(named(&engine, engine.root(), "Enter at least 0.00.").is_some());
        value = "55.50".into();
        assert!(!frame(&mut engine, &mut value));
        assert_eq!(buffer.text().as_deref(), Some("55.50"));
        assert!(named(&engine, engine.root(), "Enter at least 0.00.").is_none());
    }

    #[test]
    fn invalid_text_survives_blur_and_buttons_step_exactly() {
        let mut engine = Engine::default();
        let mut value = "9007199254740992.01".to_owned();
        assert!(!frame(&mut engine, &mut value));
        let input = named(&engine, engine.root(), "Amount").unwrap();
        let buffer = engine.input(input).unwrap().0.clone();
        engine.set_focused(Some(input));
        frame(&mut engine, &mut value);
        buffer.set("1.005".to_owned().into());
        assert!(!frame(&mut engine, &mut value));
        engine.set_focused(None);
        assert!(!frame(&mut engine, &mut value));
        assert_eq!(buffer.text().as_deref(), Some("1.005"));
        assert!(named(&engine, engine.root(), "Use at most 2 decimal places.").is_some());
        assert_eq!(value, "9007199254740992.01");

        let increase = named(&engine, engine.root(), "Increase Amount").unwrap();
        engine.queue_click(increase);
        assert!(frame(&mut engine, &mut value));
        assert_eq!(value, "9007199254740992.02");
        assert_eq!(buffer.text().as_deref(), Some("9007199254740992.02"));

        engine.set_focused(Some(input));
        frame(&mut engine, &mut value);
        buffer.set("1,234.5".to_owned().into());
        assert!(frame(&mut engine, &mut value));
        assert_eq!(value, "1234.50");
        assert_eq!(buffer.text().as_deref(), Some("1,234.5"));
        buffer.edit(InputEdit::Navigate(InputNavigation::Previous));
        assert!(frame(&mut engine, &mut value));
        assert_eq!(value, "1234.51");
    }
}
