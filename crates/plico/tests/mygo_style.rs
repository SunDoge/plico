//! Interaction contract: MyGO 9b265767 ui/theme.go, widgets.go, textinput.go.
//! Default geometry follows Plico's CUI-derived design baseline.
use plico::{Engine, Key, Kind, Theme, prelude::*};

#[test]
fn default_metrics_form_one_concentric_four_point_system() {
    let metrics = plico::Metrics::default();
    assert_eq!(metrics.spacing, 4);
    if cfg!(target_os = "macos") {
        assert_eq!(metrics, plico::Metrics::macos());
    } else {
        assert_eq!(metrics.control_small(), 30);
        assert_eq!(metrics.control_medium(), 36);
        assert_eq!(metrics.control_large(), 44);
        assert_eq!(metrics.radius, 10);
    }
    assert_eq!(metrics.panel_radius(), metrics.radius + 4);
    assert_eq!(metrics.surface_radius(), metrics.radius + 8);
    assert_eq!(
        metrics.inset_radius(metrics.panel_radius(), 4),
        metrics.radius
    );
    assert_eq!(
        [
            metrics.icon_small(),
            metrics.icon_medium(),
            metrics.icon_large()
        ],
        [14, 16, 18]
    );
    assert_eq!(metrics.control_icon(), 16);

    let compact = plico::Metrics::compact();
    assert_eq!(compact.spacing, 4);
    assert_eq!(compact.control_medium(), 30);
    assert_eq!(compact.panel_radius(), 12);
    assert_eq!(compact.surface_radius(), 16);
    assert_eq!(compact.control_icon(), 14);
}

#[test]
fn light_and_dark_control_faces_keep_mygo_interaction_colors() {
    for (theme, text, accent, hover, pressed, danger) in [
        (
            Theme::light(),
            0x18181b,
            0x2563eb,
            0xe9e9ec,
            0xdddde1,
            0xdc2626,
        ),
        (
            Theme::dark(),
            0xf4f4f5,
            0x3b82f6,
            0x323236,
            0x3c3c41,
            0xef4444,
        ),
    ] {
        assert_eq!(theme.foreground, text);
        assert_eq!(theme.accent, accent);
        assert_eq!(theme.control_hover, hover);
        assert_eq!(theme.control_pressed, pressed);
        assert_eq!(theme.danger, danger);
        assert_eq!(theme.metrics.spacing, 4);
        assert_eq!(theme.metrics, plico::Metrics::default());
    }
}

#[test]
fn default_primary_button_text_has_contrast_in_all_active_states() {
    fn luminance(color: u32) -> f32 {
        let [r, g, b] = [16, 8, 0].map(|shift| {
            let channel = ((color >> shift) & 255) as f32 / 255.;
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    for theme in [Theme::light(), Theme::dark()] {
        let label = luminance(theme.on_accent);
        for fill in [theme.accent, theme.accent_hover, theme.accent_pressed] {
            let fill = luminance(fill);
            assert!((fill.max(label) + 0.05) / (fill.min(label) + 0.05) >= 4.5);
        }
    }
}

#[test]
fn ordinary_controls_use_reference_padding_without_shadows() {
    let mut engine = Engine::default();
    let metrics = plico::Metrics::macos();
    let buffer = TextBuffer::new();
    let mut popup = PopoverState::default();
    let mut selected = 1;
    let choices = [SelectOption::new("one", 1, "One")];
    engine.set_theme(Theme {
        metrics,
        ..Theme::light()
    });
    engine
        .frame_declarations(|cx| {
            button(cx).text("Ordinary");
            button(cx).text("Primary").primary();
            button(cx).text("Toolbar").ghost();
            text_input(cx, "Name", &buffer);
            select(cx, &mut popup, "Choice", &mut selected, &choices);
        })
        .unwrap();
    let children = engine.node(engine.root()).unwrap().children;
    let styles: Vec<_> = children
        .iter()
        .map(|e| engine.node(*e).unwrap().style)
        .collect();
    assert_eq!((metrics.font_size, metrics.label_size), (13, 12));
    assert_eq!(styles.len(), 5);
    for style in &styles {
        assert_eq!(style.shadow, None);
        assert_eq!(style.ambient_shadow, None);
        assert_eq!(style.radius, 6.);
        assert_eq!(style.min_height, Some(32.));
        assert_eq!(style.font_size, 13);
    }
    assert_eq!(styles[0].padding_x, Some(14.));
    assert_eq!(styles[0].padding_y, Some(6.));
    assert_eq!(styles[0].border_width, 1.);
    assert_eq!(styles[1].background, Some(Color::Accent));
    assert_eq!(styles[1].border_width, 0.);
    assert_eq!(styles[2].background, None);
    assert_eq!(styles[2].border_width, 0.);
    assert_eq!(styles[3].padding_x, Some(10.));
    assert_eq!(styles[3].padding_y, Some(6.));
    assert_eq!(engine.node(children[3]).unwrap().kind, Kind::TextInput);
}

#[test]
fn toolbar_composes_ordinary_buttons_and_restores_the_outer_appearance() {
    let mut engine = Engine::default();
    engine
        .frame_declarations(|cx| {
            toolbar(cx).children(|cx| {
                column(cx).children(|cx| {
                    button(cx).text("Toolbar child");
                    button(cx).text("Toolbar primary").primary();
                });
            });
            button(cx).text("Outside");
        })
        .unwrap();
    fn find(engine: &Engine, id: plico::Entity, label: &str) -> Option<plico::Entity> {
        let node = engine.node(id).unwrap();
        if matches!(node.kind, Kind::Button | Kind::ButtonBase)
            && engine.accessible_name(id).as_deref() == Some(label)
        {
            return Some(id);
        }
        node.children
            .iter()
            .find_map(|child| find(engine, *child, label))
    }
    let style = |label| {
        let id = find(&engine, engine.root(), label).unwrap();
        engine.node(id).unwrap().style
    };
    let toolbar = style("Toolbar child");
    assert_eq!(toolbar.background, None);
    assert_eq!(toolbar.border_width, 0.);
    assert_eq!(toolbar.padding_x, Some(10.));
    let primary = style("Toolbar primary");
    assert_eq!(primary.background, Some(Color::Accent));
    assert_eq!(primary.hover_background, Some(Color::AccentHover));
    assert_eq!(style("Outside").background, Some(Color::Control));
    assert_eq!(style("Outside").border_width, 1.);
}

#[test]
fn toggle_buttons_share_track_metrics_but_keep_context_specific_pressed_faces() {
    for theme in [Theme::light(), Theme::dark()] {
        let mut engine = Engine::default();
        engine.set_theme(theme);
        let (mut normal, mut toolbar_on, mut off, mut on) = (true, true, false, true);
        engine
            .frame_declarations(|cx| {
                toggle_button(cx, "Normal", &mut normal)
                    .set_key(Key::Static("normal"))
                    .response();
                toolbar(cx).key("toolbar").children(|cx| {
                    toggle_button(cx, "Toolbar", &mut toolbar_on)
                        .set_key(Key::Static("toolbar-toggle"))
                        .response();
                });
                toggle_group(cx, "Group")
                    .set_key(Key::Static("group"))
                    .children(|cx| {
                        toggle_button(cx, "Off", &mut off)
                            .set_key(Key::Static("off"))
                            .response();
                        toggle_button(cx, "On", &mut on)
                            .set_key(Key::Static("on"))
                            .response();
                    });
            })
            .unwrap();
        let root = engine.root();
        let style = |parent, key| {
            engine
                .node(engine.find(parent, key).unwrap())
                .unwrap()
                .style
        };
        let group = engine.find(root, "group").unwrap();
        let toolbar = engine.find(root, "toolbar").unwrap();
        assert_eq!(style(root, "normal").border_width, 1.);
        assert_eq!(
            style(root, "normal").background,
            Some(Color::ControlPressed)
        );
        assert_eq!(style(toolbar, "toolbar-toggle").border_width, 0.);
        assert_eq!(
            style(toolbar, "toolbar-toggle").background,
            Some(Color::ControlPressed)
        );
        let track = style(root, "group");
        assert_eq!((track.gap, track.padding, track.border_width), (2., 2., 1.));
        let (off, on) = (style(group, "off"), style(group, "on"));
        assert_eq!(off.radius, f32::from(theme.metrics.radius) - 2.);
        assert_eq!(off.background, None);
        assert_eq!(
            on.background,
            Some(if theme.is_dark() {
                Color::ControlPressed
            } else {
                Color::Surface
            })
        );
        assert_eq!(on.shadow.unwrap().opacity, 0.12);
    }
}

#[test]
fn bare_editor_does_not_repeat_its_composite_field_chrome() {
    let mut engine = Engine::default();
    let buffer = TextBuffer::new();
    engine
        .frame_declarations(|cx| {
            text_input(cx, "Bare", &buffer).unstyled();
        })
        .unwrap();
    let id = engine.node(engine.root()).unwrap().children[0];
    let style = engine.node(id).unwrap().style;
    assert_eq!(style.padding, 0.);
    assert_eq!(style.padding_x, None);
    assert_eq!(style.padding_y, None);
    assert_eq!(style.min_height, Some(22.));
    assert_eq!(style.background, None);
    assert_eq!(style.border_width, 0.);
    assert!(!style.control_chrome);
}

#[test]
fn calendar_uses_mygo_day_geometry_and_accent_selection_without_an_extra_card() {
    use plico::{CalendarDate, CalendarState, WeekStart};
    let mut engine = Engine::default();
    let selected = CalendarDate::new(2026, 10, 8).unwrap();
    let today = CalendarDate::new(2026, 10, 4).unwrap();
    let mut state = CalendarState::new(selected).with_selected(selected);
    engine
        .frame_declarations(|cx| {
            calendar_with(cx, &mut state, WeekStart::Sunday, Some(today));
        })
        .unwrap();
    fn find(engine: &Engine, id: plico::Entity, chosen: bool, today: bool) -> Option<plico::Style> {
        let node = engine.node(id).unwrap();
        if node.kind == Kind::ButtonBase
            && ((chosen && node.style.background == Some(Color::Accent))
                || (today && node.style.border_color == Color::Accent))
        {
            return Some(node.style);
        }
        node.children
            .iter()
            .find_map(|id| find(engine, *id, chosen, today))
    }
    let day = find(&engine, engine.root(), true, false).unwrap();
    assert_eq!(day.height, Some(28.));
    assert_eq!(day.radius, f32::from(plico::Metrics::default().radius));
    assert_eq!(day.foreground, Color::OnAccent);
    assert_eq!(day.border_width, 0.);
    assert_eq!(
        find(&engine, engine.root(), false, true)
            .unwrap()
            .border_width,
        1.
    );
    let outer = engine
        .node(engine.node(engine.root()).unwrap().children[0])
        .unwrap();
    assert_eq!(outer.style.background, None);
    assert_eq!(outer.style.border_width, 0.);
}

#[test]
fn badges_avatars_and_progress_use_the_mygo_reference_recipes() {
    let mut engine = Engine::default();
    engine
        .frame_declarations(|cx| {
            badge(cx, "12");
            avatar(cx).fallback("A");
            progress(cx, "Download", 0.5);
        })
        .unwrap();
    let children = engine.node(engine.root()).unwrap().children;
    let badge = engine.node(children[0]).unwrap().style;
    assert_eq!(badge.padding_x, Some(6.));
    assert_eq!(badge.padding_y, Some(0.));
    assert_eq!(badge.background, Some(Color::Foreground));
    assert_eq!(badge.background_alpha, 0.1);
    assert_eq!(badge.corner_smoothing, 1.);
    let avatar = engine.node(children[1]).unwrap();
    let avatar_size = engine.theme().metrics.font_size as f32 * 2.25;
    assert_eq!(avatar.style.width, Some(avatar_size));
    assert_eq!(avatar.style.height, Some(avatar_size));
    assert_eq!(avatar.style.corner_smoothing, 1.);
    assert_eq!(avatar.style.background, Some(Color::Literal(0xbf6d58)));
    assert_eq!(
        engine.node(avatar.children[0]).unwrap().style.font_weight,
        600
    );
    let progress = engine.node(children[2]).unwrap();
    let track = engine.node(progress.children[1]).unwrap().style;
    assert_eq!(track.height, Some(6.));
    assert_eq!(track.radius, 3.);
    assert_eq!(track.background, Some(Color::Border));
}

#[test]
fn named_avatar_initials_and_badge_override() {
    let mut engine = Engine::default();
    for (name, expected) in [
        ("  élise—von Berg", "ÉB"),
        ("王", "王"),
        ("a²b", "AB"),
        ("🦀", ""),
        ("8-bit 9", "89"),
    ] {
        engine
            .frame_declarations(|cx| {
                avatar(cx).name(name);
                badge_colored(cx, "New", Color::Accent, Color::OnAccent);
            })
            .unwrap();
        let children = engine.node(engine.root()).unwrap().children;
        let avatar = engine.node(children[0]).unwrap();
        assert_eq!(avatar.semantic_label, Some(name));
        assert_eq!(engine.node(avatar.children[0]).unwrap().text, expected);
        let badge = engine.node(children[1]).unwrap();
        assert_eq!(badge.style.background, Some(Color::Accent));
        assert_eq!(badge.style.background_alpha, 1.);
        assert_eq!(badge.style.foreground, Color::OnAccent);
    }
}
