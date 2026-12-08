use plico::SvgAsset;
use plico_renderer::{PaintCommand, SvgDocument, svg::usvg};
use plico_tree::{TreeTester, prelude::*};
use std::{sync::Arc, time::Duration};

static ICON: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 2h20v20H2Z" fill="#285bd6"/></svg>"##,
);
static THEMED: SvgAsset = SvgAsset::new(
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M2 2h20v20H2Z" fill="currentColor"/></svg>"##,
);
static BAD: SvgAsset = SvgAsset::new("not an SVG");

struct Icons {
    visible: bool,
    asset: &'static SvgAsset,
    animate_width: bool,
}

impl TreeView for Icons {
    fn show(&mut self, ui: &mut Ui<'_>) {
        if self.visible {
            let width = ui.animate_to(
                if self.animate_width { 48. } else { 24. },
                Animation::tween(Duration::from_millis(200), Easing::Linear),
            );
            row().show(ui, |ui| {
                svg(self.asset)
                    .size(width, 24.)
                    .color(Color::Literal(0xff0000))
                    .show(ui);
                svg(self.asset)
                    .size(24., 24.)
                    .color(Color::Literal(0x0000ff))
                    .show(ui);
                svg(self.asset)
                    .size(24., 24.)
                    .color(Color::Literal(0xff0000))
                    .show(ui);
            });
        }
    }
}

fn documents(test: &TreeTester<Icons>) -> Vec<SvgDocument> {
    test.scene
        .flattened()
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCommand::Svg { document, .. } => Some(document.clone()),
            _ => None,
        })
        .collect()
}

fn fill(document: &SvgDocument) -> usvg::Color {
    let [usvg::Node::Path(path)] = document.0.root().children() else {
        panic!("test SVG should contain one path");
    };
    let usvg::Paint::Color(color) = path.fill().unwrap().paint() else {
        panic!("test SVG should use a solid fill");
    };
    *color
}

#[test]
fn identical_svg_assets_share_parsed_resource_across_nodes_and_animation_frames() {
    let mut test = TreeTester::new(Icons {
        visible: true,
        asset: &ICON,
        animate_width: false,
    });
    let svg = documents(&test);
    assert_eq!(svg.len(), 3);
    assert!(
        svg.iter()
            .all(|document| Arc::ptr_eq(&svg[0].0, &document.0))
    );
    assert!(test.source.tree.svg_diagnostics().next().is_none());
    assert!(test.semantics().nodes.iter().all(|node| {
        node.label
            .as_ref()
            .is_none_or(|label| !label.contains("<svg"))
    }));

    test.source.update(|view| view.animate_width = true);
    test.frame();
    test.advance(Duration::from_millis(120));
    let animated = documents(&test);
    assert_eq!(animated.len(), 3);
    assert!(
        animated
            .iter()
            .all(|document| Arc::ptr_eq(&svg[0].0, &document.0))
    );

    test.source.update(|view| view.asset = &THEMED);
    test.frame();
    let themed = documents(&test);
    assert_eq!(themed.len(), 3);
    assert!(Arc::ptr_eq(&themed[0].0, &themed[2].0));
    assert!(!Arc::ptr_eq(&themed[0].0, &themed[1].0));
    assert_eq!(fill(&themed[0]), usvg::Color::new_rgb(255, 0, 0));
    assert_eq!(fill(&themed[1]), usvg::Color::new_rgb(0, 0, 255));
}

#[test]
fn malformed_assets_report_once_and_release_diagnostics_on_unmount() {
    let mut test = TreeTester::new(Icons {
        visible: true,
        asset: &BAD,
        animate_width: false,
    });
    let errors = |test: &TreeTester<Icons>| test.source.tree.svg_diagnostics().collect::<Vec<_>>();
    let initial = errors(&test);
    assert_eq!(initial.len(), 1);
    assert!(documents(&test).is_empty());

    test.source.update(|view| view.visible = false);
    test.frame();
    assert!(errors(&test).is_empty());
    test.source.update(|view| view.visible = true);
    test.frame();
    let remounted = errors(&test);
    assert_eq!(remounted.len(), 1);
    assert!(Arc::ptr_eq(&initial[0], &remounted[0]));

    test.source.update(|view| view.asset = &ICON);
    test.frame();
    assert!(errors(&test).is_empty());
    test.source.update(|view| view.asset = &BAD);
    test.frame();
    let switched = errors(&test);
    assert_eq!(switched.len(), 1);
    assert!(Arc::ptr_eq(&initial[0], &switched[0]));
}
