//! MyGO Gallery card commands, shared by the context target and More button.
//! @name Card actions
use plico::prelude::*;

#[derive(Clone, Copy, PartialEq)]
struct Card {
    pinned: bool,
    zoom: &'static str,
    label: &'static str,
}
const DUPLICATE: Shortcut = Shortcut::primary("d");

#[component]
fn commands(cx: &mut UiContext, card: &mut Card) {
    if menu_item(cx, "Duplicate").shortcut(DUPLICATE).clicked() {
        card.label = "Duplicated";
    }
    if menu_item(cx, "Pinned").checked(card.pinned).clicked() {
        card.pinned = !card.pinned;
    }
    submenu(cx, "Zoom", |cx| {
        for size in ["Small", "Medium", "Large"] {
            if menu_item(cx, size)
                .key(size)
                .radio(card.zoom == size)
                .clicked()
            {
                card.zoom = size;
            }
        }
    });
    separator(cx);
    if menu_item(cx, "Delete").disabled(card.pinned).clicked() {
        card.label = "Deleted";
    }
}

#[component]
#[rustfmt::skip]
pub(super) fn preview(cx: &mut UiContext) {
    let source = cx.state(|| Card {
        pinned: false,
        zoom: "Medium",
        label: "Right-click me",
    });
    let mut card = source.get();
    let more = cx.state(PopoverState::default);
    let mut open = more.get();
    let context = cx.state(|| std::cell::RefCell::new(ContextMenuState::default()));
    let target = cx.popover_anchor("card");
    let panel = menu_panel_style(cx.theme());
    let radius = f32::from(cx.theme().metrics.radius);
    row(cx).focusable().aria_label("Card").context_menu_anchor(target).gap(4.).align(Align::Center).padding(2.)
        .padding_left(12.).radius(radius).border(1., Color::Border) + |cx|
    {
        if cx.scoped_shortcuts(&[DUPLICATE]).is_some() {
            card.label = "Duplicated";
        }
        text(cx, card.label);
        menu_base(cx, &mut open, "More").trigger_style(plico::Style {
            padding: 4.,
            radius,
            hover_background: Some(Color::ControlHover),
            ..Default::default()
        }).panel_style(panel).children(
            |cx, _| {
                icon(cx, &crate::icons::ELLIPSIS).size(16., 16.);
            },
            |cx| commands(cx, &mut card),
        );
    };
    context_menu_base(cx, target, &mut context.read().borrow_mut(), "Card actions").panel_style(panel)
        .children(|cx| commands(cx, &mut card));
    source.set(card);
    more.set(open);
}
