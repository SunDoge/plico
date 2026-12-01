//! Page navigation follows MyGO ui/list.go at 2b2ff53df70eea8fe5edf74e05b941e6e44cb4dc.
//! See licenses/MyGo-MIT.txt.
use super::SnapGeometry;

pub(crate) struct ListPage {
    owner: crate::Entity,
    geometry: SnapGeometry,
    offset: f32,
    height: f32,
}

impl ListPage {
    pub(super) fn variable(
        owner: crate::Entity,
        state: std::rc::Rc<std::cell::RefCell<super::VariableListState>>,
        offset: f32,
        height: f32,
    ) -> Self {
        Self {
            owner,
            geometry: SnapGeometry::Variable(state),
            offset,
            height,
        }
    }

    pub(crate) fn fixed(
        owner: crate::Entity,
        count: usize,
        stride: f32,
        offset: f32,
        height: f32,
    ) -> Self {
        Self {
            owner,
            geometry: SnapGeometry::Fixed { count, stride },
            offset,
            height,
        }
    }

    pub(crate) fn scroll(&self, cx: &mut crate::UiContext<'_>, down: bool) {
        let extent = match &self.geometry {
            SnapGeometry::Fixed { count, stride } => *count as f32 * *stride,
            SnapGeometry::Variable(state) => {
                let heights = &mut state.borrow_mut().heights;
                heights.top(heights.count) as f32
            }
        };
        let [offset, height] = cx
            .engine
            .scroll_viewport(self.owner)
            .unwrap_or([self.offset, self.height]);
        let step = (height - 40.).max(height / 2.);
        let delta = if down { step } else { -step };
        let target = (offset + delta).clamp(0., (extent - height).max(0.));
        if target != offset {
            cx.engine.scroll_requests.insert(self.owner, target);
            cx.engine.set_scroll_viewport(self.owner, target, height);
        }
    }

    pub(crate) fn target(
        &self,
        current: Option<usize>,
        down: bool,
        count: usize,
        selectable: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let Some(at) = current.filter(|&i| i < count && self.height > 0.) else {
            return (0..count).find(|&i| selectable(i));
        };
        let offset = f64::from(self.offset);
        let height = f64::from(self.height);
        let last_y = (offset + height).next_down();
        let delta = if down { height } else { -height };
        let target = match &self.geometry {
            SnapGeometry::Fixed { stride, .. } => {
                let stride = f64::from(*stride);
                let row = |y: f64| (y / stride).floor() as usize;
                page(at, down, row(offset), row(last_y), || {
                    row(at as f64 * stride + delta)
                })
            }
            SnapGeometry::Variable(state) => {
                let heights = &mut state.borrow_mut().heights;
                let first = heights.row_at(offset);
                let last = heights.row_at(last_y);
                page(at, down, first, last, || {
                    let y = heights.top(at);
                    heights.row_at(y + delta)
                })
            }
        }
        .min(count - 1);
        if down {
            (target..count)
                .find(|&i| selectable(i))
                .or_else(|| (0..target).rfind(|&i| selectable(i)))
        } else {
            (0..=target)
                .rfind(|&i| selectable(i))
                .or_else(|| (target + 1..count).find(|&i| selectable(i)))
        }
    }
}

fn page(
    at: usize,
    down: bool,
    first: usize,
    last: usize,
    by_height: impl FnOnce() -> usize,
) -> usize {
    if down && at >= first && at < last {
        last
    } else if !down && at > first && at <= last {
        first
    } else {
        by_height()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_view_edges_exclude_rows_touching_the_outside_and_page_an_offscreen_caret() {
        let geometry = ListPage::fixed(crate::Entity::default(), 12, 20., 40., 60.);
        assert_eq!(geometry.target(Some(2), true, 12, |_| true), Some(4));
        assert_eq!(geometry.target(Some(4), false, 12, |_| true), Some(2));
        assert_eq!(geometry.target(Some(4), true, 12, |_| true), Some(7));
        assert_eq!(geometry.target(Some(10), false, 12, |_| true), Some(7));
    }

    #[test]
    fn missing_cursor_boundary_headers_and_an_empty_list() {
        let geometry = ListPage::fixed(crate::Entity::default(), 6, 24., 0., 72.);
        let items = |i| (1..4).contains(&i);
        assert_eq!(geometry.target(None, false, 6, items), Some(1));
        assert_eq!(geometry.target(Some(0), false, 6, items), Some(1));
        assert_eq!(geometry.target(Some(3), true, 6, items), Some(3));
        assert_eq!(geometry.target(Some(3), true, 6, |_| false), None);
        assert_eq!(geometry.target(None, true, 0, |_| true), None);
    }

    #[test]
    fn page_scrolling_keeps_one_line_and_stops_at_the_last_pixel() {
        let mut engine = crate::Engine::default();
        let owner = engine.root();
        let geometry = ListPage::fixed(owner, 9, 30., 0., 120.);
        for (down, expected) in [
            (true, Some(80.)),
            (true, Some(150.)),
            (true, None),
            (false, Some(70.)),
        ] {
            engine.frame(|cx| geometry.scroll(cx, down)).unwrap();
            assert_eq!(engine.take_scroll_requests().get(&owner).copied(), expected);
        }
    }
}
