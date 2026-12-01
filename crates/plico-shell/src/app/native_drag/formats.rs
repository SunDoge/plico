//! Portable native drag representations and their winit encodings.
use super::*;

const PNG: TypeHint = TypeHint::Image {
    extension_hint: Some("png"),
};

pub(super) fn format_hint(format: DropFormat) -> TypeHint {
    match format {
        DropFormat::Text => TypeHint::Plaintext,
        DropFormat::UriList => TypeHint::UriList,
        DropFormat::Html => TypeHint::Html,
        DropFormat::Png => PNG,
    }
}

pub(super) fn drop_format(hint: TypeHint) -> Option<DropFormat> {
    match hint {
        TypeHint::Plaintext => Some(DropFormat::Text),
        TypeHint::UriList => Some(DropFormat::UriList),
        TypeHint::Html => Some(DropFormat::Html),
        TypeHint::Image {
            extension_hint: Some("png"),
        } => Some(DropFormat::Png),
        _ => None,
    }
}

pub(super) fn read_representation(
    format: DropFormat,
    value: &dyn TypedData,
) -> std::io::Result<DropData> {
    Ok(match format {
        DropFormat::Text => DropData::Text(value.try_as_string()?.into()),
        DropFormat::Html => DropData::Html(value.try_as_string()?.into()),
        DropFormat::UriList => DropData::Uris(value.try_as_uris()?.into()),
        DropFormat::Png => DropData::Png(value.try_as_bytes()?.into()),
    })
}

pub(super) fn outgoing_transfer(data: plico_renderer::transfer::Data) -> Box<dyn DataTransferSend> {
    use plico_renderer::transfer::*;
    let mut transfer = DataTransferSendBuilder::new(data.clone());
    for format in data.formats() {
        let (hint, mime) = match format {
            TEXT => (TypeHint::Plaintext, TEXT),
            HTML => (TypeHint::Html, HTML),
            PNG => (self::PNG, PNG),
            URI_LIST => (TypeHint::UriList, URI_LIST),
            _ => continue,
        };
        transfer.add_type(hint, move |data, _| match hint {
            TypeHint::UriList => {
                let urls: Vec<_> = data
                    .urls()
                    .ok()?
                    .iter()
                    .filter_map(|url| url::Url::parse(url).ok())
                    .map(String::from)
                    .collect();
                (!urls.is_empty()).then_some(SendData::Uris(urls))
            }
            TypeHint::Html | TypeHint::Plaintext => String::from_utf8(data.read(mime).ok()?)
                .ok()
                .map(SendData::String),
            _ => Some(SendData::Bytes(data.read(mime).ok()?)),
        });
    }
    transfer.build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_requests_only_read_the_requested_format_and_cache_errors() {
        use plico_renderer::transfer::{Data, Error, HTML, Item, Representation, TEXT};
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering::Relaxed},
        };
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let data = Data::new([
            Item::new([
                Representation::lazy(HTML, move || {
                    count.fetch_add(1, Relaxed);
                    Err(Error::Provider {
                        message: "encoding failed".into(),
                    })
                })
                .unwrap(),
                Representation::bytes(TEXT, "first".as_bytes()).unwrap(),
            ])
            .unwrap(),
            Item::new([Representation::bytes(TEXT, "second".as_bytes()).unwrap()]).unwrap(),
        ]);
        let native = outgoing_transfer(data.snapshot());
        assert_eq!(native.available_types().len(), 2);
        assert_eq!(
            native.data_for_type(&TypeHint::Plaintext),
            Some(SendData::String("first\nsecond".into()))
        );
        assert_eq!(calls.load(Relaxed), 0);
        for _ in 0..2 {
            assert!(native.data_for_type(&TypeHint::Html).is_none());
        }
        assert_eq!(calls.load(Relaxed), 1);
    }

    #[test]
    fn rich_formats_preserve_payloads_and_ignore_ambiguous_image_offers() {
        for format in [
            DropFormat::Text,
            DropFormat::UriList,
            DropFormat::Html,
            DropFormat::Png,
        ] {
            assert_eq!(drop_format(format_hint(format)), Some(format));
        }
        assert_eq!(
            drop_format(TypeHint::Image {
                extension_hint: None
            }),
            None
        );
        assert_eq!(
            drop_format(TypeHint::Image {
                extension_hint: Some("jpeg")
            }),
            None
        );
        let rich = outgoing_transfer(
            NativeDrop {
                action: None,
                data: vec![
                    DropData::Html("<b>日本語</b>".into()),
                    DropData::Png(vec![137, 80, 78, 71, 0, 255].into()),
                ],
            }
            .transfer_data()
            .unwrap(),
        );
        assert_eq!(rich.available_types().len(), 2);
        assert!(
            matches!(rich.data_for_type(&TypeHint::Html), Some(SendData::String(s)) if s == "<b>日本語</b>")
        );
        assert!(
            matches!(rich.data_for_type(&PNG), Some(SendData::Bytes(b)) if b == [137,80,78,71,0,255])
        );
        assert!(rich.data_for_type(&TypeHint::Plaintext).is_none());
    }
}
