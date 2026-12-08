//! Procedural macros for Plico declarations and metadata.
mod legacy_component;
mod retained_component;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{FnArg, Ident, ItemFn, Pat, Type, parse_macro_input};

fn runtime() -> Tokens {
    match proc_macro_crate::crate_name("plico") {
        Ok(proc_macro_crate::FoundCrate::Name(name)) => {
            let name = Ident::new(&name, proc_macro2::Span::call_site());
            quote!(::#name)
        }
        // The core also has examples and integration tests, where `crate`
        // refers to the test binary rather than the library itself.
        _ => quote!(::plico),
    }
}

/// Assign a static identity to Tree component declarations.
#[proc_macro_attribute]
pub fn component(args: TokenStream, input: TokenStream) -> TokenStream {
    let (function, ui) = match parse_declaration(args, input, "Ui") {
        Ok(parsed) => parsed,
        Err(error) => return error,
    };
    retained_component::expand(function, ui).into()
}

/// Expand the legacy immediate-mode declarations used by `plico::UiContext`.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn legacy_component(args: TokenStream, input: TokenStream) -> TokenStream {
    let (function, ui) = match parse_declaration(args, input, "UiContext") {
        Ok(parsed) => parsed,
        Err(error) => return error,
    };
    legacy_component::expand(function, ui).into()
}

/// Format legacy immediate-mode text using its reusable context buffer.
#[proc_macro]
pub fn text(input: TokenStream) -> TokenStream {
    legacy_component::text(input)
}

fn parse_declaration(
    args: TokenStream,
    input: TokenStream,
    context_type: &str,
) -> Result<(ItemFn, Ident), TokenStream> {
    if !args.is_empty() {
        return Err(syn::Error::new(
            proc_macro2::Span::call_site(),
            "component takes no arguments",
        )
        .into_compile_error()
        .into());
    }
    // Keep unfinished declarations in the expansion for IDE recovery.
    let function: ItemFn = syn::parse(input.clone()).map_err(|error| {
        let diagnostic = error.into_compile_error();
        let original: Tokens = input.into();
        TokenStream::from(quote!(#diagnostic #original))
    })?;
    if function.sig.asyncness.is_some()
        || function.sig.constness.is_some()
        || matches!(function.sig.safety, syn::Safety::Unsafe(_))
    {
        return Err(syn::Error::new_spanned(
            &function.sig,
            "component requires a synchronous safe function",
        )
        .into_compile_error()
        .into());
    }
    let context = function.sig.inputs.iter().find_map(|argument| {
        let FnArg::Typed(argument) = argument else {
            return None;
        };
        let (Type::Reference(reference), Pat::Ident(binding)) = (&*argument.ty, &*argument.pat)
        else {
            return None;
        };
        if reference.mutability.is_none() || binding.by_ref.is_some() {
            return None;
        }
        let Type::Path(path) = &*reference.elem else {
            return None;
        };
        let name = &path.path.segments.last()?.ident;
        (name == context_type).then(|| binding.ident.clone())
    });
    let Some(ui) = context else {
        return Err(syn::Error::new_spanned(
            &function.sig,
            format!("component requires a named &mut {context_type} parameter"),
        )
        .into_compile_error()
        .into());
    };
    Ok((function, ui))
}

/// Derive Kind classification from per-variant `#[kind(...)]` annotations.
///
/// One annotation site per variant generates `family`, `interactive` and
/// `leaf`, so adding a kind cannot silently miss a classification function.
/// See `kind.rs` for the annotation grammar.
#[proc_macro_derive(KindClass, attributes(kind))]
pub fn kind_class(input: TokenStream) -> TokenStream {
    kind::expand_derive(input)
}

/// Derive field-level invalidation channels for retained-style structs.
///
/// Annotate fields with `#[invalidates(CHANNEL, ...)]`; the derive generates
/// `changes_from(self, old) -> Changes` and `layout_eq(self, other) -> bool`
/// from the same marks. See `invalidates.rs` for the row grammar.
#[proc_macro_derive(InvalidateChannels, attributes(invalidates))]
pub fn invalidate_channels(input: TokenStream) -> TokenStream {
    invalidates::expand_derive(input)
}

mod invalidates;
mod kind;

/// Generate ALL, id, label, optional SVG icon and from_id for a fieldless route enum.
/// Variant metadata: #[route(id = "home", label = "Home", icon = icons::HOME)].
#[proc_macro_derive(Route, attributes(route))]
pub fn route(input: TokenStream) -> TokenStream {
    route::expand(parse_macro_input!(input as syn::DeriveInput))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
mod route;
