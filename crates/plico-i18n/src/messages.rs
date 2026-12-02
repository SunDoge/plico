//! Message bundles are looked up along the CLDR chain. No formatters are
//! constructed for inherited bundles; each one retains its own Fluent plural rules.
use crate::{Error, FluentArgs, chain, locale, pseudo::Method};
use fluent_bundle::{FluentResource, concurrent::FluentBundle};
use std::{
    borrow::Cow,
    sync::{Arc, OnceLock},
};
use unic_langid::LanguageIdentifier;

pub(super) struct Messages {
    primary: Bundle,
    // Index into the leaf's parent chain, stored nearest first.
    parents: Vec<(usize, Bundle)>,
}

impl Messages {
    pub(super) fn new<'a>(
        language: LanguageIdentifier,
        resources: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Error> {
        let mut primary = Bundle::new(language);
        for source in resources {
            primary.add(source)?;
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
            let id = locale::parse(tag)?.id;
            if Method::for_id(&id).is_some() {
                return Err(Error::Resource {
                    details: format!("pseudo locale {id} uses source messages"),
                });
            }
            let tag = id.to_string();
            let Some(index) = chain.iter().position(|candidate| *candidate == tag) else {
                continue;
            };
            if index == 0 {
                self.primary.add(source)?;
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
                    self.parents.insert(i, (index, Bundle::new(language)));
                    &mut self.parents[i].1
                }
            };
            bundle.add(source)?;
        }
        Ok(())
    }

    pub(super) fn format<'a>(
        &'a self,
        id: &str,
        args: Option<&FluentArgs<'_>>,
        method: Option<Method>,
    ) -> Result<Option<Cow<'a, str>>, Error> {
        for bundle in std::iter::once(&self.primary).chain(self.parents.iter().map(|(_, b)| b)) {
            let bundle = bundle.for_method(method);
            let Some(message) = bundle.get_message(id) else {
                continue;
            };
            let pattern = message
                .value()
                .ok_or_else(|| Error::Missing { id: id.into() })?;
            let mut errors = Vec::new();
            let text = match method {
                Some(method) => Cow::Owned(method.wrap(|| {
                    let mut rendered = String::new();
                    bundle
                        .write_pattern(&mut rendered, pattern, args, &mut errors)
                        .expect("writing Fluent output to a String cannot fail");
                    rendered
                })),
                None => bundle.format_pattern(pattern, args, &mut errors),
            };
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

type Fluent = FluentBundle<Arc<FluentResource>>;

struct Bundle {
    original: Fluent,
    resources: Vec<Arc<FluentResource>>,
    accents: OnceLock<Box<Fluent>>,
    bidi: OnceLock<Box<Fluent>>,
}

impl Bundle {
    fn new(language: LanguageIdentifier) -> Self {
        Self {
            original: Fluent::new_concurrent(vec![language]),
            resources: Vec::new(),
            accents: OnceLock::new(),
            bidi: OnceLock::new(),
        }
    }

    fn add(&mut self, source: &str) -> Result<(), Error> {
        let resource = Arc::new(FluentResource::try_new(source.to_owned()).map_err(
            |(_, errors)| Error::Resource {
                details: format!("{errors:?}"),
            },
        )?);
        self.original
            .add_resource(resource.clone())
            .map_err(|errors| Error::Resource {
                details: format!("{errors:?}"),
            })?;
        self.resources.push(resource);
        self.accents.take();
        self.bidi.take();
        Ok(())
    }

    fn for_method(&self, method: Option<Method>) -> &Fluent {
        let Some(method) = method else {
            return &self.original;
        };
        let slot = match method {
            Method::Accents => &self.accents,
            Method::Bidi => &self.bidi,
        };
        slot.get_or_init(|| {
            let mut bundle = Fluent::new_concurrent(self.original.locales.clone());
            for resource in &self.resources {
                bundle
                    .add_resource(resource.clone())
                    .expect("resources validated by the source bundle");
            }
            method.configure(&mut bundle);
            Box::new(bundle)
        })
    }
}
