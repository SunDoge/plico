# plico-text

Paragraph contracts and desktop text services for Plico. The default build exposes
font assets, styled UTF-8 requests, paragraph metrics, selection and caret
geometry, decoration geometry and a height index for long documents. It has no
dependency on a renderer, UI tree or window host.

Enable `system` for the host platform's native services.

| Target | API | Implementation |
| --- | --- | --- |
| Linux | `text::SystemText`, `text::atlas::LayoutContext` | Pango, Cairo and FreeType |
| macOS | `macos_text` | CoreText and CoreGraphics |
| Windows | `windows_text` | DirectWrite |

The optional `vertical-text` feature exposes `vertical::Engine` for vertical-rl.
See [native text](../../docs/native-text.md) for build prerequisites and examples.

## Desktop paragraph API

```rust
use plico_text::{ParagraphError, ParagraphRequest, TextSystem};

fn main() -> Result<(), ParagraphError> {
    let mut system = TextSystem::new()?;
    let mut request = ParagraphRequest::new("Hello 世界", 16.);
    request.width = Some(240.);
    let paragraph = system.layout(request)?;
    let index = paragraph.hit_test(20., 8.);
    println!("{:?} {:?}", paragraph.metrics().width, paragraph.caret_rect(index));
    Ok(())
}
```

Keep the returned `NativeParagraph` on the UI thread. Geometry uses logical
pixels and text positions use UTF-8 byte offsets. Clones of `TextSystem` share
fonts, layout and raster caches while tracking device scale independently.
The platform modules above expose lower-level services.

Standalone layout returns a `ParagraphError` if the native backend cannot
handle a request. Plico's renderer wraps this with
`TextContext::shape_paragraph` and falls back to Parley for that paragraph.
The wgpu host handles upload and compositing.
