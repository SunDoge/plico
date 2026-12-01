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
    fn representation(&self) -> Representation {
        match self {
            Self::Text(s) => Representation::bytes(transfer::TEXT, s.as_bytes()),
            Self::Html(s) => Representation::bytes(transfer::HTML, s.as_bytes()),
            Self::Png(b) => Representation::bytes(transfer::PNG, b.clone()),
            Self::Uris(urls) => {
                // A single entry cannot contribute extra lines to a URI list.
                let mut lines = String::new();
                for uri in urls.iter().filter(|uri| !uri.contains(['\r', '\n', '\0'])) {
                    if !lines.is_empty() {
                        lines.push_str("\r\n");
                    }
                    lines.push_str(uri);
                }
                Representation::bytes(transfer::URI_LIST, lines.into_bytes())
            }
        }
        .expect("built-in transfer formats are valid")
    }

    // The eager source API historically uses the first value for duplicate types.
    pub(super) fn outgoing_data(values: &[Self]) -> Data {
        let mut reps = Vec::new();
        for value in values {
            let rep = value.representation();
            if !reps
                .iter()
                .any(|r: &Representation| r.format() == rep.format())
            {
                reps.push(rep);
            }
        }
        Data::new([Item::new(reps).expect("formats were deduplicated")])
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
    fn eager_sources_keep_the_first_representation_and_uri_entry_boundaries() {
        let data = DropData::outgoing_data(&[
            DropData::Text("first".into()),
            DropData::Text("second".into()),
            DropData::Uris(
                vec![
                    "https://example.com/a\nfile:///tmp/extra".into(),
                    "https://example.com/b".into(),
                ]
                .into(),
            ),
        ]);
        assert_eq!(data.read(transfer::TEXT).unwrap(), b"first");
        assert_eq!(data.urls().unwrap(), ["https://example.com/b"]);
    }
}
