use proc_macro2::TokenStream;
use quote::{quote, quote_spanned};
use syn::{
    Expr, ExprCall, ExprClosure, Ident, ItemFn, Pat, Type, parse_quote,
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
        bindings: vec![(ui, true)],
        next: 0,
    }
    .visit_block_mut(&mut function.block);
    quote!(#function)
}

struct ComponentCalls {
    namespace: TokenStream,
    runtime: TokenStream,
    bindings: Vec<(Ident, bool)>,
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
    fn scope_free_call(&mut self, call: &mut ExprCall, ui: &Ident) -> Expr {
        let site = self.site();
        let attrs = std::mem::take(&mut call.attrs);
        let mut inputs = Vec::new();
        let mut names = Vec::new();
        let last_escape = call.args.iter_mut().rposition(escapes_closure);
        if escapes_closure(&mut call.func) || (last_escape.is_some() && !is_place(&call.func)) {
            let name = Ident::new("__plico_callee", proc_macro2::Span::mixed_site());
            inputs.push(*std::mem::replace(
                &mut call.func,
                Box::new(parse_quote!(#name)),
            ));
            names.push(name);
        }
        // Preserve caller control flow and the evaluation order of preceding arguments.
        if let Some(last) = last_escape {
            for (index, arg) in call.args.iter_mut().take(last + 1).enumerate() {
                if matches!(arg, Expr::Path(path) if path.path.is_ident(ui)) {
                    continue;
                }
                let name = Ident::new(
                    &format!("__plico_arg_{index}"),
                    proc_macro2::Span::mixed_site(),
                );
                inputs.push(std::mem::replace(arg, parse_quote!(#name)));
                names.push(name);
            }
        }
        let scoped: Expr = parse_quote!(#ui.__with_component_site(#site, |#ui| #call));
        if inputs.is_empty() {
            parse_quote!(#(#attrs)* #scoped)
        } else {
            parse_quote!(#(#attrs)* match (#(#inputs,)*) { (#(#names,)*) => #scoped })
        }
    }

    fn ui_binding(&self, expr: &Expr) -> Option<&Ident> {
        let Expr::Path(path) = expr else { return None };
        let (ident, is_ui) = self
            .bindings
            .iter()
            .rev()
            .find(|(ident, _)| path.path.is_ident(ident))?;
        is_ui.then_some(ident)
    }

    fn visit_argument(&mut self, argument: &mut Expr, ui_parameter: Option<usize>) {
        if let Expr::Closure(closure) = argument {
            self.visit_closure(closure, ui_parameter);
        } else {
            self.visit_expr_mut(argument);
        }
    }

    fn visit_closure(&mut self, closure: &mut ExprClosure, ui_parameter: Option<usize>) {
        let mark = self.bindings.len();
        for (index, pattern) in closure.inputs.iter_mut().enumerate() {
            let is_ui = ui_parameter == Some(index) || typed_ui(pattern);
            ClosureBindings {
                bindings: &mut self.bindings,
                is_ui,
            }
            .visit_pat_mut(pattern);
        }
        visit_mut::visit_expr_closure_mut(self, closure);
        self.bindings.truncate(mark);
    }
}

struct ClosureBindings<'a> {
    bindings: &'a mut Vec<(Ident, bool)>,
    is_ui: bool,
}

impl VisitMut for ClosureBindings<'_> {
    fn visit_pat_ident_mut(&mut self, pattern: &mut syn::PatIdent) {
        self.bindings.push((pattern.ident.clone(), self.is_ui));
        visit_mut::visit_pat_ident_mut(self, pattern);
    }
}

fn typed_ui(pattern: &Pat) -> bool {
    matches!(pattern, Pat::Type(typed)
        if matches!(&*typed.ty, Type::Reference(reference)
            if reference.mutability.is_some()
                && matches!(&*reference.elem, Type::Path(path)
                    if path.path.segments.last().is_some_and(|segment| segment.ident == "Ui"))))
}

fn escapes_closure(expr: &mut Expr) -> bool {
    struct Escapes(bool);
    impl VisitMut for Escapes {
        fn visit_expr_mut(&mut self, expr: &mut Expr) {
            match expr {
                Expr::Try(_)
                | Expr::Return(_)
                | Expr::Break(_)
                | Expr::Continue(_)
                | Expr::Await(_)
                | Expr::Yield(_) => self.0 = true,
                Expr::Closure(_) | Expr::Async(_) | Expr::TryBlock(_) => {}
                _ if !self.0 => visit_mut::visit_expr_mut(self, expr),
                _ => {}
            }
        }
        fn visit_item_mut(&mut self, _: &mut syn::Item) {}
    }
    let mut escapes = Escapes(false);
    escapes.visit_expr_mut(expr);
    escapes.0
}

fn is_place(expr: &Expr) -> bool {
    match expr {
        Expr::Path(_) | Expr::Field(_) | Expr::Index(_) => true,
        Expr::Unary(unary) => matches!(unary.op, syn::UnOp::Deref(_)),
        Expr::Paren(paren) => is_place(&paren.expr),
        Expr::Group(group) => is_place(&group.expr),
        _ => false,
    }
}

fn is_ui_hook(method: &str) -> bool {
    matches!(
        method,
        "scope"
            | "memo"
            | "local"
            | "local_async"
            | "widget"
            | "container"
            | "keyframes"
            | "animate_to"
            | "animate_to_keyed"
            | "animated_list"
            | "timeline"
    )
}

fn is_widget_declaration(method: &str) -> bool {
    matches!(method, "show" | "with") || method.starts_with("show_")
}

fn ui_callback_parameter(method: &str, argument: usize) -> Option<usize> {
    match (method, argument) {
        ("scope" | "component", 0)
        | (
            "memo" | "container" | "timeline" | "provide" | "keyed" | "tooltip_layer"
            | "with_parent" | "with_label_style",
            1,
        )
        | ("animated_list" | "tooltip_content", 2) => Some(0),
        ("local" | "local_async", 1) => Some(1),
        _ => None,
    }
}

impl VisitMut for ComponentCalls {
    fn visit_expr_mut(&mut self, expr: &mut Expr) {
        visit_mut::visit_expr_mut(self, expr);
        match expr {
            Expr::Call(call) => {
                let Some(ui) = call
                    .args
                    .iter()
                    .find_map(|arg| self.ui_binding(arg))
                    .cloned()
                else {
                    return;
                };
                *expr = self.scope_free_call(call, &ui);
            }
            Expr::MethodCall(call) => {
                let method = call.method.to_string();
                let receiver_is_ui = is_ui_hook(&method);
                let context = if receiver_is_ui {
                    Some(&*call.receiver)
                } else if is_widget_declaration(&method) {
                    call.args.first()
                } else {
                    None
                };
                let Some(ui) = context
                    .and_then(|context| self.ui_binding(context))
                    .cloned()
                else {
                    return;
                };
                let site = self.site();
                let attrs = std::mem::take(&mut call.attrs);
                if !receiver_is_ui && !is_place(&call.receiver) {
                    // Keep receiver evaluation in the caller so temporaries,
                    // borrows and control flow retain their original lifetime.
                    let value = Ident::new("__plico_value", proc_macro2::Span::mixed_site());
                    let factory =
                        std::mem::replace(&mut call.receiver, Box::new(parse_quote!(#value)));
                    *expr = parse_quote!(#(#attrs)* {
                        match (#factory) {
                            #value => #ui.__with_component_site(#site, |#ui| #call),
                        }
                    });
                } else {
                    *expr = parse_quote!(#(#attrs)* #ui.__with_component_site(#site, |#ui| #call));
                }
            }
            _ => {}
        }
    }

    fn visit_expr_call_mut(&mut self, call: &mut ExprCall) {
        self.visit_expr_mut(&mut call.func);
        let component_view = matches!(&*call.func, Expr::Path(path)
            if path.path.segments.last().is_some_and(|segment| segment.ident == "component_view"));
        for (index, argument) in call.args.iter_mut().enumerate() {
            self.visit_argument(argument, (component_view && index == 0).then_some(0));
        }
    }

    fn visit_expr_method_call_mut(&mut self, call: &mut syn::ExprMethodCall) {
        self.visit_expr_mut(&mut call.receiver);
        let method = call.method.to_string();
        let ui_receiver = self.ui_binding(&call.receiver).is_some();
        let widget = is_widget_declaration(&method)
            && call
                .args
                .first()
                .and_then(|arg| self.ui_binding(arg))
                .is_some();
        for (index, argument) in call.args.iter_mut().enumerate() {
            let ui_parameter = if ui_receiver {
                ui_callback_parameter(&method, index)
            } else if widget && index > 0 && (method != "show_custom" || index == 3) {
                Some(0)
            } else {
                None
            };
            self.visit_argument(argument, ui_parameter);
        }
        if method != "component" || call.args.len() != 1 || !ui_receiver {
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

    fn visit_expr_closure_mut(&mut self, closure: &mut ExprClosure) {
        self.visit_closure(closure, None);
    }

    fn visit_item_mut(&mut self, _item: &mut syn::Item) {}
}
