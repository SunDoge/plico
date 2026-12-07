//! A deterministic incoming reply: no network connection or async runtime required.
use plico_markdown::{AnchorBlock, BlockKind, Document, Stream};
use std::time::Duration;

mod retained;

pub const REPLY: &str = "# A small interface, in motion\n\n> [!NOTE]\n> A good streaming reply should feel **calm and readable**, even when the network delivers a sudden burst. This paragraph keeps *emphasis* and `inline code` inside one shaped text node. [^reveal]\n\n[Go to the end](#%5Estream-end) · [Email example](mailto:hello@example.org?subject=Markdown)\n\n## Built for real text\n\n中文也可以逐步显示。组合字符 e\u{301} 和 emoji 👩‍💻 会以完整的字素显示，而不是拆成几个闪烁的字符。\n\n| [Check](https://commonmark.org/ \"CommonMark specification\") | During reveal | Samples |\n| :--- | :---: | ---: |\n| Paragraph layout | Stable | 6 |\n| **Unicode** boundaries | Preserved | 128 |\n| `inline code` | Preserved | 42 |\n\n- [x] Keep earlier paragraphs in place.\n- [ ] Let new content arrive at a steady pace.\n- Stop following when the reader scrolls up.\n\n```rust\nfn reply(ui: &mut Ui<'_>, message: &mut Stream) {\n    message.show_retained(ui, None, None, |_| {}, |_| {});\n}\n```\n\n> ## When the stream ends\n>\n> The ~~first draft~~ edited reply keeps revealing until it catches up. The interface then rests: no background animation loop.\n\nYou can replay this answer, pause its arrival, or deliver the rest in one burst.\n\n[^reveal]: The host clock delivers complete graphemes.\n";

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Chat {
    pub stream: Stream,
    sent: usize,
    last: Option<Duration>,
    elapsed: Duration,
    pub paused: bool,
    pub follow: bool,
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
}

fn reference_preview(destination: &str) -> Option<String> {
    (destination == "https://commonmark.org/")
        .then(|| format!("CommonMark specification\n{destination}"))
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
