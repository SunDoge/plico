//! Element tooltip from MyGO ui/inspector_overlay.go.
use super::super::{markup, path};
use super::Rect;
use crate::{Entity, Key, Kind, prelude::*};
pub(super) fn show(
    cx: &mut UiContext,
    root: Entity,
    id: Entity,
    margin: Rect,
    [width, height]: [f32; 2],
    [w, h]: [f32; 2],
) {
    let node = cx.engine.nodes.get(id).expect("inspected element");
    let model = cx
        .engine
        .resolved_box_model(id)
        .expect("highlight box model");
    let style = node.style;
    let mut title = path::name(root, id, node.kind);
    match node.identity.key {
        Key::Static(k) => title.push_str(&format!("#{}", markup::clip(k, 24))),
        Key::Number(k) => title.push_str(&format!("#{k}")),
        _ => {}
    }
    let name = markup::clip(&cx.engine.accessible_name(id).unwrap_or_default(), 40);
    let mut rows = Vec::new();
    if node.kind == Kind::Text {
        rows.push((
            "Color",
            format!("#{:08x}", cx.theme().resolve_rgba(style.foreground)),
        ));
        rows.push((
            "Font",
            format!(
                "{}px {}",
                style.font_size,
                match style.font_family {
                    crate::FontFamily::Default => "system-ui",
                    crate::FontFamily::SansSerif => "sans-serif",
                    crate::FontFamily::Serif => "serif",
                    crate::FontFamily::Monospace => "monospace",
                }
            ),
        ));
    }
    if let Some(color) = style.background {
        rows.push((
            "Background",
            format!("#{:08x}", cx.theme().resolve_rgba(color)),
        ));
    }
    for (key, sides) in [("Padding", model.padding), ("Margin", model.margin)] {
        if sides.iter().any(|v| *v != 0.) {
            rows.push((key, sides.map(|v| v.to_string()).join(" ")));
        }
    }
    let access_start = rows.len();
    rows.push(("Name", name));
    let role = style.role.map(|r| format!("{r:?}")).unwrap_or_else(|| {
        match node.kind {
            Kind::Button | Kind::ButtonBase => "Button",
            Kind::Text => "Label",
            Kind::TextInput => "TextInput",
            Kind::Slider | Kind::ValueControl => "Slider",
            Kind::Checkbox => "CheckBox",
            Kind::Dialog => "Dialog",
            Kind::Switch => "Switch",
            _ => "Group",
        }
        .into()
    });
    rows.push(("Role", role));
    rows.push((
        "Tab stop",
        if style.tab_stop
            && !style.disabled
            && (node.kind.interactive() || style.layout.focus_target)
        {
            "✓"
        } else {
            "⊘"
        }
        .into(),
    ));
    let dims = format!("{} × {}", w, h);
    let tip_width = 220_f32.min((width - 8.).max(1.));
    let measured = cx.state(|| None::<f32>);
    let tip_height = measured.get().unwrap_or(54. + rows.len() as f32 * 17.);
    let x = margin[0].clamp(4., (width - tip_width - 4.).max(4.));
    let y = if margin[1] - tip_height - 7. >= 4. {
        margin[1] - tip_height - 7.
    } else if margin[3] + 7. + tip_height <= height - 4. {
        margin[3] + 7.
    } else {
        (margin[1] + 4.).clamp(4., (height - tip_height - 4.).max(4.))
    };
    column(cx)
        .absolute(x, y)
        .width(tip_width)
        .padding(8.)
        .gap(3.)
        .radius(4.)
        .background(Color::Literal(0xffffff))
        .border(1., Color::Literal(0xd0d0d0))
        .shadow(crate::BoxShadow {
            offset_x: 0.,
            offset_y: 2.,
            blur: 8.,
            spread: 0.,
            color: Color::Literal(0),
            opacity: 0.3,
        })
        .children(|cx| {
            if let Some([_, height]) = cx.layout_size() {
                measured.set(Some(height));
            }
            row(cx).align(Align::Center).children(|cx| {
                text(cx, &title)
                    .min_width(0.)
                    .grow(1.)
                    .ellipsis(true)
                    .font_size(11)
                    .weight(600)
                    .color(Color::Literal(0x881280));
                text(cx, &dims)
                    .font_size(11)
                    .color(Color::Literal(0x5f6368));
            });
            for (index, (key, value)) in rows.into_iter().enumerate() {
                if index == access_start {
                    column(cx)
                        .height(1.)
                        .background(Color::Literal(0xe0e0e0))
                        .end();
                    text(cx, "ACCESSIBILITY")
                        .font_size(11)
                        .weight(600)
                        .color(Color::Literal(0x5f6368));
                }
                row(cx)
                    .key(key)
                    .align(Align::Center)
                    .gap(4.)
                    .children(|cx| {
                        text(cx, key).font_size(11).color(Color::Literal(0x5f6368));
                        text(cx, value)
                            .grow(1.)
                            .min_width(0.)
                            .ellipsis(true)
                            .text_align(Align::End)
                            .font_size(11)
                            .color(Color::Literal(0x202124));
                    });
            }
        });
    let above = y + tip_height <= margin[1];
    let arrow_y = if above { y + tip_height - 1. } else { y - 7. };
    let arrow_x = (margin[0] + 12. - 7.).clamp(x + 2., (x + tip_width - 16.).max(x + 2.));
    let points = if above {
        "0,0 7,7 14,0"
    } else {
        "0,7 7,0 14,7"
    };
    column(cx).absolute(arrow_x,arrow_y).width(14.).height(8.).children(|cx|{
        svg_source(cx,format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 8"><polyline points="{points}" fill="white" stroke="#d0d0d0"/></svg>"##)).size(14.,8.);
    });
}
