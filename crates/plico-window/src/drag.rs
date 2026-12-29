//! Common desktop offer decoding.
use plico_renderer::{DropData, DropFormat, transfer};
use transfer::mime::text_offer;

#[cfg(target_os = "linux")]
use plico_renderer::{NativeDragEvent as Drag, UiEvent};

/// Both Linux protocols require a reply on hover and a final decision on drop.
#[cfg(target_os = "linux")]
pub fn offer(event: &UiEvent) -> Option<(i64, bool)> {
    match event {
        UiEvent::NativeDrag(Drag::Hover(info)) => Some((info.id, false)),
        UiEvent::NativeDrag(Drag::RequestDrop(info)) => Some((info.id, true)),
        _ => None,
    }
}

/// A cancelled transfer has no payload to acknowledge.
#[cfg(target_os = "linux")]
pub fn received(event: &UiEvent) -> Option<i64> {
    match event {
        UiEvent::NativeDrag(Drag::Drop { id, drop: Some(_) }) => Some(*id),
        _ => None,
    }
}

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
