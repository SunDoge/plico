//! Native children with component-generated identity.
#[path = "support/children_identity.rs"]
mod children_identity;
use children_identity::{check_identity, check_renamed_context, find};
use plico::{Engine, prelude::*};

#[component]
#[rustfmt::skip]
fn native(cx: &mut UiContext, extra: bool, clicks: &mut usize) {
    column(cx).gap(16).padding(20).children(|cx| {
        if extra {
            button(cx).text("Optional");
        }
        if button(cx).text("Stable").clicked() {
            *clicks += 1;
        }
        row(cx).gap(8).children(|cx| {
            text(cx, "Nested");
        });
    });
}
#[test]
fn native_closures_preserve_identity_and_queued_clicks_across_branches() {
    check_identity(native);
}
#[component]
#[rustfmt::skip]
fn renamed(cx: &mut UiContext, extra: bool) {
    column(cx).children(|inner| {
        if extra {
            button(inner).text("Optional");
        }
        button(inner).text("Stable");
    });
}
#[test]
fn renamed_context_preserves_identity() {
    check_renamed_context(renamed);
}

#[test]
fn children_return_an_owned_value_from_a_consuming_closure() {
    let mut engine = Engine::default();
    engine
        .frame_declarations(|cx| {
            let label = String::from("Owned child");
            let result = column(cx).children(move |cx| {
                text(cx, label.as_str());
                label
            });
            assert_eq!(result.inner, "Owned child");
        })
        .unwrap();
    find(&engine, "Owned child");
}
