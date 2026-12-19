//! Common Wayland and X11 offer decoding.
use plico_renderer::{DropData, DropFormat, transfer};
use transfer::mime::text_offer;
pub fn format(mime: &str) -> Option<DropFormat> {
    if let Some((kind, _)) = text_offer(mime) {
        return Some(if kind == transfer::TEXT {
            DropFormat::Text
        } else {
            DropFormat::Html
        });
    }
    match mime.split(';').next()? {
        transfer::URI_LIST => Some(DropFormat::UriList),
        transfer::PNG => Some(DropFormat::Png),
        _ => None,
    }
}
pub fn decode(f: DropFormat, mime: &str, bytes: Vec<u8>) -> Option<DropData> {
    if f == DropFormat::Png {
        return Some(DropData::Png(bytes.into()));
    }
    Some(match f {
        DropFormat::Text => DropData::Text(text_offer(mime)?.1.decode(bytes)?.into()),
        DropFormat::Html => DropData::Html(text_offer(mime)?.1.decode(bytes)?.into()),
        DropFormat::UriList => DropData::Uris(
            String::from_utf8(bytes)
                .ok()?
                .lines()
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(String::from)
                .collect(),
        ),
        _ => return None,
    })
}
