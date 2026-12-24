//! Keep the original function callable. The generated adapter only records
//! owned props in the VM and borrows them when replaying the retained tree.
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{Error, FnArg, Ident, ItemFn, LitStr, Pat, ReturnType, Type};

pub(super) fn expand(
    mut function: ItemFn,
    ui: Ident,
    alias: Option<LitStr>,
    factory: Option<Ident>,
) -> syn::Result<TokenStream> {
    let sig = &mut function.sig;
    if !sig.generics.params.is_empty() || sig.abi.is_some() || sig.variadic.is_some() {
        return Err(Error::new_spanned(
            sig,
            "tyle_widget requires a non-generic Rust function",
        ));
    }
    let name = sig.ident.clone();
    let constructor = alias.unwrap_or_else(|| LitStr::new(&name.to_string(), name.span()));
    let props = format_ident!("PlicoProps_{}", name);
    let mut fields = Vec::new();
    let mut arguments = Vec::new();
    let mut resources = Vec::new();
    let mut schema = Vec::new();
    for (index, arg) in sig.inputs.iter_mut().enumerate() {
        let FnArg::Typed(arg) = arg else {
            return Err(Error::new_spanned(
                arg,
                "use a free function with &mut Ui first",
            ));
        };
        let Pat::Ident(binding) = &*arg.pat else {
            return Err(Error::new_spanned(&arg.pat, "widget parameters need names"));
        };
        let field = &binding.ident;
        if index == 0 {
            if *field != ui {
                return Err(Error::new_spanned(
                    arg,
                    "the first parameter must be &mut Ui",
                ));
            }
            continue;
        }
        let ty = &*arg.ty;
        if let Some(i) = arg.attrs.iter().position(|a| a.path().is_ident("host")) {
            arg.attrs.remove(i).meta.require_path_only()?;
            let Type::Reference(reference) = ty else {
                return Err(Error::new_spanned(ty, "#[host] requires &T or &mut T"));
            };
            let inner = &reference.elem;
            let mutable = &reference.mutability;
            let slot = format_ident!("__resource_{index}");
            resources.push(quote!(#mutable #slot: #inner));
            arguments.push(quote!(&#mutable #slot));
            continue;
        }
        let (owned, read) = match ty {
            Type::Reference(r) if r.mutability.is_some() => {
                return Err(Error::new_spanned(ty, "mutable references require #[host]"));
            }
            Type::Reference(r) => {
                let inner = &*r.elem;
                let owned = if matches!(inner, Type::Path(p) if p.path.is_ident("str")) {
                    quote!(::std::string::String)
                } else if let Type::Slice(slice) = inner {
                    let elem = &slice.elem;
                    quote!(::std::vec::Vec<#elem>)
                } else {
                    quote!(#inner)
                };
                (owned, quote!(&__props.#field))
            }
            _ => (
                quote!(#ty),
                quote!(::core::clone::Clone::clone(&__props.#field)),
            ),
        };
        fields.push(quote!(#field: #owned));
        schema.push(quote!((stringify!(#field), <#owned as ::tyle::Tyle>::name)));
        arguments.push(read);
    }

    let call = quote!(#name(__ui, #(#arguments),*));
    let render = match &sig.output {
        ReturnType::Default => quote!({ #call; None }),
        ReturnType::Type(_, ty) if matches!(&**ty, Type::Tuple(t) if t.elems.is_empty()) => {
            quote!({ #call; None })
        }
        _ => call,
    };
    let runtime = match proc_macro_crate::crate_name("plico-tyle") {
        Ok(proc_macro_crate::FoundCrate::Name(alias)) => Ident::new(&alias, name.span()),
        _ => format_ident!("plico_tyle"),
    };
    let install = if let Some(factory) = factory {
        if !resources.is_empty() {
            return Err(Error::new_spanned(
                factory,
                "builtin factories cannot capture host arguments",
            ));
        }
        quote! {
            impl ::#runtime::NativeComponents {
                pub fn #factory(mut self) -> ::core::result::Result<Self, ::#runtime::ScriptError> {
                    #name::register(&mut self)?;
                    Ok(self)
                }
            }
        }
    } else {
        quote!()
    };
    let vis = function.vis.clone();
    let original = crate::retained_component::expand(function, ui);
    // A braced type shares the function's spelling without occupying its value
    // namespace. This keeps self:: and super:: paths relative to the caller.
    Ok(quote! {
        #original
        #install
        #[allow(non_camel_case_types)]
        #vis struct #name {}
        impl #name {
            #vis fn register(
                __registry: &mut ::#runtime::NativeComponents,
                #(#resources),*
            ) -> ::core::result::Result<(), ::#runtime::ScriptError> {
                #[allow(non_camel_case_types)]
                #[derive(::tyle::Tyle)]
                struct #props { #(#fields),* }
                __registry.register_fields::<#props>(
                    #constructor, Some(&[#(#schema),*]),
                    move |__ui, __props| #render,
                )
            }
        }
    })
}
