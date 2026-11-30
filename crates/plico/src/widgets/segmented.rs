//! Segmented controls follow MyGO's `ui/toggle.go`.
use crate::{ButtonBase, Key, Layout, Response, WidgetRole, prelude::*, ui::ButtonContext};

/// A themed segmented control with intrinsic widths.
#[track_caller]
pub fn segmented(cx: &mut UiContext<'_>, selected: &mut usize, labels: &[&str]) -> bool {
    segmented_control(cx, selected, labels).changed()
}

/// Configure a themed segmented control before declaring its labels.
pub fn segmented_control<'u, 'e, 's, 't>(
    cx: &'u mut UiContext<'e>,
    selected: &'s mut usize,
    labels: &'t [&'t str],
) -> Segmented<'u, 'e, 's, 't> {
    Segmented {
        base: SegmentedTrack::new(
            super::togglebutton::segment_track(cx),
            selected,
            labels.len(),
        ),
        labels,
    }
}

/// Configure an unstyled segmented track and declare custom segments in it.
pub fn segmented_base<'u, 'e, 's>(
    cx: &'u mut UiContext<'e>,
    selected: &'s mut usize,
    count: usize,
) -> SegmentedTrack<'u, 'e, 's> {
    SegmentedTrack::new(row(cx).shrink(0.), selected, count)
}

#[must_use = "call changed to declare the themed segmented control"]
pub struct Segmented<'u, 'e, 's, 't> {
    base: SegmentedTrack<'u, 'e, 's>,
    labels: &'t [&'t str],
}

impl ImplicitKey for Segmented<'_, '_, '_, '_> {
    fn key_of(&self) -> Key {
        self.base.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.base = self.base.set_key(key);
        self
    }
}

impl Segmented<'_, '_, '_, '_> {
    pub fn label(mut self, label: &str) -> Self {
        self.base = self.base.label(label);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.base = self.base.track(|track| track.disabled(disabled));
        self
    }

    pub fn direction(mut self, direction: Direction) -> Self {
        self.base = self.base.track(|track| track.direction(direction));
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.base = self.base.width(width);
        self
    }

    /// Fill the parent and share the inner width equally among all segments.
    /// Set `width` afterwards to distribute a specific width.
    pub fn fill_equally(mut self) -> Self {
        self.base = self.base.fill_equally();
        self
    }

    pub fn changed(self) -> bool {
        self.base.children(|cx, segments| {
            for (index, &label) in self.labels.iter().enumerate() {
                let selected = segments.selected() == index;
                segments
                    .segment(cx, index, label)
                    .style(|button| button.segment(selected))
                    .children(|cx| {
                        text(cx, label)
                            .min_width(0.)
                            .ellipsis(true)
                            .semantic_hidden();
                    });
            }
        })
    }
}

#[must_use = "call children to declare the segmented track"]
pub struct SegmentedTrack<'u, 'e, 's> {
    layout: Layout<'u, 'e>,
    selected: &'s mut usize,
    count: usize,
    equal: bool,
}

impl<'u, 'e, 's> SegmentedTrack<'u, 'e, 's> {
    fn new(layout: Layout<'u, 'e>, selected: &'s mut usize, count: usize) -> Self {
        Self {
            layout: layout
                .semantic_role(WidgetRole::RadioGroup)
                .focus_group(FocusAxis::BothRoving)
                .selection_follows_focus(true),
            selected,
            count,
            equal: false,
        }
    }

    /// Customize the track's layout and appearance.
    pub fn track(mut self, configure: impl FnOnce(Layout<'u, 'e>) -> Layout<'u, 'e>) -> Self {
        self.layout = configure(self.layout);
        self
    }

    pub fn label(self, label: &str) -> Self {
        self.track(|layout| layout.aria_label(label))
    }

    pub fn width(self, width: impl Into<Length>) -> Self {
        self.track(|layout| layout.width(width))
    }

    /// Fill the available width and share it equally across the segments.
    pub fn fill_equally(mut self) -> Self {
        self.layout = self.layout.width(percent(100.));
        self.equal = true;
        self
    }

    /// Declare the segments and report a user selection change. The bound
    /// index is clamped for a nonempty track.
    pub fn children(self, build: impl FnOnce(&mut UiContext<'_>, &mut Segments<'_>)) -> bool {
        if self.count > 0 {
            *self.selected = (*self.selected).min(self.count - 1);
        }
        let before = *self.selected;
        let mut segments = Segments {
            selected: self.selected,
            count: self.count,
            equal: self.equal,
        };
        self.layout
            .children(|cx| {
                build(cx, &mut segments);
                let changed = before != *segments.selected;
                if changed {
                    cx.request_rebuild();
                }
                changed
            })
            .inner
    }
}

impl ImplicitKey for SegmentedTrack<'_, '_, '_> {
    fn key_of(&self) -> Key {
        self.layout.key_of()
    }

    fn set_key(mut self, key: Key) -> Self {
        self.layout = self.layout.set_key(key);
        self
    }
}

/// The current choice and segment constructor for a custom track.
pub struct Segments<'s> {
    selected: &'s mut usize,
    count: usize,
    equal: bool,
}

impl Segments<'_> {
    pub fn selected(&self) -> usize {
        *self.selected
    }

    pub fn segment<'a, 'u, 'e, 't>(
        &'a mut self,
        cx: &'u mut UiContext<'e>,
        index: usize,
        label: &'t str,
    ) -> Segment<'a, 'u, 'e, 't> {
        let button = radio_base(cx, label, index == *self.selected && index < self.count)
            .key(index)
            .disabled(index >= self.count)
            .align(Align::Center)
            .justify(Justify::Center);
        Segment {
            button,
            index,
            selected: self.selected,
            equal: self.equal,
        }
    }
}

/// A radio segment with caller-supplied content.
#[must_use = "call children to declare the segment"]
pub struct Segment<'s, 'u, 'e, 't> {
    button: ButtonBase<'u, 'e, 't>,
    index: usize,
    selected: &'s mut usize,
    equal: bool,
}

impl<'u, 'e, 't> Segment<'_, 'u, 'e, 't> {
    pub fn style(
        mut self,
        configure: impl FnOnce(ButtonBase<'u, 'e, 't>) -> ButtonBase<'u, 'e, 't>,
    ) -> Self {
        self.button = configure(self.button);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    pub fn children(mut self, build: impl FnOnce(&mut UiContext<'_>)) -> Response {
        if self.equal {
            self.button = self
                .button
                .distribute(ButtonContext::Segment { equal: true });
        }
        let response = self.button.children(build).response;
        if response.clicked() {
            *self.selected = self.index;
        }
        response
    }
}
