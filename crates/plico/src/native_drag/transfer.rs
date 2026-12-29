//! Convert the native host's negotiated representations to the shared transfer model.
use super::{DropData, DropFormat, NativeDragOffer, NativeDrop};
use crate::transfer::{self, Data, Error, Item, Representation};

impl DropFormat {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Text => transfer::TEXT,
            Self::UriList => transfer::URI_LIST,
            Self::Html => transfer::HTML,
            Self::Png => transfer::PNG,
        }
    }
}

impl NativeDragOffer {
    /// Choose the first available format in receiver preference order without reading it.
    pub fn preferred(&self, formats: &[DropFormat]) -> Option<DropFormat> {
        formats.iter().copied().find(|f| self.formats.contains(f))
    }
}

impl DropData {
    pub fn format(&self) -> DropFormat {
        match self {
            Self::Text(_) => DropFormat::Text,
            Self::Uris(_) => DropFormat::UriList,
            Self::Html(_) => DropFormat::Html,
            Self::Png(_) => DropFormat::Png,
        }
    }

    fn representation(&self) -> Representation {
        let bytes: std::sync::Arc<[u8]> = match self {
            Self::Text(s) | Self::Html(s) => s.as_bytes().into(),
            Self::Png(b) => b.clone(),
            Self::Uris(urls) => {
                // A single entry cannot contribute extra lines to a URI list.
                let mut lines = String::new();
                for uri in urls.iter().filter(|uri| !uri.contains(['\r', '\n', '\0'])) {
                    if !lines.is_empty() {
                        lines.push_str("\r\n");
                    }
                    lines.push_str(uri);
                }
                lines.into_bytes().into()
            }
        };
        Representation::bytes(self.format().mime(), bytes)
            .expect("built-in transfer formats are valid")
    }
}

impl NativeDrop {
    /// Keep the alternate formats of a completed system drop together as one immutable item.
    pub fn transfer_data(&self) -> Result<Data, Error> {
        if self.data.is_empty() {
            return Ok(Data::default());
        }
        Ok(Data::new([Item::new(
            self.data.iter().map(DropData::representation),
        )?]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn received_data_preserves_alternative_formats_and_uri_entry_boundaries() {
        let drop = NativeDrop {
            data: vec![
                DropData::Text("first".into()),
                DropData::Uris(
                    vec![
                        "https://example.com/a\nfile:///tmp/extra".into(),
                        "https://example.com/b".into(),
                    ]
                    .into(),
                ),
            ],
            action: None,
        };
        let data = drop.transfer_data().unwrap();
        assert_eq!(data.read(transfer::TEXT).unwrap(), b"first");
        assert_eq!(data.urls().unwrap(), ["https://example.com/b"]);
    }
}
