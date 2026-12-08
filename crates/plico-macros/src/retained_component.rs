use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{
    Expr, Ident, ItemFn, Pat, parse_quote,
    visit_mut::{self, VisitMut},
};

pub(super) fn expand(mut function: ItemFn, ui: Ident) -> TokenStream {
    let name = &function.sig.ident;
    let span = name.span();
    let crate_ident = match proc_macro_crate::crate_name("plico-tree") {
        Ok(proc_macro_crate::FoundCrate::Name(alias)) => Ident::new(&alias, span),
        _ => Ident::new("plico_tree", span),
    };
    let namespace = quote_spanned!(span =>
        ::core::concat!(::core::module_path!(), "::", ::core::file!(), ":",
            ::core::line!(), ":", ::core::column!(), "::", ::core::stringify!(#name))
    );
    ComponentCalls {
        namespace,
        runtime: quote!(::#crate_ident),
        bindings: vec![ui],
        next: 0,
    }
    .visit_block_mut(&mut function.block);
    quote!(#function)
}

struct ComponentCalls {
    namespace: TokenStream,
    runtime: TokenStream,
    bindings: Vec<Ident>,
    next: u32,
}

impl ComponentCalls {
    fn site(&mut self) -> syn::Expr {
        let ordinal = self.next;
        self.next += 1;
        let namespace = &self.namespace;
        let runtime = &self.runtime;
        parse_quote!(const { #runtime::__component_site(#namespace, #ordinal) })
    }
}

impl VisitMut for ComponentCalls {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        let Expr::MethodCall(call) = expr else { return };
        let method = call.method.to_string();
        let context = match method.as_str() {
            "scope" | "memo" | "local" | "local_async" | "widget" | "container" | "keyframes"
            | "animate_to" | "animate_to_keyed" | "animated_list" | "timeline" => {
                Some(&*call.receiver)
            }
            "show" => call.args.first(),
            method if method.starts_with("show_") => call.args.first(),
            _ => None,
        };
        let Some(Expr::Path(context)) = context else {
            return;
        };
        let Some(ui) = self
            .bindings
            .iter()
            .rev()
            .find(|ui| context.path.is_ident(*ui))
            .cloned()
        else {
            return;
        };
        let site = self.site();
        // Declare the component directly in the current parent. The namespace
        // distinguishes repeated calls to the same component implementation.
        let attrs = std::mem::take(&mut call.attrs);
        if matches!(&*call.receiver, Expr::Call(_) | Expr::MethodCall(_)) {
            // Evaluate the factory in the caller so arguments may borrow the
            // cursor or use `?` without changing their control flow.
            let value = Ident::new("__plico_value", proc_macro2::Span::mixed_site());
            let factory = std::mem::replace(&mut call.receiver, Box::new(parse_quote!(#value)));
            *expr = parse_quote!(#(#attrs)* {
                match #factory {
                    #value => #ui.__with_component_site(#site, |#ui| #call),
                }
            });
        } else {
            *expr = parse_quote!(#(#attrs)* #ui.__with_component_site(#site, |#ui| #call));
        }
    }

    fn visit_expr_method_call_mut(&mut self, call: &mut syn::ExprMethodCall) {
        visit_mut::visit_expr_method_call_mut(self, call);
        if call.method != "component"
            || call.args.len() != 1
            || !matches!(&*call.receiver, Expr::Path(path)
                if self.bindings.iter().any(|binding| path.path.is_ident(binding)))
        {
            return;
        }
        let site = self.site();
        let runtime = &self.runtime;
        if let Some(arg @ Expr::Closure(_)) = call.args.first_mut() {
            *arg = parse_quote!(#runtime::component_view(#arg));
        }
        call.method = Ident::new("__mount_component", call.method.span());
        call.args.push(site);
    }

    fn visit_expr_closure_mut(&mut self, closure: &mut syn::ExprClosure) {
        let length = self.bindings.len();
        self.bindings
            .extend(closure.inputs.iter().filter_map(|pattern| {
                let pattern = match pattern {
                    Pat::Type(typed) => &*typed.pat,
                    pattern => pattern,
                };
                let Pat::Ident(binding) = pattern else {
                    return None;
                };
                Some(binding.ident.clone())
            }));
        visit_mut::visit_expr_closure_mut(self, closure);
        self.bindings.truncate(length);
    }

    fn visit_item_mut(&mut self, _item: &mut syn::Item) {}
}
