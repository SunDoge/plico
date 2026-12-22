use super::CLIPBOARD;

#[tyle::export]
pub fn clipboard_text() -> String {
    CLIPBOARD.with_borrow(|c| c.content().text.clone().unwrap_or_default())
}
#[tyle::export]
pub fn set_clipboard(text: String) {
    CLIPBOARD.with_borrow_mut(|c| {
        c.replace(plico::ClipboardContent {
            text: Some(text),
            ..Default::default()
        })
    });
}
#[derive(tyle::Tyle)]
pub struct ClipboardData {
    text: String,
    html: String,
    files: Vec<String>,
    mime: String,
    payload_bytes: Vec<u32>,
    width: u32,
    height: u32,
    rgba: Vec<u32>,
}
#[tyle::export]
pub fn set_clipboard_data(data: ClipboardData) {
    let payload_bytes = |v: Vec<u32>| {
        v.into_iter()
            .map(|n| u8::try_from(n).unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        u64::from(data.width) * u64::from(data.height),
        data.rgba.len() as u64 / 4
    );
    assert_eq!(data.rgba.len() % 4, 0);
    CLIPBOARD.with_borrow_mut(|c| {
        c.replace(plico::ClipboardContent {
            text: Some(data.text),
            html: Some(data.html),
            files: data.files,
            formats: [(data.mime, payload_bytes(data.payload_bytes))].into(),
            image: Some(plico_renderer::platform::ClipboardImage {
                width: data.width,
                height: data.height,
                rgba: payload_bytes(data.rgba),
            }),
        })
    });
}
#[tyle::export]
pub fn clipboard_data() -> ClipboardData {
    CLIPBOARD.with_borrow(|c| {
        let data = c.content();
        let (mime, payload_bytes) = data
            .formats
            .iter()
            .next()
            .map(|(m, b)| (m.clone(), b.iter().copied().map(u32::from).collect()))
            .unwrap_or_default();
        let (width, height, rgba) = data
            .image
            .as_ref()
            .map(|i| {
                (
                    i.width,
                    i.height,
                    i.rgba.iter().copied().map(u32::from).collect(),
                )
            })
            .unwrap_or_default();
        ClipboardData {
            text: data.text.clone().unwrap_or_default(),
            html: data.html.clone().unwrap_or_default(),
            files: data.files.clone(),
            mime,
            payload_bytes,
            width,
            height,
            rgba,
        }
    })
}
