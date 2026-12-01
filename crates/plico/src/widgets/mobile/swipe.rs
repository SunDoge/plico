//! Revealable row actions from MyGO ui/mobile/swipe.go (MIT, 2b2ff53d).
use super::drag::{DragAxis, DragBounds, DragMotion};
use crate::{GridLine, prelude::*};

/// Description of an 80-point action on one side of the row.
#[derive(Clone, Copy, Default)]
pub struct SwipeAction<'a> {
    pub label: &'a str,
    pub color: Option<Color>,
    pub destructive: bool,
}

#[derive(Clone, Copy, Default)]
pub struct SwipeOptions<'a> {
    pub leading: &'a [SwipeAction<'a>],
    pub trailing: &'a [SwipeAction<'a>],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeSelection {
    Leading(usize),
    Trailing(usize),
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct SwipeState {
    offset: f32,
    open: bool,
}

impl SwipeState {
    pub fn close(&mut self) {
        *self = Self::default();
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
}

const ACTION_WIDTH: f32 = 80.;

#[component]
fn actions(
    cx: &mut UiContext,
    list: &[SwipeAction<'_>],
    end: bool,
    exposed: f32,
) -> Option<SwipeSelection> {
    let mut activated = None;
    if !list.is_empty() {
        row(cx)
            .grid_column(GridLine::Line(1), GridLine::Auto)
            .grid_row(GridLine::Line(1), GridLine::Auto)
            .align_self(Align::Stretch)
            .align(Align::Stretch)
            .justify_self(if end { Align::End } else { Align::Start })
            .children(|cx| {
                for (i, action) in list.iter().enumerate() {
                    // The trailing action farthest from the row face is revealed first.
                    let from_edge = if end { list.len() - 1 - i } else { i };
                    let visible = exposed > ACTION_WIDTH * from_edge as f32;
                    let bg = action.color.unwrap_or(if action.destructive {
                        Color::Danger
                    } else {
                        Color::Accent
                    });
                    if button_base(cx, action.label)
                        .key(i)
                        .disabled(!visible)
                        .semantic_hidden(!visible)
                        .tab_stop(visible)
                        .width(ACTION_WIDTH)
                        .shrink(0.)
                        .align(Align::Center)
                        .justify(Justify::Center)
                        .background(bg)
                        .children(|cx| {
                            text(cx, action.label)
                                .font_size(14)
                                .color(Color::Literal(0xffffff));
                        })
                        .clicked()
                    {
                        activated = Some(if end {
                            SwipeSelection::Trailing(i)
                        } else {
                            SwipeSelection::Leading(i)
                        });
                    }
                }
            });
    }
    activated
}

/// Slide the content to reveal its leading or trailing actions. Activating an action
/// returns its side and index and closes the row. Pass state to retain it across unmounts.
#[component]
pub fn swipe_row(
    cx: &mut UiContext,
    state: Option<&mut SwipeState>,
    options: SwipeOptions<'_>,
    content: impl FnOnce(&mut UiContext),
) -> Option<SwipeSelection> {
    let local = cx.state(SwipeState::default);
    let motion = cx.state(DragMotion::default);
    let offset = cx.state(|| 0_f32);
    let mut stored = local.get();
    let local_state = state.is_none();
    let state = state.unwrap_or(&mut stored);
    let sign = if cx.inherited.layout.direction == Direction::Rtl {
        -1.
    } else {
        1.
    };
    let mut activated = None;
    grid(cx)
        .grid_columns([fr(1.)])
        .clip(true)
        .width_percent(100.)
        .children(|cx| {
            let width = cx.layout_size().map_or(0., |size| size[0]);
            let exposed = (offset.get() * sign).clamp(-width, width);
            let leading = actions(cx, options.leading, false, exposed);
            let trailing = actions(cx, options.trailing, true, -exposed);
            activated = leading.or(trailing);
            if activated.is_some() {
                state.close();
            }
            let leading_offset = sign * options.leading.len() as f32 * ACTION_WIDTH;
            let trailing_offset = -sign * options.trailing.len() as f32 * ACTION_WIDTH;
            column(cx)
                .grid_column(GridLine::Line(1), GridLine::Auto)
                .grid_row(GridLine::Line(1), GridLine::Auto)
                .width_percent(100.)
                .background(Color::Surface)
                .translate(offset.get(), 0.)
                .pointer_drag_axis(crate::SplitAxis::Horizontal)
                .children(|cx| {
                    let mut driver = motion.get();
                    let mut target = sign * state.offset;
                    let shown = driver.update(
                        cx,
                        DragAxis::Horizontal,
                        &mut target,
                        [
                            leading_offset.min(trailing_offset),
                            leading_offset.max(trailing_offset),
                        ],
                        DragBounds::Elastic(width),
                        |projected| {
                            [0., trailing_offset, leading_offset]
                                .into_iter()
                                .min_by(|a, b| {
                                    (projected - a).abs().total_cmp(&(projected - b).abs())
                                })
                                .unwrap_or(0.)
                        },
                    );
                    state.offset = target * sign;
                    if driver.at_rest() {
                        state.open = state.offset != 0.;
                    }
                    motion.commit(driver);
                    offset.set(shown);
                    content(cx);
                });
        });
    if local_state {
        local.commit(stored);
    }
    activated
}
