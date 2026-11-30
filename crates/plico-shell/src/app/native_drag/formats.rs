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

pub(super) fn outgoing_transfer(data: Arc<[DropData]>) -> Box<dyn DataTransferSend> {
    let mut transfer = DataTransferSendBuilder::new(data.clone());
    let mut formats = Vec::new();
    for (i, item) in data.iter().enumerate() {
        let format = match item {
            DropData::Text(_) => DropFormat::Text,
            DropData::Html(_) => DropFormat::Html,
            DropData::Uris(_) => DropFormat::UriList,
            DropData::Png(_) => DropFormat::Png,
        };
        if formats.contains(&format) {
            continue;
        }
        formats.push(format);
        transfer.add_type(format_hint(format), move |data, _| match &data[i] {
            DropData::Text(text) | DropData::Html(text) => Some(SendData::String(text.to_string())),
            DropData::Png(bytes) => Some(SendData::Bytes(bytes.to_vec())),
            DropData::Uris(uris) => {
                let urls: Vec<_> = uris
                    .iter()
                    .filter_map(|uri| url::Url::parse(uri).ok())
                    .map(String::from)
                    .collect();
                (!urls.is_empty()).then_some(SendData::Uris(urls))
            }
        });
    }
    transfer.build()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            [
                DropData::Html("<b>日本語</b>".into()),
                DropData::Html("duplicate".into()),
                DropData::Png(vec![137, 80, 78, 71, 0, 255].into()),
            ]
            .into(),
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
