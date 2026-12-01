//! MyGO ui/richtext/clipboard.go (MIT, 2b2ff53d): keep the last local copy's
//! attachment resources alive. The portable paragraph format stays unchanged.
use super::{ClipboardContent, Paragraph, RICH_TEXT, WidgetRasterImage};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

pub(super) const LOCAL_COPY: &str = "application/x-plico-rich-text-local-copy";
static LAST_COPY: Mutex<Option<Copy>> = Mutex::new(None);

struct Copy {
    token: Uuid,
    serialized: Vec<u8>,
    images: Vec<Option<Arc<WidgetRasterImage>>>,
}

pub(super) fn capture(
    paragraphs: &[Paragraph],
    registered: &HashMap<String, WidgetRasterImage>,
    serialized: &[u8],
) -> Option<Vec<u8>> {
    let images: Vec<_> = paragraphs
        .iter()
        .flat_map(|p| &p.runs)
        .filter_map(|run| run.attributes.attachment.as_ref())
        .map(|a| {
            a.image
                .clone()
                .or_else(|| registered.get(&a.url).cloned().map(Arc::new))
        })
        .collect();
    let copy = images.iter().any(Option::is_some).then(|| Copy {
        token: Uuid::new_v4(),
        serialized: serialized.to_vec(),
        images,
    });
    let token = copy.as_ref().map(|copy| copy.token.as_bytes().to_vec());
    *LAST_COPY.lock().unwrap() = copy;
    token
}

pub(super) fn restore(content: &ClipboardContent, paragraphs: &mut [Paragraph]) {
    let Some(token) = content.formats.get(LOCAL_COPY) else {
        return;
    };
    let guard = LAST_COPY.lock().unwrap();
    let Some(copy) = guard.as_ref().filter(|c| {
        c.token.as_bytes().as_slice() == token
            && content.formats.get(RICH_TEXT) == Some(&c.serialized)
    }) else {
        return;
    };
    let attachments = paragraphs
        .iter_mut()
        .flat_map(|p| &mut p.runs)
        .filter_map(|run| run.attributes.attachment.as_mut());
    for (attachment, image) in attachments.zip(&copy.images) {
        attachment.image.clone_from(image);
    }
}
