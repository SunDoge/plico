use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemFn, LitStr, parse_macro_input};

pub(super) fn expand(attribute: TokenStream, item: TokenStream) -> TokenStream {
    let name = parse_macro_input!(attribute as LitStr);
    let function = parse_macro_input!(item as ItemFn);
    if name.value().trim().is_empty() {
        return syn::Error::new(name.span(), "a script fixture needs a nonempty name")
            .into_compile_error()
            .into();
    }
    let runner = match proc_macro_crate::crate_name("plico-script") {
        Ok(proc_macro_crate::FoundCrate::Name(name)) => {
            let name = syn::Ident::new(&name, proc_macro2::Span::call_site());
            quote!(::#name)
        }
        _ => quote!(::plico_script),
    };
    let factory = &function.sig.ident;
    let conditions = function
        .attrs
        .iter()
        .filter(|attr| attr.path().is_ident("cfg"));
    quote! {
        #function
        #(#conditions)*
        #runner::__private::submit! {
            #runner::__private::Fixture::new(#name, || ::std::boxed::Box::new(#factory()))
        }
    }
    .into()
}
