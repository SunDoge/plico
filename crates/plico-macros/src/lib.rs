//! Procedural macros for Plico declarations and metadata.
mod retained_component;
mod tyle_widget;

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{FnArg, Ident, ItemFn, Pat, Type, parse_macro_input};

#[cfg(test)]
fn assert_rejected(result: syn::Result<Tokens>, expected: &str) {
    let error = result.expect_err("invalid declaration was accepted");
    assert!(
        error.to_string().contains(expected),
        "expected {expected:?}, got {error}"
    );
}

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
    let (function, ui) = match parse_declaration("component", args, input) {
        Ok(parsed) => parsed,
        Err(error) => return error,
    };
    retained_component::expand(function, ui).into()
}

fn parse_declaration(
    attribute: &str,
    args: TokenStream,
    input: TokenStream,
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
            format!("{attribute} requires a synchronous safe function"),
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
        (name == "Ui").then(|| binding.ident.clone())
    });
    let Some(ui) = context else {
        return Err(syn::Error::new_spanned(
            &function.sig,
            format!("{attribute} requires a named &mut Ui parameter"),
        )
        .into_compile_error()
        .into());
    };
    Ok((function, ui))
}

/// Generate ALL, id, label, optional SVG icon and from_id for a fieldless route enum.
/// Variant metadata: #[route(id = "home", label = "Home", icon = icons::HOME)].
#[proc_macro_derive(Route, attributes(route))]
pub fn route(input: TokenStream) -> TokenStream {
    route::expand(parse_macro_input!(input as syn::DeriveInput))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
mod route;

/// Derive `Default` for a struct with a few nonstandard field defaults.
///
/// Unmarked fields use their own `Default`. An `#[initial(expr)]` field
/// evaluates its expression each time the struct is created. Generic bounds
/// are taken from the struct, allowing e.g. `Option<T>` without `T: Default`.
/// For structs with mandatory inputs, `#[required(first, second)]` generates
/// a private `with_defaults(first, second)` constructor in that order in
/// place of a `Default` impl. Required values are never default-constructed.
#[proc_macro_derive(Defaults, attributes(initial, required))]
pub fn defaults(input: TokenStream) -> TokenStream {
    derive_defaults(parse_macro_input!(input as syn::DeriveInput))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn derive_defaults(input: syn::DeriveInput) -> syn::Result<Tokens> {
    let name = input.ident;
    let syn::Data::Struct(data) = input.data else {
        return Err(syn::Error::new_spanned(name, "Defaults requires a struct"));
    };
    if let Some(attr) = input.attrs.iter().find(|a| a.path().is_ident("initial")) {
        return Err(syn::Error::new_spanned(
            attr,
            "place #[initial(...)] on a field",
        ));
    }
    let mut required = Vec::new();
    let mut inputs = Vec::new();
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("required")) {
        use syn::{Token, punctuated::Punctuated};
        if !required.is_empty() {
            return Err(syn::Error::new_spanned(attr, "duplicate required list"));
        }
        let names =
            attr.parse_args_with(Punctuated::<Ident, Token![,]>::parse_separated_nonempty)?;
        for id in names {
            let Some(field) = data.fields.iter().find(|f| f.ident.as_ref() == Some(&id)) else {
                return Err(syn::Error::new_spanned(id, "unknown required field"));
            };
            if required.contains(&id) {
                return Err(syn::Error::new_spanned(id, "duplicate required field"));
            }
            let ty = &field.ty;
            inputs.push(quote!(#id: #ty));
            required.push(id);
        }
    }
    let mut fields = Vec::new();
    for (field, member) in data.fields.iter().zip(data.fields.members()) {
        if let Some(attr) = field.attrs.iter().find(|a| a.path().is_ident("required")) {
            return Err(syn::Error::new_spanned(
                attr,
                "place #[required(...)] on the struct",
            ));
        }
        let mut attrs = field.attrs.iter().filter(|a| a.path().is_ident("initial"));
        let value = match attrs.next() {
            Some(attr) if field.ident.as_ref().is_some_and(|id| required.contains(id)) => {
                return Err(syn::Error::new_spanned(
                    attr,
                    "a required field cannot have a default",
                ));
            }
            None if field.ident.as_ref().is_some_and(|id| required.contains(id)) => quote!(#member),
            Some(attr) => {
                let value = attr.parse_args::<syn::Expr>()?;
                quote!(#value)
            }
            None => quote!(::core::default::Default::default()),
        };
        if let Some(attr) = attrs.next() {
            return Err(syn::Error::new_spanned(attr, "duplicate initial value"));
        }
        fields.push(quote! { #member: #value });
    }
    let (params, args, bounds) = input.generics.split_for_impl();
    if !required.is_empty() {
        return Ok(quote! {
            impl #params #name #args #bounds {
                #[inline]
                fn with_defaults(#(#inputs),*) -> Self {
                    Self { #(#fields,)* }
                }
            }
        });
    }
    Ok(quote! {
        impl #params ::core::default::Default for #name #args #bounds {
            fn default() -> Self {
                Self { #(#fields,)* }
            }
        }
    })
}

/// Expose a synchronous Rust UI function as an opt-in Tyle constructor.
/// Call `function_name::register(&mut components)` to make it available.
#[proc_macro_attribute]
pub fn tyle_widget(args: TokenStream, input: TokenStream) -> TokenStream {
    let mut name = None;
    let mut factory = None;
    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("name") && name.is_none() {
            name = Some(meta.value()?.parse::<syn::LitStr>()?);
            Ok(())
        } else if meta.path.is_ident("factory") && factory.is_none() {
            factory = Some(meta.value()?.parse::<Ident>()?);
            Ok(())
        } else {
            Err(meta.error("expected name or factory"))
        }
    });
    parse_macro_input!(args with parser);
    let (function, ui) = match parse_declaration("tyle_widget", TokenStream::new(), input) {
        Ok(parsed) => parsed,
        Err(error) => return error,
    };
    tyle_widget::expand(function, ui, name, factory)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[cfg(feature = "tyle-properties")]
mod tyle_properties;

/// Internal derive for Plico's script property enum.
#[cfg(feature = "tyle-properties")]
#[doc(hidden)]
#[proc_macro_derive(TyleProperties, attributes(builder, native_builder, apply))]
pub fn tyle_properties(input: TokenStream) -> TokenStream {
    tyle_properties::expand(parse_macro_input!(input as syn::DeriveInput))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
