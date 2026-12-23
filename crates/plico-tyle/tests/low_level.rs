#![cfg(feature = "compiler")]

use plico_tree::{Size, TreeTester};
use plico_tyle::ScriptView;

#[derive(Clone, tyle::Tyle, Default)]
struct Model {
    count: i64,
}

fn script(body: &str) -> String {
    format!(
        r#"
pub fn view(state: Model) -> void {{
    {body}
}}
pub fn update(state: Model, action: str) -> Model {{
    if action == "scroll:50" {{ return Model {{ count: state.count+100 }}; }}
    if action == "entered" {{ return Model {{ count: state.count+1 }}; }}
    if action == "left" {{ return Model {{ count: state.count-1 }}; }}
    if action == "focus" {{ return Model {{ count: state.count+10 }}; }}
    if action == "blur" {{ return Model {{ count: state.count-10 }}; }}
    return state;
}}"#
    )
}

fn mount(body: &str) -> TreeTester<ScriptView<Model>> {
    let view = ScriptView::compile(&script(body), Model::default()).unwrap();
    TreeTester::with_viewport(view, Size::new(360., 220.))
}

#[test]
fn grid_tracks_control_real_layout() {
    let tester = mount(
        r#"
        let tracks=Vec<UiTrack>().push(UiTrack::Px(92.0)).push(UiTrack::Fr(1.0));
        grid().width_full().grid_columns(tracks).column_gap(8.0).show() {
            text("First").show();
            text("Second").show();
        };
    "#,
    );
    let first = tester.text_bounds("First").unwrap();
    let second = tester.text_bounds("Second").unwrap();
    assert!(
        (second.x0 - first.x0 - 100.).abs() < 1.0,
        "{first:?} {second:?}"
    );
}

#[test]
fn custom_button_tracks_edges_and_preserves_identity() {
    let mut tester = mount(
        r#"
        column().width_full().show(){
            button("Details","open").size(130.0,44.0)
                .on_hover("entered","left").on_focus("focus","blur").show_children(){
                    text("Inside").show();
                };
            button("Other","noop").show();
        };
    "#,
    );
    tester.move_pointer(25., 20.);
    assert_eq!(tester.view().state().count, 1);
    tester.move_pointer(26., 21.);
    tester.frame();
    assert_eq!(tester.view().state().count, 1);
    tester.move_pointer(290., 150.);
    assert_eq!(tester.view().state().count, 0);
    tester.press_key("Tab");
    assert_eq!(tester.view().state().count, 10);
    tester.press_key("Tab");
    assert_eq!(tester.view().state().count, 0);
}

#[test]
fn live_pose_and_opacity_retarget_on_host_clock() {
    let mut tester = mount(
        r#"
        let mut dx:f32=0.0;
        if state.count>0 {dx=80.0;}
        let motion=UiAnimation::Tween{milliseconds:200,ease:UiEase::Linear};
        column().group("Moving").live_pose(dx,0.0,1.0,motion).live_opacity(0.8,motion).show(){
            text("Move").show();
        };
    "#,
    );
    tester
        .source
        .update(|view| view.dispatch("entered".into()).unwrap());
    tester.frame();
    assert!(tester.frame_pending());
    tester.advance(std::time::Duration::from_millis(100));
    assert_eq!(tester.find("Moving").unwrap().bounds[0], 40.);
    assert_eq!(tester.source.tree.last_layout_runs(), 0);
    tester.advance(std::time::Duration::from_millis(150));
    assert_eq!(tester.find("Moving").unwrap().bounds[0], 80.);
    assert!(!tester.frame_pending());
    tester.set_reduced_motion(true);
    tester
        .source
        .update(|view| view.dispatch("left".into()).unwrap());
    tester.frame();
    assert!(!tester.frame_pending());
}

#[test]
fn reject_invalid_motion_and_mistyped_targets() {
    for body in [
        "column().axis(UiAxis::Horizontal).show() {};",
        "row().live_opacity(1.0, UiAnimation::Spring{milliseconds:120,bounce:1.5}).show() {};",
        "text(\"bad\").aria_heading(8).show();",
    ] {
        assert!(
            ScriptView::compile(&script(body), Model::default()).is_err(),
            "{body}"
        );
    }
}

#[test]
fn scroll_notifies_once_after_real_wheel_input() {
    use plico_renderer::{Point, UiEvent, WheelDeltaMode};
    let mut tester = mount(
        r#"
        scroll().size(180.0,100.0).on_scroll("scroll:").show(){
            column().width_full().height(900.0).show(){text("Top").show();};
        };
    "#,
    );
    tester.dispatch_event(UiEvent::scroll(
        Point { x: 30., y: 60. },
        [0., 50.],
        WheelDeltaMode::Pixel,
    ));
    tester.advance(std::time::Duration::from_millis(250));
    assert_eq!(tester.view().state().count, 100);
    tester.frame();
    assert_eq!(tester.view().state().count, 100);
}

#[test]
fn host_requests_require_activation_and_explicit_grant() {
    use plico_tree::prelude::*;
    use plico_tyle::{UiHost, UiRequest};
    use std::{cell::RefCell, rc::Rc};
    struct Parent {
        panel: ScriptView<Model>,
        host: Rc<UiHost>,
    }
    impl TreeView for Parent {
        fn show(&mut self, ui: &mut Ui<'_>) {
            ui.provide(self.host.clone(), |ui| self.panel.show(ui));
        }
    }
    let requests = Rc::new(RefCell::new(Vec::new()));
    let output = requests.clone();
    let host = Rc::new(UiHost {
        request: Some(Rc::new(move |req| output.borrow_mut().push(req))),
        ..Default::default()
    });
    let panel = ScriptView::compile(
        &script(
            r#"
        button("Copy","noop").on_activate(UiCommand::Copy("hello")).show();
    "#,
        ),
        Model::default(),
    )
    .unwrap();
    let mut ui = TreeTester::new(Parent { panel, host });
    assert!(requests.borrow().is_empty());
    ui.click("Copy");
    ui.frame();
    assert_eq!(
        requests.borrow().as_slice(),
        [UiRequest::Copy("hello".into())]
    );
}

#[test]
fn press_edges_are_separate_from_click() {
    use plico_renderer::{Point, UiEvent};
    let mut tester =
        mount(r#"button("Hold","noop").size(110.0,40.0).on_press("entered","left").show();"#);
    let [down, up] = UiEvent::click(Point { x: 25., y: 16. });
    tester.dispatch_event(down);
    assert_eq!(tester.view().state().count, 1);
    tester.dispatch_event(up);
    assert_eq!(tester.view().state().count, 0);
}

#[test]
fn drag_and_environment_dispatch_only_changes() {
    use plico_renderer::{Modifiers, Point, PointerPhase, UiEvent};
    use plico_tyle::NativeComponents;
    let source = script(
        r#"
        environment("env:").show();
        drag_area(DragOptions{label:"Drag",width:200.0,height:100.0,prefix:"drag:"}).show(){
            text("Drag me").show();
        };
    "#,
    )
    .replace(
        "return state;",
        r#"
        if action.starts_with("env:") {return Model{count:state.count+1};}
        if action.starts_with("drag:move,25,0") {return Model{count:state.count+10};}
        if action.starts_with("drag:release,") {return Model{count:state.count+100};}
        return state;"#,
    );
    let view = NativeComponents::default()
        .with_drag_area()
        .unwrap()
        .with_environment()
        .unwrap()
        .compile(&source, Model::default())
        .unwrap();
    let mut tester = TreeTester::new(view);
    tester.frame();
    assert_eq!(tester.view().state().count, 1);
    tester.resize(600, 400);
    assert_eq!(tester.view().state().count, 2);
    for (phase, x) in [
        (PointerPhase::Down, 10.),
        (PointerPhase::Move, 35.),
        (PointerPhase::Up, 35.),
    ] {
        tester.dispatch_event(UiEvent::mouse_drag(
            phase,
            Point { x, y: 20. },
            Modifiers::empty(),
        ));
    }
    assert_eq!(tester.view().state().count, 112);
}

#[test]
fn vector_canvas_replays_without_a_native_resource_handle() {
    let view = plico_tyle::NativeComponents::default()
        .with_canvas()
        .unwrap()
        .compile(
            &script(
                r#"
        let ops=Vec<DrawOp>().push(DrawOp::Rect{x:2.0,y:3.0,w:20.0,h:25.0,radius:3.0,rgba:255});
        canvas(32.0,32.0,ops).show();
    "#,
            ),
            Model::default(),
        )
        .unwrap();
    let tester = TreeTester::new(view);
    assert!(
        tester
            .scene
            .flattened()
            .commands
            .iter()
            .any(|cmd| matches!(cmd, plico_renderer::PaintCommand::Fill { .. }))
    );
}

#[test]
fn host_assets_and_shortcuts_only_use_granted_names() {
    use plico_renderer::PaintCommand;
    use plico_tree::prelude::*;
    use plico_tyle::{NativeComponents, UiAssets, UiHost};
    use std::rc::Rc;
    struct Parent {
        assets: Rc<UiAssets>,
        host: Rc<UiHost>,
        view: ScriptView<Model>,
    }
    impl TreeView for Parent {
        fn show(&mut self, ui: &mut Ui<'_>) {
            ui.provide(self.host.clone(), |ui| {
                ui.provide(self.assets.clone(), |ui| self.view.show(ui))
            });
        }
    }
    let mut assets = UiAssets::default();
    assets
        .shaders
        .insert("dots".into(), plico::effects::fluid_dots());
    assets.shaders.insert(
        "named".into(),
        plico::ShaderAsset::module(
            r#"
struct U { size: vec2f, time: f32, amount: f32, shade: vec3f, alpha: f32 };
@group(0) @binding(0) var<uniform> u: U;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let p = array<vec2f,3>(vec2f(-1.,-1.),vec2f(3.,-1.),vec2f(-1.,3.));
    return vec4f(p[i],0.,1.);
}
@fragment fn fs_main() -> @location(0) vec4f { return vec4f(u.shade*u.amount,u.alpha); }
"#,
        ),
    );
    assets.vectors.insert("square".into(),plico::SvgAsset::new(r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8"/></svg>"#));
    let mut host = UiHost::default();
    const KEYS: &[plico::Shortcut] = &[plico::Shortcut::new("F5", plico::Modifiers::empty())];
    host.shortcuts.insert("view".into(), KEYS);
    let source = script(
        r#"
        column().width_full().show(){
            shortcuts("view","key:").show();
            button("Activate","noop").show();
            let style = PictureStyle{width:32.0,height:32.0,radius:4.0,fit:.Contain,x:0.5,y:0.5,grayscale:false};
            svg("square","Plain",style,VectorEffect{rotation:0.0,spin_ms:0,tint:.None,transition:false}).show();
            svg("square","Square",style,VectorEffect{rotation:15.0,spin_ms:0,tint:.Some(255),transition:true}).show();
            shader("dots",64.0,64.0,Vec<f32>(),false,false).show();
            shader("unknown",64.0,64.0,Vec<f32>(),false,false).show();
            let params = Vec<ShaderOption>()
                .push(.Param{name:"amount",values:[0.5]})
                .push(.Param{name:"shade",values:[0.25,0.5,0.75]})
                .push(.Param{name:"alpha",values:[1.0]})
                .push(.Time(3.0)).push(.Paused(true));
            shader_with("named",32.0,32.0,Vec<f32>(),params).show();
        };
    "#,
    )
    .replace("entered", "key:0");
    let view = NativeComponents::default()
        .with_shortcuts()
        .unwrap()
        .with_shader()
        .unwrap()
        .with_shader_options()
        .unwrap()
        .with_svg()
        .unwrap()
        .compile(&source, Model::default())
        .unwrap();
    let mut tester = TreeTester::new(Parent {
        assets: Rc::new(assets),
        host: Rc::new(host),
        view,
    });
    let scene = tester.scene.flattened();
    assert_eq!(
        scene
            .commands
            .iter()
            .filter(|c| matches!(c, PaintCommand::Shader { .. }))
            .count(),
        2
    );
    assert!(
        scene
            .commands
            .iter()
            .any(|cmd| matches!(cmd, PaintCommand::Shader{effect,..}
      if effect.time() == 3. && effect.values().ends_with(&[0.25,0.5,0.75,1.])))
    );
    assert!(
        scene
            .commands
            .iter()
            .any(|c| matches!(c, PaintCommand::Svg { .. }))
    );
    assert!(scene.commands.iter().any(|c| matches!(
        c,
        PaintCommand::FilteredPicture {
            source: plico_renderer::PictureSource::RotatedSvg(_, 240),
            tint: Some(_),
            ..
        }
    )));
    tester.press_key("Tab");
    tester.press_key("F5");
    assert_eq!(tester.view().view.state().count, 1);
}

#[test]
fn host_slot_keeps_secret_editing_in_rust() {
    use plico_tree::prelude::*;
    use plico_tyle::{NativeComponents, UiSlots};
    use std::rc::Rc;
    struct Parent {
        slots: Rc<UiSlots>,
        view: ScriptView<Model>,
    }
    impl TreeView for Parent {
        fn show(&mut self, ui: &mut Ui<'_>) {
            ui.provide(Rc::clone(&self.slots), |ui| self.view.show(ui));
        }
    }
    let buffer = plico::TextBuffer::secret();
    let secret = buffer.clone();
    let mut slots = UiSlots::default();
    slots.0.insert(
        "master".into(),
        Rc::new(move |ui| {
            let response = password_input("Password", &secret).width_full().show(ui);
            response.submitted().then(|| "entered".into())
        }),
    );
    let source = script(
        r#"
        column().width_full().show(){
            host_slot("unavailable").show();
            host_slot("master").show();
        };
    "#,
    );
    assert!(ScriptView::compile(&source, Model::default()).is_err());
    let view = NativeComponents::default()
        .with_host_slot()
        .unwrap()
        .compile(&source, Model::default())
        .unwrap();
    let mut tester = TreeTester::new(Parent {
        slots: Rc::new(slots),
        view,
    });
    tester.press_key("Tab");
    tester.type_text("中文123");
    buffer.with_value(|value| assert_eq!(value, "中文123"));
    assert_eq!(tester.view().view.state().count, 0);
    tester.press_key("Enter");
    assert_eq!(tester.view().view.state().count, 1);
}

#[test]
fn controlled_input_tracks_edit_submission_focus_and_navigation() {
    use plico_tyle::NativeComponents;
    let source = script(
        r#"
        column().width_full().show() {
            text_input("Search", "", "edit:").width_full().height(38.0)
                .radius(8.0).placeholder("Filter").ime_enabled(true)
                .on_focus("focus","blur").on_navigation("nav:").on_submit("submit").show();
            button("Done", "done").show();
        };
    "#,
    )
    .replace("entered", "edit:字")
    .replace("scroll:50", "nav:next")
    .replace("left", "submit");
    let view = NativeComponents::default()
        .with_text_input()
        .unwrap()
        .compile(&source, Model::default())
        .unwrap();
    let mut t = TreeTester::new(view);
    t.focus_input("Search");
    assert_eq!(t.view().state().count, 10);
    t.type_text("字");
    assert_eq!(t.view().state().count, 11);
    t.press_key("ArrowDown");
    assert_eq!(t.view().state().count, 111);
    t.press_key("Enter");
    assert_eq!(t.view().state().count, 110);
    t.press_key("Tab");
    assert_eq!(t.view().state().count, 100);
}

#[test]
fn visibility_edges_follow_the_actual_scroll_clip() {
    use plico_renderer::{Point, UiEvent, WheelDeltaMode};
    let mut tester = mount(
        r#"
        column().align(UiAlign::Start).show(){ scroll().size(240.0,120.0).show(){
            box_().height(144.0).show();
            column().width_full().height(80.0)
                .on_in_view(0.5,UiEdges{ top:0.0,right:0.0,bottom:0.0,left:0.0 },"entered","left").show(){
                    text("Target").show();
                };
            box_().height(140.0).show();
        }; };
    "#,
    );
    assert_eq!(tester.view().state().count, 0);
    for (delta, expected) in [(48., 0), (48., 1), (15., 1), (-110., 0)] {
        tester.dispatch_event(UiEvent::scroll(
            Point { x: 30., y: 60. },
            [0., delta],
            WheelDeltaMode::Pixel,
        ));
        tester.advance(std::time::Duration::from_millis(250));
        tester.frame();
        assert_eq!(tester.view().state().count, expected, "delta {delta}");
    }
}

#[test]
fn hover_within_keeps_parent_active_between_siblings() {
    let mut t = mount(
        r#"
        column().size(180.0,100.0).on_hover_within("entered","left").show(){
            button("One","noop").size(180.0,50.0).show();
            button("Two","noop").size(180.0,50.0).show();
        };
    "#,
    );
    for (x, y, n) in [(40., 25., 1), (40., 75., 1), (220., 130., 0)] {
        t.move_pointer(x, y);
        assert_eq!(t.view().state().count, n);
    }
}

#[test]
fn committed_bounds_are_reported_once_per_resize() {
    let source = script(r#"column().size_full().on_layout("rect:").show(){text("Size").show();};"#)
        .replace("entered", "rect:0,0,360,220")
        .replace("focus", "rect:0,0,500,240");
    let view = ScriptView::compile(&source, Model::default()).unwrap();
    let mut t = TreeTester::with_viewport(view, Size::new(360., 220.));
    t.frame();
    assert_eq!(t.view().state().count, 1);
    t.resize(500, 240);
    t.frame();
    t.frame();
    assert_eq!(t.view().state().count, 11);
    assert!(!t.frame_pending());
}

#[test]
fn layout_observation_can_start_on_an_existing_node() {
    let source = script(
        r#"
        let root = column().size_full();
        let observed = if state.count > 0 { root.on_layout("r:") } else { root };
        observed.show() { button("Observe","entered").show(); };
    "#,
    )
    .replace("focus", "r:0,0,360,220");
    let view = ScriptView::compile(&source, Model::default()).unwrap();
    let mut t = TreeTester::with_viewport(view, Size::new(360., 220.));
    t.click_button("Observe");
    t.frame();
    t.frame();
    assert_eq!(t.view().state().count, 11);
}

#[test]
fn drag_scope_delivers_once_and_cancel_never_drops() {
    use plico_renderer::{Modifiers, Point, PointerPhase, UiEvent};
    let source = script(r#"
        drag_drop_scope(DragScope{enabled:true}).show(){
            row().size_full().show(){
                drag_source(DragItem{id:42,width:100.0,height:90.0}).show(){text("Item").show();};
                drop_target(DropZone{prefix:"zone:",width:120.0,height:90.0}).show(){text("Target").show();};
            };
        };
    "#).replace("entered","zone:enter,42").replace("left","zone:leave,42").replace("focus","zone:drop,42");
    let view = plico_tyle::NativeComponents::default()
        .with_drag_drop_scope()
        .unwrap()
        .with_drag_source()
        .unwrap()
        .with_drop_target()
        .unwrap()
        .compile(&source, Model::default())
        .unwrap();
    let mut t = TreeTester::new(view);
    for (phase, x, count) in [
        (PointerPhase::Down, 20., 0),
        (PointerPhase::Move, 130., 1),
        (PointerPhase::Move, 145., 1),
        (PointerPhase::Cancel, 145., 0),
        (PointerPhase::Down, 20., 0),
        (PointerPhase::Move, 140., 1),
        (PointerPhase::Up, 140., 11),
    ] {
        t.dispatch_event(UiEvent::mouse_drag(
            phase,
            Point { x, y: 40. },
            Modifiers::empty(),
        ));
        t.frame();
        assert_eq!(t.view().state().count, count, "{phase:?}");
    }
}

#[test]
fn rich_paragraph_shares_ranges_with_keyboard_and_accessibility() {
    use plico_renderer::SemanticRole;
    let mut t = mount(
        r#"
        let styles = Vec<UiTextSpan>().push(UiTextSpan{start:0,end:6,weight:700,italic:false,strikethrough:false,font_size_percent:.Some(120),color:.Some(.Accent)});
        let marks = Vec<UiHighlight>().push(UiHighlight{start:0,end:6,color:.Selection,radius:3.0});
        let links = Vec<UiLink>().push(UiLink{start:7,end:12,title:"Read guide",action:"entered"});
        text("中文 Guide").spans(styles).highlights(marks).inline_links(links).show();
    "#,
    );
    assert!(t.has_text("中文 Guide"));
    let link = t.node(SemanticRole::Link, "Guide");
    assert_eq!(
        link.relations.unwrap().description.as_deref(),
        Some("Read guide")
    );
    t.press_key("Tab");
    t.press_key("Enter");
    assert_eq!(t.view().state().count, 1);
    t.activate(SemanticRole::Link, "Guide");
    assert_eq!(t.view().state().count, 2);
}

#[test]
fn invalid_utf8_ranges_are_rejected_before_mount() {
    let code = script(
        r#"text("中文").inline_links(Vec<UiLink>().push(UiLink{start:1,end:3,title:"",action:"bad"})).show();"#,
    );
    let err = ScriptView::compile(&code, Model::default()).err().unwrap();
    assert!(err.to_string().contains("invalid inline link"), "{err}");
}

#[test]
fn pointer_and_navigation_are_scoped_to_descendants() {
    let source = script(
        r#"
        column().size_full().show(){
            column().size(150.0,90.0).on_pointer("p:").on_navigation("nav:").show(){
                button("Inside","noop").size(140.0,40.0).show();
            };
            button("Outside","noop").show();
        };
    "#,
    )
    .replace("entered", "p:10,10")
    .replace("focus", "p:20,10")
    .replace("left", "p:leave")
    .replace("scroll:50", "nav:ArrowRight");
    let view = ScriptView::compile(&source, Model::default()).unwrap();
    let mut t = TreeTester::with_viewport(view, Size::new(300., 200.));
    t.move_pointer(10., 10.);
    t.move_pointer(20., 10.);
    t.move_pointer(20., 10.);
    assert_eq!(t.view().state().count, 11);
    t.move_pointer(170., 10.);
    assert_eq!(t.view().state().count, 10);
    t.press_key("Tab");
    t.press_key("ArrowRight");
    assert_eq!(t.view().state().count, 110);
    t.press_key("Tab");
    t.press_key("ArrowRight");
    assert_eq!(t.view().state().count, 110);
}

#[test]
fn pull_to_refresh_and_viewport_use_one_scroll_mount() {
    use plico_renderer::{Modifiers, Point, PointerPhase, UiEvent};
    let source = script(
        r#"
        scroll().size_full().on_viewport("range:").on_pull_to_refresh("entered").show(){
            column().width_full().height(520.0).show(){text("Top").show();};
        };
    "#,
    )
    .replace("focus", "range:0,300,false");
    let view = ScriptView::compile(&source, Model::default()).unwrap();
    let mut t = TreeTester::with_viewport(view, Size::new(360., 220.));
    t.frame();
    assert_eq!(t.view().state().count, 10);
    for (dy, end, expected) in [
        (55., PointerPhase::Up, 10),
        (70., PointerPhase::Cancel, 10),
        (60., PointerPhase::Up, 11),
    ] {
        for (phase, y) in [
            (PointerPhase::Down, 50.),
            (PointerPhase::Move, 50. + dy),
            (end, 50. + dy),
        ] {
            t.dispatch_event(UiEvent::mouse_drag(
                phase,
                Point { x: 50., y },
                Modifiers::empty(),
            ));
        }
        t.frame();
        assert_eq!(t.view().state().count, expected);
    }
}

#[test]
fn custom_glass_and_progressive_blur_use_native_shader_surfaces() {
    let source = script(
        r#"
        column().size_full().show(){
            let glass = UiGlass::Custom(UiGlassOptions{
                style:.Lens,clarity:0.2,interactive:false,enabled:true,
                frost:0.3,tint:.OnAccent,tint_opacity:0.1,refraction:1.2,
                saturation:1.1,rim:0.4,bevel:12.0,animated:false,reduce_motion:false,
                fallback:.Panel
            });
            box_().size(120.0,60.0).radius(20.0).material(glass).show();
            scroll_edge(ScrollEdgeOptions{side:.Top,width:120.0,height:50.0,radius:8.0,tint:255,opacity:0.1}).show();
        };
    "#,
    );
    let view = plico_tyle::NativeComponents::default()
        .with_scroll_edge()
        .unwrap()
        .compile(&source, Model::default())
        .unwrap();
    let t = TreeTester::new(view);
    assert_eq!(
        t.scene
            .flattened()
            .commands
            .iter()
            .filter(|c| matches!(c, plico_renderer::PaintCommand::Shader { .. }))
            .count(),
        2
    );
}
