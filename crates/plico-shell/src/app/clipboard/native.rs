//! MIME conversion stays in the shell. The driver owns selection serials and pipes.
use super::{App, discovery, native_format};
use crate::{
    ClipboardContent, ClipboardImage, EffectCompletion, EffectErrorCode, EffectPayload,
    EffectRequest, EffectResult,
};
use image::{ImageDecoder, ImageFormat};
use plico_renderer::{
    UiEvent,
    transfer::{HTML, PNG, TEXT, URI_LIST, mime::preferred_text_offer},
};
use plico_window::{Clipboard, SelectionData};
use std::{cell::RefCell, collections::VecDeque, rc::Rc};

// Match the supported part of MyGO's native GDK image conversion without
// making the Wayland clipboard depend on GTK.
const IMAGE_OFFERS: [(&str, ImageFormat); 4] = [
    (PNG, ImageFormat::Png),
    ("image/jpeg", ImageFormat::Jpeg),
    ("image/pjpeg", ImageFormat::Jpeg),
    ("image/webp", ImageFormat::WebP),
];

pub(in crate::app) struct Client {
    transport: Rc<dyn Clipboard>,
    pending: VecDeque<Paste>,
}
struct Paste {
    client: Option<u64>,
    including_empty: bool,
    result: Rc<RefCell<Option<String>>>,
}

struct ImageOffer {
    mime: &'static str,
    format: ImageFormat,
    retain_original: bool,
}

fn outcome(result: Result<(), String>) -> EffectResult {
    match result {
        Ok(()) => EffectResult::Unit,
        Err(message) => EffectResult::Error {
            code: EffectErrorCode::PlatformFailure,
            message,
        },
    }
}
impl Client {
    pub(in crate::app) fn new(transport: Rc<dyn Clipboard>) -> Self {
        Self {
            transport,
            pending: Default::default(),
        }
    }
    pub(super) fn clear(&self) -> EffectResult {
        outcome(self.transport.clear_owned())
    }
    pub(super) fn write(&self, c: ClipboardContent) -> EffectResult {
        outcome(encode(c).and_then(|data| self.transport.write(data)))
    }
    pub(super) fn formats(&self) -> Vec<String> {
        let mut formats = discovery::portable(self.transport.formats(), "linux");
        if !formats.iter().any(|name| name == PNG)
            && formats
                .iter()
                .any(|name| IMAGE_OFFERS.iter().any(|(mime, _)| name == mime))
        {
            formats.push(PNG.into());
        }
        formats
    }
    fn read(&self, requested: Option<&[String]>, done: impl FnOnce(ClipboardContent) + 'static) {
        let offered = self.transport.formats();
        let mut types = Vec::new();
        if let Some((name, _)) = preferred_text_offer(offered.iter(), TEXT) {
            types.push(name.clone());
        }
        let mut image = None;
        if let Some(names) = requested {
            if let Some((name, _)) = preferred_text_offer(offered.iter(), HTML) {
                types.push(name.clone());
            }
            types.push(URI_LIST.to_owned());
            if let Some((mime, format)) = IMAGE_OFFERS
                .into_iter()
                .find(|(mime, _)| offered.iter().any(|name| name == mime))
            {
                types.push(mime.to_owned());
                image = Some(ImageOffer {
                    mime,
                    format,
                    retain_original: mime != PNG && names.iter().any(|name| name == mime),
                });
            }
            types.extend(
                names
                    .iter()
                    .filter_map(|n| native_format(n).map(str::to_owned)),
            );
        }
        types.sort_unstable();
        types.dedup();
        self.transport
            .read(types, Box::new(move |data| done(decode(data, image))));
    }
    pub(in crate::app) fn cancel_paste(&mut self) {
        self.pending.clear();
    }
    pub(in crate::app) fn retain_pastes_for(&mut self, focused: impl FnOnce() -> Option<u64>) {
        if !self.pending.is_empty() {
            let client = focused();
            self.pending.retain(|request| request.client == client);
        }
    }
    pub(in crate::app) fn paste(&mut self, client: Option<u64>, including_empty: bool) {
        let result = Rc::new(RefCell::new(None));
        self.pending.push_back(Paste {
            client,
            including_empty,
            result: result.clone(),
        });
        self.read(None, move |c| {
            result.replace(Some(c.text.unwrap_or_default()));
        });
    }
}

impl App {
    pub(in crate::app) fn defer_clipboard_read(&self, request: &EffectRequest) -> bool {
        let Some(selection) = &self.selection else {
            return false;
        };
        let names = match &request.payload {
            EffectPayload::ClipboardRead => None,
            EffectPayload::ClipboardReadContent => Some(&[][..]),
            EffectPayload::ClipboardReadFormats { formats } => Some(formats.as_slice()),
            _ => return false,
        };
        let text_only = names.is_none();
        let id = request.id;
        let op = request.payload.op();
        let tx = self.effect_completion_tx.clone();
        let wake = self.wake_callback.clone();
        selection.read(names, move |content| {
            let result = if text_only {
                EffectResult::ClipboardText(content.text)
            } else {
                EffectResult::ClipboardContent(content)
            };
            if tx.send(EffectCompletion { id, op, result }).is_ok()
                && let Some(wake) = wake
            {
                wake();
            }
        });
        true
    }

    pub(in crate::app) fn deliver_pastes(&mut self) -> bool {
        let mut changed = false;
        while let Some(selection) = &mut self.selection
            && let Some(front) = selection.pending.front()
        {
            let Some(text) = front.result.borrow_mut().take() else {
                break;
            };
            let deliver = (front.including_empty || !text.is_empty())
                && front.client == self.source.ime_state().map(|s| s.client_id);
            selection.pending.pop_front();
            if deliver {
                changed |= self.route_event(UiEvent::Paste(text)).request_redraw;
            }
        }
        changed
    }
}

fn encode(content: ClipboardContent) -> Result<SelectionData, String> {
    let mut data = content.formats;
    if data.keys().any(|name| native_format(name).is_none()) {
        return Err("Invalid clipboard format name".into());
    }
    if let Some(text) = content.text {
        data.insert(TEXT.into(), text.into_bytes());
    }
    if let Some(html) = content.html {
        data.insert(HTML.into(), html.into_bytes());
    }
    if !content.files.is_empty() {
        let mut uris = String::new();
        for path in content.files {
            let url = url::Url::from_file_path(path)
                .map_err(|_| "Expected an absolute clipboard file path")?;
            uris.push_str(url.as_str());
            uris.push_str("\r\n");
        }
        data.insert(URI_LIST.into(), uris.into_bytes());
    }
    if let Some(img) = content.image {
        use image::ImageEncoder;
        let len = (img.width as usize)
            .checked_mul(img.height as usize)
            .and_then(|n| n.checked_mul(4));
        if img.rgba.is_empty() || len != Some(img.rgba.len()) {
            return Err("Invalid clipboard RGBA dimensions".into());
        }
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                &img.rgba,
                img.width,
                img.height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| e.to_string())?;
        data.insert(PNG.into(), png);
    }
    Ok(data)
}

fn decode(mut data: SelectionData, image_offer: Option<ImageOffer>) -> ClipboardContent {
    let mut read_text = |kind| {
        let (name, encoding) = preferred_text_offer(data.keys(), kind)?;
        let name = name.clone();
        encoding.decode(data.remove(&name)?)
    };
    let text = read_text(TEXT);
    let html = read_text(HTML);
    let files = data
        .remove(URI_LIST)
        .and_then(|b| String::from_utf8(b).ok())
        .map(|s| {
            s.lines()
                .filter_map(|line| {
                    let url = url::Url::parse(line).ok()?;
                    url.to_file_path().ok()?.into_os_string().into_string().ok()
                })
                .collect()
        })
        .unwrap_or_default();
    let image = image_offer.and_then(|offer| {
        let image = decode_image(data.get(offer.mime)?, offer.format);
        if !offer.retain_original {
            data.remove(offer.mime);
        }
        image
    });
    ClipboardContent {
        text,
        html,
        files,
        image,
        formats: data,
    }
}

fn decode_image(bytes: &[u8], format: ImageFormat) -> Option<ClipboardImage> {
    const LIMIT: u64 = 64 * 1024 * 1024;
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(LIMIT);
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    // Check the converted RGBA allocation before decoding, including grayscale inputs.
    if u64::from(width) * u64::from(height) > LIMIT / 4 {
        return None;
    }
    limits.reserve(decoder.total_bytes()).ok()?;
    decoder.set_limits(limits).ok()?;
    let pixels = image::DynamicImage::from_decoder(decoder)
        .ok()?
        .into_rgba8();
    Some(ClipboardImage {
        width,
        height,
        rgba: pixels.into_raw(),
    })
}

#[test]
fn content_round_trip() {
    let c = ClipboardContent {
        text: Some("你好".into()),
        html: Some("<p>你好</p>".into()),
        files: vec!["/tmp/a #1 中文.txt".into()],
        image: Some(ClipboardImage {
            width: 1,
            height: 1,
            rgba: vec![10, 20, 30, 40],
        }),
        formats: [("application/x-note".into(), vec![1, 2, 3])].into(),
    };
    let offer = ImageOffer {
        mime: PNG,
        format: ImageFormat::Png,
        retain_original: false,
    };
    assert_eq!(decode(encode(c.clone()).unwrap(), Some(offer)), c);
}

#[test]
fn legacy_latin1_clipboard_text_decodes_without_overriding_utf8() {
    for mime in ["text/plain; charset=ISO-8859-1", "STRING"] {
        let traditional = (mime.into(), b"caf\xe9".to_vec());
        assert_eq!(
            decode([traditional.clone()].into(), None).text.as_deref(),
            Some("café")
        );
        assert_eq!(
            decode(
                [traditional, (TEXT.into(), "中文".as_bytes().to_vec())].into(),
                None
            )
            .text
            .as_deref(),
            Some("中文"),
        );
    }
}

#[test]
fn qualified_clipboard_html_and_text_use_the_declared_encoding() {
    let content = decode(
        [
            (TEXT.into(), b"bare".to_vec()),
            (
                "Text/Plain; CHARSET=\"UTF-8\"".into(),
                "你好".as_bytes().to_vec(),
            ),
            (
                "text/HTML; charset=ISO-8859-1".into(),
                b"<b>caf\xe9</b>".to_vec(),
            ),
        ]
        .into(),
        None,
    );
    assert_eq!(content.text.as_deref(), Some("你好"));
    assert_eq!(content.html.as_deref(), Some("<b>café</b>"));
}

#[test]
fn delayed_paste_is_discarded_even_when_keyboard_focus_returns() {
    use plico_renderer::{
        ClipboardRequest, EventResponse, FrameSource, ImeState, KeyEvent, KeyPhase,
    };
    use plico_window::SelectionRead;

    #[derive(Default)]
    struct DelayedClipboard(RefCell<VecDeque<SelectionRead>>);
    impl Clipboard for DelayedClipboard {
        fn read(&self, _: Vec<String>, complete: SelectionRead) {
            self.0.borrow_mut().push_back(complete);
        }
        fn formats(&self) -> Vec<String> {
            vec![TEXT.into()]
        }
        fn write(&self, _: SelectionData) -> Result<(), String> {
            Ok(())
        }
        fn clear_owned(&self) -> Result<(), String> {
            Ok(())
        }
    }
    #[derive(Default)]
    struct Editor {
        editor: u64,
        pastes: Rc<RefCell<Vec<String>>>,
    }
    impl FrameSource for Editor {
        fn base_color(&self) -> peniko::Color {
            peniko::Color::BLACK
        }

        fn ime_state(&self) -> Option<ImeState> {
            Some(ImeState {
                client_id: self.editor,
                cursor_area: [0.; 4],
                surrounding_text: String::new(),
                surrounding_cursor: 0,
                surrounding_anchor: 0,
                selection_utf16: 0..0,
                selection_reversed: false,
                marked_range_utf16: None,
                purpose: plico_renderer::WidgetImePurpose::Normal,
                multiline: false,
                completion: false,
                spellcheck: false,
            })
        }
        fn handle_event(&mut self, event: UiEvent) -> EventResponse {
            match event {
                UiEvent::Key(key) if key.key == "Tab" => self.editor ^= 1,
                UiEvent::Key(key) if key.key == "v" => {
                    return EventResponse {
                        clipboard: Some(ClipboardRequest::Read),
                        ..Default::default()
                    };
                }
                UiEvent::Paste(text) => self.pastes.borrow_mut().push(text),
                _ => {}
            }
            EventResponse::handled()
        }
    }

    let editor = Editor::default();
    let pastes = editor.pastes.clone();
    let mut app = App::new(Box::new(editor));
    let transport = Rc::new(DelayedClipboard::default());
    app.selection = Some(Client::new(transport.clone()));
    let key = |key| UiEvent::Key(KeyEvent::logical(KeyPhase::Down, key, Default::default()));
    let finish_read = |text: &str| {
        let complete = transport.0.borrow_mut().pop_front().unwrap();
        complete([(TEXT.into(), text.as_bytes().to_vec())].into());
    };

    app.dispatch_event(key("v"));
    app.dispatch_event(key("Tab"));
    app.dispatch_event(key("Tab"));
    finish_read("old");
    app.deliver_pastes();
    assert!(pastes.borrow().is_empty());

    app.dispatch_event(key("v"));
    finish_read("current");
    app.deliver_pastes();
    assert_eq!(pastes.borrow().as_slice(), ["current"]);
}
