use super::*;
use crate::text_field;
use plico_tree::widgets::{button, button_base, column, scroll, svg_source, text, text_input};

const SQUARE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" fill="currentColor"/></svg>"#;

#[test]
fn native_text_svg_and_remount_follow_the_retained_tree() {
    let driver = Driver::init(480, 800);
    let mut adapter = TreeAdapter::new(&driver).unwrap();
    let mut tree = Tree::new();
    let mut name = String::from("initial");
    let password = plico::TextBuffer::secret();
    let mut submitted = false;

    let mut declare = |tree: &mut Tree, reveal, foreground| {
        tree.declare(|ui| {
            column().show(ui, |ui| {
                submitted = text_input("Network", &mut name)
                    .placeholder("SSID")
                    .width(350.)
                    .height(54.)
                    .font_size(24.)
                    .show(ui)
                    .submitted;
                text_field(&password)
                    .placeholder("Passphrase")
                    .password_visible(reveal)
                    .width(350.)
                    .height(54.)
                    .show(ui);
                svg_source(SQUARE).size(20., 20.).color(foreground).show(ui);
            });
        });
    };
    declare(&mut tree, false, Color::Accent);
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.stats().svg_rasterizations, 1);
    assert!(adapter.svg_cache_bytes() >= 20 * 20 * 4);
    let name_id = tree
        .find_widget::<TextInputWidget>(|input| input.label == "Network")
        .unwrap();
    let password_id = tree.find_widget::<NativeTextField>(|_| true).unwrap();
    let editor = adapter.nodes[&name_id].widget.object();
    let masked = adapter.nodes[&password_id].widget.object();
    assert!(unsafe { sys::lv_textarea_get_password_mode(masked) });
    assert!(adapter.send_click(name_id));
    adapter.dispatch(&mut tree);
    assert_eq!(adapter.editing, Some(name_id));
    with_cstr("café", |value| unsafe {
        sys::lv_textarea_set_text(editor, value)
    });
    unsafe {
        sys::lv_obj_send_event(
            editor,
            sys::lv_event_code_t_LV_EVENT_READY,
            std::ptr::null_mut(),
        )
    };
    with_cstr("secret", |value| unsafe {
        sys::lv_textarea_set_text(masked, value)
    });
    assert_eq!(adapter.dispatch(&mut tree), 3);
    assert_eq!(adapter.editing, None);
    declare(&mut tree, true, Color::Foreground);
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.stats().svg_rasterizations, 1);
    assert!(!unsafe { sys::lv_textarea_get_password_mode(masked) });
    assert_eq!(name, "café");
    assert!(submitted);
    assert!(password.text().is_none());
    assert!(password.with_value(|value| value == "secret"));
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.stats().svg_rasterizations, 0);
    assert_eq!(adapter.stats().text_updates, 0);
    assert_eq!(adapter.dispatch(&mut tree), 0);

    tree.declare(|ui| {
        button("Action")
            .key("action")
            .icon(&plico::SvgAsset::new(SQUARE))
            .show(ui);
    });
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.stats().svg_rasterizations, 1);
    assert!(adapter.svg_cache_bytes() > 0);
    let action = tree
        .find_widget::<ButtonWidget>(|button| button.label == "Action")
        .unwrap();
    assert!(adapter.button_label_bounds(action).is_some());
    assert!(adapter.send_click(action));

    let mut activated = false;
    tree.declare(|ui| {
        activated = button_base("Action")
            .key("action")
            .show_children(ui, |ui| {
                svg_source(SQUARE).size(16., 16.).show(ui);
                text("Action").show(ui);
            })
            .clicked();
    });
    adapter.sync(&tree).unwrap();
    assert!(!activated);
    assert_eq!(
        tree.find_widget::<ButtonWidget>(|button| button.label == "Action"),
        Some(action)
    );
    assert_eq!(adapter.dispatch(&mut tree), 0);
    assert_eq!(adapter.button_label_bounds(action), None);
    assert_eq!(adapter.stats().removed, 1);
    assert_eq!(adapter.stats().created, 3);
    assert_eq!(adapter.stats().svg_rasterizations, 1);
    tree.declare(|_| {});
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.svg_cache_bytes(), 0);

    let declare_scroll = |tree: &mut Tree, axis| {
        tree.declare(|ui| {
            scroll()
                .key("scroll")
                .axis(axis)
                .size(200., 100.)
                .show(ui, |ui| {
                    text("Item").show(ui);
                });
        });
    };
    declare_scroll(&mut tree, ScrollAxis::Horizontal);
    adapter.sync(&tree).unwrap();
    let id = tree.find_widget::<ScrollWidget>(|_| true).unwrap();
    let object = adapter.nodes[&id].widget.object();
    assert_eq!(
        unsafe { sys::lv_obj_get_scroll_dir(object) },
        sys::lv_dir_t_LV_DIR_HOR
    );
    declare_scroll(&mut tree, ScrollAxis::Vertical);
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.nodes[&id].widget.object(), object);
    assert_eq!(
        unsafe { sys::lv_obj_get_scroll_dir(object) },
        sys::lv_dir_t_LV_DIR_VER
    );

    let declare_bar = |tree: &mut Tree, width| {
        tree.declare(|ui| {
            column().width(width).height(40.).show(ui, |_| {});
        });
    };
    declare_bar(&mut tree, 100.);
    adapter.sync(&tree).unwrap();
    let bar = tree.find_widget::<FlexWidget>(|_| true).unwrap();
    let bar_object = adapter.object_id(bar);
    let width = |adapter: &TreeAdapter| {
        let [left, _, right, _] = adapter.bounds(bar).unwrap();
        right - left + 1
    };
    assert_eq!(width(&adapter), 100);

    for target in [140., 180.] {
        declare_bar(&mut tree, target);
        adapter.sync_deferred(&tree).unwrap();
        assert_eq!(adapter.stats().visited_nodes, 2);
        assert_eq!(adapter.stats().applied_nodes, 1);
        assert_eq!(adapter.stats().property_writes, 1);
        assert_eq!(width(&adapter), 100);
    }
    unsafe { sys::lv_refr_now(sys::lv_display_get_default()) };
    assert_eq!(width(&adapter), 180);
    assert_eq!(adapter.object_id(bar), bar_object);

    declare_bar(&mut tree, 220.);
    adapter.sync_deferred(&tree).unwrap();
    adapter.sync(&tree).unwrap();
    assert_eq!(adapter.stats().property_writes, 0);
    assert_eq!(adapter.stats().applied_nodes, 0);
    assert_eq!(width(&adapter), 220);

    let declare_flex = |tree: &mut Tree, reverse| {
        tree.declare(|ui| {
            column().size(200., 160.).reverse(reverse).show(ui, |ui| {
                text("First").show(ui);
                text("Second").show(ui);
            });
        });
    };
    let text_top = |tree: &Tree, adapter: &TreeAdapter, label| {
        let id = tree
            .find_widget::<TextWidget>(|widget| widget.content == label)
            .unwrap();
        adapter.bounds(id).unwrap()[1]
    };
    declare_flex(&mut tree, true);
    adapter.sync(&tree).unwrap();
    assert!(text_top(&tree, &adapter, "First") > text_top(&tree, &adapter, "Second"));
    declare_flex(&mut tree, false);
    adapter.sync(&tree).unwrap();
    assert!(text_top(&tree, &adapter, "First") < text_top(&tree, &adapter, "Second"));
    assert_eq!(adapter.stats().created, 0);
}
