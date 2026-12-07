//! A deterministic incoming reply: no network connection or async runtime required.
use plico::prelude::*;
use plico_markdown::{
    AnchorBlock, BlockKind, Document, LinkHandlers, LinkPreviewContent, RevealUnit, Stream,
    ViewOptions,
};
use std::time::Duration;

mod retained;

pub const REPLY: &str = "# A small interface, in motion\n\n> [!NOTE]\n> A good streaming reply should feel **calm and readable**, even when the network delivers a sudden burst. This paragraph keeps *emphasis* and `inline code` inside one shaped text node. [^reveal]\n\n[Go to the end](#%5Estream-end) · [Email example](mailto:hello@example.org?subject=Markdown)\n\n## Built for real text\n\n中文也可以逐步显示。组合字符 e\u{301} 和 emoji 👩‍💻 会以完整的字素显示，而不是拆成几个闪烁的字符。\n\n| [Check](https://commonmark.org/ \"CommonMark specification\") | During reveal | Samples |\n| :--- | :---: | ---: |\n| Paragraph layout | Stable | 6 |\n| **Unicode** boundaries | Preserved | 128 |\n| `inline code` | Preserved | 42 |\n\n- [x] Keep earlier paragraphs in place.\n- [ ] Let new content arrive at a steady pace.\n- Stop following when the reader scrolls up.\n\n```rust\nfn reply(cx: &mut UiContext, message: &mut Stream) {\n    message.show(cx);\n}\n```\n\n> ## When the stream ends\n>\n> The ~~first draft~~ edited reply keeps revealing until it catches up. The interface then rests: no background animation loop.\n\nYou can replay this answer, pause its arrival, or deliver the rest in one burst.\n\n[^reveal]: The host clock delivers complete graphemes.\n";

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Chat {
    pub stream: Stream,
    sent: usize,
    last: Option<Duration>,
    elapsed: Duration,
    pub paused: bool,
    pub follow: bool,
    previous_offset: f32,
    previous_shown: usize,
    mode: usize,
    #[serde(skip)]
    pub(crate) open_url: Option<String>,
}
impl Default for Chat {
    fn default() -> Self {
        Self {
            stream: Stream::default(),
            sent: 0,
            last: None,
            elapsed: Duration::ZERO,
            paused: false,
            follow: true,
            previous_offset: 0.,
            previous_shown: 0,
            mode: 0,
            open_url: None,
        }
    }
}
impl Chat {
    pub fn burst(&mut self) {
        self.stream.push(&REPLY[self.sent..]);
        self.sent = REPLY.len();
        self.stream.finish();
    }
    fn advance_arrival(&mut self, now: Duration) {
        if let Some(last) = self.last
            && !self.paused
        {
            self.elapsed += now.saturating_sub(last);
        }
        self.last = Some(now);
        if !self.paused && self.sent < REPLY.len() {
            // Uneven 120ms batches stand in for network delivery. One append per frame.
            let target = ((self.elapsed.as_millis() / 120 + 1) as usize * 23).min(REPLY.len());
            let mut end = target.max(self.sent);
            while end < REPLY.len() && !REPLY.is_char_boundary(end) {
                end += 1;
            }
            self.stream.push(&REPLY[self.sent..end]);
            self.sent = end;
            if self.sent == REPLY.len() {
                self.stream.finish();
            }
        }
    }
    #[component]
    #[rustfmt::skip]
    pub fn show(&mut self, cx: &mut UiContext) {
        let l = cx.localizer();
        let now = cx.now();
        let mut resume_follow = false;
        self.advance_arrival(now);
        text(cx, l.text("markdown-chat", "Markdown chat")).font_size(28).weight(750);
        text(
            cx,
            l.text("a-reply-that-arrives-at-its-own-pace", "A reply that arrives at its own pace."),
        ).color(Color::Muted);
        row(cx).gap(8).wrap(true).align(Align::Center) + |cx| {
            if button(cx).text(l.text("replay", "Replay")).primary().clicked() {
                *self = Self::default();
            }
            if button(cx).text(if self.paused { "Resume" } else { "Pause arrival" }).clicked() {
                self.paused = !self.paused;
            }
            if button(cx).text(l.text("send-remaining", "Send remaining")).disabled(self.sent == REPLY.len())
                .clicked()
            {
                self.burst();
            }
            checkbox(cx, l.text("reduce-motion", "Reduce motion"), &mut self.stream.reduced_motion);
        };
        row(cx).gap(12).align(Align::Center).wrap(true) + |cx| {
            segmented(cx, &mut self.mode, &["Character", "Word", "Line", "At once"]);
            self.stream.unit = [
                RevealUnit::Character,
                RevealUnit::Word,
                RevealUnit::Line,
                RevealUnit::AtOnce,
            ][self.mode];
            resume_follow =
                checkbox(cx, l.text("follow-reply", "Follow reply"), &mut self.follow).response().changed()
                    && self.follow;
        };
        separator(cx);
        column(cx).height(0.).grow(1.).scroll_y(true).gap(20).padding(16).padding_right(24).radius(14.)
            .background(Color::Surface) + |cx|
        {
            if let Some([offset, _]) = cx.scroll_viewport() {
                if !resume_follow && offset < self.previous_offset {
                    self.follow = false;
                }
                self.previous_offset = offset;
            }
            column(cx).padding(14).radius(12.).background(Color::Panel).gap(6) + |cx| {
                text(cx, "YOU").font_size(10).weight(700).color(Color::Muted);
                text(cx, "What makes a streaming interface feel good?").font_size(16);
            };
            column(cx).gap(12).padding(4) + |cx| {
                row(cx).gap(8).align(Align::Center) + |cx| {
                    icon(cx, &crate::icons::SPARKLES).size(18., 18.);
                    text(cx, "PLICO").font_size(11).weight(700).color(Color::Muted);
                    badge(
                        cx,
                        if self.stream.is_receiving() {
                            "Receiving"
                        } else if self.stream.is_revealing() { "Revealing" } else { "Complete" },
                    );
                };
                let mut task_changes = Vec::new();
                self.stream.show_with_options(
                    cx,
                    ViewOptions {
                        links: LinkHandlers {
                            preview_content: Some(&reference_preview),
                            ..LinkHandlers::default()
                        },
                        on_task: Some(&mut |change| task_changes.push(change)),
                        anchor_block: Some(&reply_anchor),
                    },
                );
                for change in task_changes {
                    self.stream.apply_task(change);
                }
            };
            let shown = self.stream.shown().len();
            if self.follow && (shown != self.previous_shown || resume_follow) {
                cx.scroll_to_y(1_000_000.);
            }
            self.previous_shown = shown;
        };
        if !self.paused && self.sent < REPLY.len() {
            cx.request_animation_frame();
        }
    }
}

fn reference_preview(destination: &str) -> Option<LinkPreviewContent<'static>> {
    if destination != "https://commonmark.org/" {
        return None;
    }
    Some(Box::new(|cx, url| {
        let radius = f32::from(cx.theme().metrics.radius);
        column(cx)
            .padding(12)
            .gap(4)
            .radius(radius)
            .background(Color::Panel)
            .border(1., Color::Border)
            .children(|cx| {
                text(cx, "CommonMark specification").weight(700);
                text(cx, url).color(Color::Muted);
            });
    }))
}

fn reply_anchor<'doc>(document: &'doc Document, name: &str) -> Option<AnchorBlock<'doc>> {
    if name != "^stream-end" {
        return None;
    }
    document
        .blocks()
        .iter()
        .find(|block| {
            block.kind == BlockKind::Quote
                && block
                    .children
                    .first()
                    .is_some_and(|heading| heading.text == "When the stream ends")
        })
        .map(AnchorBlock::from)
}
