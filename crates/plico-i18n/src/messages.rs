//! Message bundles are looked up along the CLDR chain. No formatters are
//! constructed for inherited bundles; each one retains its own Fluent plural rules.
use crate::{Error, FluentArgs, chain, locale};
use fluent_bundle::{FluentResource, concurrent::FluentBundle};
use std::borrow::Cow;
use unic_langid::LanguageIdentifier;

pub(super) struct Messages {
    primary: FluentBundle<FluentResource>,
    // Index into the leaf's parent chain, stored nearest first.
    parents: Vec<(usize, FluentBundle<FluentResource>)>,
}

impl Messages {
    pub(super) fn new<'a>(
        language: LanguageIdentifier,
        resources: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Error> {
        let mut primary = FluentBundle::new_concurrent(vec![language]);
        for source in resources {
            add(&mut primary, source)?;
        }
        Ok(Self {
            primary,
            parents: Vec::new(),
        })
    }

    pub(super) fn inherit<'a>(
        &mut self,
        locale: &str,
        resources: impl IntoIterator<Item = (&'a str, &'a str)>,
    ) -> Result<(), Error> {
        let chain = chain(locale);
        for (tag, source) in resources {
            let tag = locale::parse(tag)?.id.to_string();
            let Some(index) = chain.iter().position(|candidate| *candidate == tag) else {
                continue;
            };
            if index == 0 {
                add(&mut self.primary, source)?;
                continue;
            }
            let bundle = match self.parents.binary_search_by_key(&index, |(rank, _)| *rank) {
                Ok(i) => &mut self.parents[i].1,
                Err(i) => {
                    let language =
                        tag.parse()
                            .map_err(|e: unic_langid::LanguageIdentifierError| Error::Locale {
                                locale: tag.clone(),
                                details: e.to_string(),
                            })?;
                    self.parents
                        .insert(i, (index, FluentBundle::new_concurrent(vec![language])));
                    &mut self.parents[i].1
                }
            };
            add(bundle, source)?;
        }
        Ok(())
    }

    pub(super) fn format<'a>(
        &'a self,
        id: &str,
        args: Option<&FluentArgs<'_>>,
    ) -> Result<Option<Cow<'a, str>>, Error> {
        for bundle in std::iter::once(&self.primary).chain(self.parents.iter().map(|(_, b)| b)) {
            let Some(message) = bundle.get_message(id) else {
                continue;
            };
            let pattern = message
                .value()
                .ok_or_else(|| Error::Missing { id: id.into() })?;
            let mut errors = Vec::new();
            let text = bundle.format_pattern(pattern, args, &mut errors);
            if !errors.is_empty() {
                return Err(Error::Format {
                    id: id.into(),
                    details: format!("{errors:?}"),
                });
            }
            return Ok(Some(text));
        }
        Ok(None)
    }
}

fn add(bundle: &mut FluentBundle<FluentResource>, source: &str) -> Result<(), Error> {
    let resource =
        FluentResource::try_new(source.to_owned()).map_err(|(_, errors)| Error::Resource {
            details: format!("{errors:?}"),
        })?;
    bundle
        .add_resource(resource)
        .map_err(|errors| Error::Resource {
            details: format!("{errors:?}"),
        })
}
