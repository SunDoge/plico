//! Workspace test fixtures. Never linked into an application.
use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::{FnArg, LitStr, Signature, parse::ParseStream, parse_macro_input};

/// Register an opt-in GPU test. Each renderer parameter gets an independent
/// device, queue and cache. Leave the parameters empty for custom setup.
#[proc_macro_attribute]
pub fn gpu(args: TokenStream, item: TokenStream) -> TokenStream {
    let reason = if args.is_empty() {
        LitStr::new(
            "requires a working wgpu adapter",
            proc_macro2::Span::call_site(),
        )
    } else {
        parse_macro_input!(args as LitStr)
    };
    let expand = |input: ParseStream<'_>| {
        let attrs = input.call(syn::Attribute::parse_outer)?;
        let visibility: syn::Visibility = input.parse()?;
        let mut signature: Signature = input.parse()?;
        let mut setup = Tokens::new();
        for arg in std::mem::take(&mut signature.inputs) {
            let FnArg::Typed(arg) = arg else {
                return Err(syn::Error::new_spanned(
                    arg,
                    "expected a renderer parameter",
                ));
            };
            let pat = arg.pat;
            let ty = arg.ty;
            setup.extend(quote! { let #pat = pollster::block_on(<#ty>::new()).unwrap(); });
        }
        // Preserve the original test body and spans without parsing every statement.
        let body;
        syn::braced!(body in input);
        let statements: Tokens = body.parse()?;
        Ok(quote! {
            #(#attrs)*
            #[test]
            #[ignore = #reason]
            #visibility #signature { #setup #statements }
        })
    };
    parse_macro_input!(item with expand).into()
}
