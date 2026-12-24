use plico_renderer::SemanticRole;
use plico_tree::{TreeTester, prelude::*};
use plico_ui::{ControlSize, SelectionState, TextRole, desktop_theme};

#[derive(Default)]
struct Demo {
    selected: bool,
    dark: bool,
}

impl TreeView for Demo {
    fn theme(&self) -> Theme {
        desktop_theme(self.dark)
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().width(240.).show(ui, |ui| {
            let state = SelectionState::new(self.selected, false);
            if plico_ui::sidebar_item("Books", state, 1)
                .show_children(ui, |ui| {
                    TextRole::Body.text("书籍 Books").show(ui);
                })
                .clicked()
            {
                self.selected = true;
                ui.request_rebuild();
            }
            plico_ui::icon_button("Add", ControlSize::Regular)
                .disabled(true)
                .show_children(ui, |_| {});
            plico_ui::settings_group().show(ui, |ui| {
                plico_ui::choice_row("Mode", &mut self.dark, &[("Light", false), ("Dark", true)])
                    .show(ui);
            });
        });
    }
}

#[test]
fn desktop_roles_keep_geometry_and_interaction() {
    let mut ui = TreeTester::new(Demo::default());
    let [l, t, r, b] = ui.node(SemanticRole::Button, "Books").bounds;
    assert_eq!(b - t, 32.);
    ui.click_point((l + r) / 2., (t + b) / 2.);
    assert!(ui.view().selected);
    let add = ui.node(SemanticRole::Button, "Add");
    assert!(add.disabled);
    let [x, y, right, bottom] = add.bounds;
    assert_eq!((right - x, bottom - y), (24., 24.));
    let [x, y, right, bottom] = ui.node(SemanticRole::Button, "Dark").bounds;
    ui.click_point((x + right) / 2., (y + bottom) / 2.);
    assert_eq!(
        ui.node(SemanticRole::Button, "Dark").bounds,
        [x, y, right, bottom]
    );
    assert!(ui.view().dark);
    assert_eq!(ui.node(SemanticRole::Button, "Books").bounds, [l, t, r, b]);
}

#[test]
fn selection_only_claims_accent_in_the_focused_pane() {
    for dark in [false, true] {
        let theme = desktop_theme(dark);
        assert_eq!(theme.metrics.control_height, 24);
        let inactive = SelectionState::new(true, false);
        assert_eq!(inactive.fill(), Color::Selection);
        assert_eq!(inactive.foreground(Color::Muted), Color::Muted);
        let active = SelectionState::new(true, true);
        assert_eq!(active.fill(), Color::Accent);
        assert_eq!(active.foreground(Color::Muted), Color::OnAccent);
        assert_eq!(SelectionState::new(false, true), SelectionState::Idle);
    }
}

#[test]
fn native_type_scale_does_not_move_sidebar_rows() {
    use plico_ui::{Leading, SidebarSize};
    for (role, size, line, weight) in [
        (TextRole::Body, 13., 16., 400),
        (TextRole::Headline, 13., 16., 700),
        (TextRole::Title1, 22., 26., 400),
        (TextRole::Title2, 17., 22., 400),
        (TextRole::Title3, 15., 20., 400),
        (TextRole::Callout, 12., 15., 400),
        (TextRole::Caption, 10., 13., 400),
        (TextRole::LargeTitle, 26., 32., 400),
    ] {
        let style = role.style();
        assert_eq!(
            (style.size, style.line_height, style.weight),
            (size, line, weight)
        );
        assert_eq!(role.leading(Leading::Tight).line_height, line - 2.);
        assert_eq!(role.leading(Leading::Loose).line_height, line + 2.);
    }
    for (size, row, header) in [
        (SidebarSize::Small, 24., 18.),
        (SidebarSize::Medium, 32., 18.),
        (SidebarSize::Large, 40., 20.),
    ] {
        assert_eq!((size.row_height(), size.header_height()), (row, header));
    }
}

struct Field {
    size: ControlSize,
    value: String,
}
impl TreeView for Field {
    fn theme(&self) -> Theme {
        desktop_theme(false)
    }
    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().padding(8.).gap(6.).show(ui, |ui| {
            self.size
                .field(text_input("Name", &mut self.value))
                .width(160.)
                .show(ui);
            self.size.button("Save").show(ui);
        });
    }
}

#[test]
fn all_control_sizes_preserve_caret_and_keyboard_navigation() {
    use plico_renderer::FrameSource;
    for (size, h) in [
        (ControlSize::Mini, 16.),
        (ControlSize::Small, 20.),
        (ControlSize::Regular, 24.),
        (ControlSize::Large, 28.),
        (ControlSize::ExtraLarge, 36.),
    ] {
        let mut tree = TreeTester::new(Field {
            size,
            value: String::new(),
        });
        let [l, t, r, b] = tree.node(SemanticRole::TextInput, "Name").bounds;
        let [_, top, _, bottom] = tree.node(SemanticRole::Button, "Save").bounds;
        assert_eq!((b - t, bottom - top), (h, h));
        tree.click_point(l + 2., (t + b) / 2.);
        tree.type_text("中文 Mixed");
        assert_eq!(tree.view().value, "中文 Mixed");
        let caret = tree
            .source
            .ime_state()
            .unwrap()
            .cursor_area
            .map(|v| v as f32);
        assert!(
            caret[0] >= l && caret[0] <= r && caret[1] >= t && caret[3] <= b,
            "{size:?} {caret:?} {t}..{b}"
        );
        tree.press_key("Tab");
        assert_eq!(
            tree.semantics().focus,
            Some(tree.node(SemanticRole::Button, "Save").id)
        );
    }
}

#[test]
fn toolbar_material_is_scoped_and_respects_accessibility() {
    use plico_ui::SurfaceRole::{self, Content, OverGlass, Toolbar};
    #[derive(Default)]
    struct Roles(Vec<SurfaceRole>);
    impl TreeView for Roles {
        #[component]
        fn show(&mut self, ui: &mut Ui<'_>) {
            self.0.clear();
            row().show(ui, |ui| {
                plico_ui::toolbar_surface(LiquidGlass::window()).show(ui, |ui| {
                    plico_ui::nova::toolbar_button(ui, "Back").show(ui);
                    plico_ui::nova::toolbar_button(ui, "Next").show(ui);
                    self.0.push(SurfaceRole::current(ui));
                    Content.show(ui, |ui| self.0.push(SurfaceRole::current(ui)));
                    self.0.push(SurfaceRole::current(ui));
                });
            });
            self.0.push(SurfaceRole::current(ui));
        }
    }
    let mut tree = TreeTester::new(Roles::default());
    assert_ne!(
        tree.node(SemanticRole::Button, "Back").bounds,
        tree.node(SemanticRole::Button, "Next").bounds
    );
    assert_eq!(tree.view().0, [OverGlass, Content, OverGlass, Content]);
    let glass_faces = |tree: &TreeTester<Roles>| {
        tree.scene.flattened().commands.iter().filter(|command| {
            matches!(command, plico_renderer::PaintCommand::Shader { effect, .. } if effect.reads_backdrop())
        }).count()
    };
    assert_eq!(glass_faces(&tree), 2);
    for reduce_transparency in [true, false] {
        tree.source
            .tree
            .set_display_preferences(plico::DisplayPreferences {
                reduce_transparency,
                high_contrast: !reduce_transparency,
                ..Default::default()
            });
        tree.frame();
        assert_eq!(tree.view().0, [Toolbar, Content, Toolbar, Content]);
        assert_eq!(glass_faces(&tree), 0);
    }
    tree.source.tree.set_display_preferences(Default::default());
    tree.frame();
    assert_eq!(glass_faces(&tree), 2);
}

struct Preferences {
    compact: bool,
    language: usize,
}

impl TreeView for Preferences {
    fn theme(&self) -> Theme {
        if self.compact {
            plico_ui::compact_theme(true)
        } else {
            desktop_theme(false)
        }
    }

    #[component]
    fn show(&mut self, ui: &mut Ui<'_>) {
        column().width_full().show(ui, |ui| {
            plico_ui::choice_row(
                "Language",
                &mut self.language,
                &[("System language", 0), ("English", 1), ("简体中文", 2)],
            )
            .show(ui);
        });
    }
}

#[test]
fn preference_buttons_wrap_as_units_and_follow_density() {
    for (compact, height) in [(false, 20.), (true, 16.)] {
        let mut ui = TreeTester::new(Preferences {
            compact,
            language: 0,
        });
        ui.resize(170, 180);
        let bounds = |ui: &TreeTester<Preferences>| {
            ["System language", "English", "简体中文"]
                .map(|label| ui.node_bounds(SemanticRole::Button, label))
        };
        let initial = bounds(&ui);
        for [left, top, right, bottom] in initial {
            assert!(left >= 0. && right <= 170. && right > left, "{initial:?}");
            assert_eq!(bottom - top, height);
        }
        assert!(initial[2][1] > initial[0][3]);
        ui.click_button("简体中文");
        assert_eq!(ui.view().language, 2);
        assert_eq!(bounds(&ui), initial);
    }
}
