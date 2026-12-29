//! Generate the VM target check and compiler-side setter metadata together.
use heck::ToSnakeCase;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::{BTreeMap, HashSet};
use syn::{Data, DeriveInput, Error, Fields, Ident, LitStr, Variant};

struct Binding {
    method: String,
    targets: Vec<Ident>,
    check: Option<syn::Expr>,
}

fn binding(variant: &Variant, defaults: &[Ident]) -> syn::Result<Binding> {
    let mut check = None;
    let mut targets = Vec::new();
    let mut alias = None;
    for attr in variant
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("builder"))
    {
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("name") {
                if alias.is_some() {
                    return Err(meta.error("duplicate method name"));
                }
                let value: LitStr = meta.value()?.parse()?;
                alias = Some(value.parse::<Ident>()?.to_string());
            } else if meta.path.is_ident("check") {
                if check.replace(meta.value()?.parse()?).is_some() {
                    return Err(meta.error("duplicate property check"));
                }
            } else {
                targets.push(meta.path.require_ident()?.clone());
            }
            Ok(())
        })?;
    }
    if targets.is_empty() {
        targets.extend_from_slice(defaults);
    }
    if targets.is_empty() {
        return Err(Error::new_spanned(
            &variant.ident,
            "expected #[builder(...)] with at least one target",
        ));
    }
    Ok(Binding {
        method: alias.unwrap_or_else(|| variant.ident.to_string().to_snake_case()),
        targets,
        check,
    })
}

pub(super) fn expand(input: DeriveInput) -> syn::Result<TokenStream> {
    let Data::Enum(data) = input.data else {
        return Err(Error::new_spanned(
            input.ident,
            "TyleProperties requires an enum",
        ));
    };
    let name = input.ident;
    let mut defaults = Vec::new();
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("builder")) {
        attr.parse_nested_meta(|meta| {
            defaults.push(meta.path.require_ident()?.clone());
            Ok(())
        })?;
    }
    let mut native = BTreeMap::new();
    for attr in input
        .attrs
        .iter()
        .filter(|a| a.path().is_ident("native_builder"))
    {
        attr.parse_nested_meta(|meta| {
            let ty: syn::Type = meta.value()?.parse()?;
            let target = meta.path.require_ident()?.to_string();
            if native.insert(target, (ty, Vec::new())).is_some() {
                return Err(meta.error("duplicate native builder"));
            }
            Ok(())
        })?;
    }
    let mut seen = HashSet::new();
    let mut checks = Vec::new();
    let mut methods = Vec::new();
    let mut names = Vec::new();
    for variant in data.variants {
        let Binding {
            method,
            targets,
            check,
        } = binding(&variant, &defaults)?;
        names.push(method.clone());
        for target in &targets {
            if !seen.insert((target.to_string(), method.clone())) {
                return Err(Error::new_spanned(
                    target,
                    format!("duplicate {target} builder method '{method}'"),
                ));
            }
        }
        let id = &variant.ident;
        let mut params = Vec::new();
        let mut fields = Vec::new();
        for field in &variant.fields {
            let ty = &field.ty;
            let arg = field
                .ident
                .as_ref()
                .map_or_else(|| "value".to_owned(), ToString::to_string);
            params.push(quote!((#arg, <#ty as ::tyle::Tyle>::name())));
            fields.push(format!("{arg}: {arg}"));
        }
        let payload = match &variant.fields {
            Fields::Unit => String::new(),
            Fields::Unnamed(_) if params.len() == 1 => "(value)".into(),
            Fields::Named(_) => format!(" {{ {} }}", fields.join(", ")),
            other => {
                return Err(Error::new_spanned(
                    other,
                    "use named fields for multi-argument setters",
                ));
            }
        };
        let args: Vec<_> = variant
            .fields
            .iter()
            .map(|field| {
                field
                    .ident
                    .clone()
                    .unwrap_or_else(|| format_ident!("value"))
            })
            .collect();
        let pattern = match variant.fields {
            Fields::Named(_) => quote!(Self::#id { #(#args),* }),
            Fields::Unnamed(_) => quote!(Self::#id(value)),
            Fields::Unit => quote!(Self::#id),
        };
        let setter = syn::parse_str::<Ident>(&method)?;
        let mut overrides = BTreeMap::new();
        for attr in variant.attrs.iter().filter(|a| a.path().is_ident("apply")) {
            attr.parse_nested_meta(|meta| {
                let key = meta.path.require_ident()?;
                if key != "all" && !targets.contains(key) {
                    return Err(meta.error("setter override requires a matching builder"));
                }
                let expression: syn::Expr = meta.value()?.parse()?;
                if overrides.insert(key.to_string(), expression).is_some() {
                    return Err(meta.error("duplicate setter override"));
                }
                Ok(())
            })?;
        }
        for target in &targets {
            if native.is_empty() {
                break;
            }
            let (_, arms) = native
                .get_mut(&target.to_string())
                .ok_or_else(|| Error::new_spanned(target, "unknown native builder"))?;
            let call = match overrides
                .get(&target.to_string())
                .or_else(|| overrides.get("all"))
            {
                Some(expr) => quote!({ let _ = (#(#args,)*); #expr }),
                None => quote!(b.#setter(#(#args.native()),*)),
            };
            arms.push(quote!(#pattern => #call));
        }
        let allowed = quote!(matches!(builder, #(Builder::#targets)|*));
        checks.push(match check {
            Some(expr) => quote!(#pattern => {
                let _ = (#(#args,)*);
                #allowed && (#expr)
            }),
            None => quote!(Self::#id { .. } => #allowed),
        });
        methods.push(quote! {
            if #allowed && used(#method) {
                property_method(out, name, #method, stringify!(#id), &[#(#params),*], #payload);
            }
        });
    }
    let dispatch = native.into_iter().map(|(name, (ty, arms))| {
        let apply = format_ident!("apply_{}", name.to_snake_case());
        quote! {
            pub(super) fn #apply<'a>(properties: &'a [Self], mut b: #ty) -> #ty {
                for property in properties {
                    b = match property {
                        #(#arms,)*
                        _ => unreachable!("validated native property"),
                    };
                }
                b
            }
        }
    });
    Ok(quote! {
        impl #name {
            #(#dispatch)*
            pub(super) fn valid_for(&self, kind: &UiKind) -> bool {
                let Some(builder) = kind.builder() else { return false };
                match self { #(#checks),* }
            }

            #[cfg(feature = "packages")]
            pub(crate) const METHOD_NAMES: &[&str] = &[#(#names),*];

            #[cfg(feature = "compiler")]
            fn methods(builder: Builder, name: &str, out: &mut String, used: &dyn Fn(&str)->bool) {
                #(#methods)*
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collisions_are_checked_per_builder_after_renaming() {
        let input = syn::parse_quote! {
            enum Props {
                #[builder(Text)] FontSize(f32),
                #[builder(Text, name = "font_size")] Size(f32),
            }
        };
        crate::assert_rejected(expand(input), "duplicate Text builder method 'font_size'");
        let distinct = syn::parse_quote! {
            enum Props {
                #[builder(Text)] FontSize(f32),
                #[builder(Button, name = "font_size")] Size(f32),
            }
        };
        expand(distinct).unwrap();
    }

    #[test]
    fn inherited_targets_obey_the_same_collision_and_validation_rules() {
        let collision = syn::parse_quote! {
            #[builder(Layout, Button)]
            enum Props {
                #[builder(check = *value >= 0.)] Gap(f32),
                #[builder(Button, name = "gap")] Spacing(f32),
            }
        };
        crate::assert_rejected(expand(collision), "duplicate Button");
        let repeated = syn::parse_quote! {
            enum Props { #[builder(Layout, check = true, check = false)] Gap(f32) }
        };
        crate::assert_rejected(expand(repeated), "duplicate property check");
    }

    #[test]
    fn reject_missing_targets_and_ambiguous_arguments() {
        let missing = syn::parse_quote! { enum Props { Gap(f32) } };
        crate::assert_rejected(expand(missing), "at least one target");
        let unnamed = syn::parse_quote! { enum Props { #[builder(Layout)] Size(f32, f32) } };
        crate::assert_rejected(expand(unnamed), "named fields");
    }
}
