//! Bounded, newest-first issue history following MyGO ui/diagnostics.go at 2b2ff53d.
use crate::{Engine, FrameError, prelude::*};

impl Engine {
    pub(crate) fn record_declaration_issue(&mut self, error: FrameError) {
        const LIMIT: usize = 50;
        if self.declaration_issues.contains(&error) {
            return;
        }
        if self.declaration_issues.len() == LIMIT {
            self.declaration_issues.pop_front();
        }
        self.declaration_issues.push_back(error);
    }
}

#[component]
#[rustfmt::skip]
pub(super) fn panel(cx: &mut UiContext) {
    column(cx).grow(1.).min_height(0.).scroll_y(true) + |cx| {
        if cx.engine.declaration_issues.is_empty() {
            text(cx, "No issues so far.").padding(12).font_size(11).color(Color::Muted);
        }
        for index in (0..cx.engine.declaration_issues.len()).rev() {
            let error = cx.engine.declaration_issues[index];
            let message = error.to_string();
            cx.keyed(crate::macro_support::site_id(&message, 0), |cx| {
                row(cx).selectable(true).gap(8).padding_x(10).padding_y(8) + |cx| {
                    text(cx, "⚠").unselectable().color(Color::Warning);
                    text(cx, &message).font_size(12).grow(1.).min_width(0.);
                };
                separator(cx);
            });
        }
    };
}
