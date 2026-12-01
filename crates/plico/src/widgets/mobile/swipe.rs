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
fn actions(cx: &mut UiContext, list: &[SwipeAction<'_>], end: bool) -> Option<SwipeSelection> {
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
                    let bg = action.color.unwrap_or(if action.destructive {
                        Color::Danger
                    } else {
                        Color::Accent
                    });
                    if button_base(cx, action.label)
                        .key(i)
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
    let offset = cx.state(|| 0.);
    let mut stored = local.get();
    let local_state = state.is_none();
    let state = state.unwrap_or(&mut stored);
    let mut activated = None;
    grid(cx)
        .grid_columns([fr(1.)])
        .clip(true)
        .width_percent(100.)
        .children(|cx| {
            let leading = actions(cx, options.leading, false);
            let trailing = actions(cx, options.trailing, true);
            activated = leading.or(trailing);
            if activated.is_some() {
                state.close();
            }
            let lo = -(options.trailing.len() as f32) * ACTION_WIDTH;
            let hi = options.leading.len() as f32 * ACTION_WIDTH;
            column(cx)
                .grid_column(GridLine::Line(1), GridLine::Auto)
                .grid_row(GridLine::Line(1), GridLine::Auto)
                .width_percent(100.)
                .background(Color::Surface)
                .translate(offset.get(), 0.)
                .pointer_drag_axis(crate::SplitAxis::Horizontal)
                .children(|cx| {
                    let mut driver = motion.get();
                    let dimension = cx.layout_size().map_or(0., |s| s[0]);
                    let shown = driver.update(
                        cx,
                        DragAxis::Horizontal,
                        &mut state.offset,
                        [lo, hi],
                        DragBounds::Elastic(dimension),
                        |projected| {
                            [0., lo, hi]
                                .into_iter()
                                .min_by(|a, b| {
                                    (projected - a).abs().total_cmp(&(projected - b).abs())
                                })
                                .unwrap_or(0.)
                        },
                    );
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
