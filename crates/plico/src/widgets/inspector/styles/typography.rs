//! MyGO's nearest declaration wins independently for each inherited property.
use crate::{
    Engine, Entity, FontFamily,
    text_style::{COLOR, FAMILY, SIZE, WEIGHT},
};

pub(super) const ALL: u8 = FAMILY | SIZE | WEIGHT | COLOR;

pub(super) fn append(
    engine: &Engine,
    id: Entity,
    taken: &mut u8,
    rows: &mut Vec<(&'static str, String)>,
) {
    let s = engine.nodes.get(id).expect("inspected element").style;
    // Raw Style values and older snapshots may lack setter provenance. A
    // changed effective value still establishes a local declaration there.
    let parent = engine
        .parent(id)
        .and_then(|p| engine.nodes.get(p))
        .map(|n| n.style)
        .unwrap_or_default();
    let mut local = s.text_declarations;
    for (bit, changed) in [
        (FAMILY, s.font_family != parent.font_family),
        (SIZE, s.font_size != parent.font_size),
        (WEIGHT, s.font_weight != parent.font_weight),
        (COLOR, s.foreground != parent.foreground),
    ] {
        if changed {
            local |= bit;
        }
    }
    let visible = local & !*taken;
    *taken |= local;
    if visible & FAMILY != 0 {
        rows.push((
            "font-family",
            match s.font_family {
                FontFamily::Default => "system-ui",
                FontFamily::SansSerif => "sans-serif",
                FontFamily::Serif => "serif",
                FontFamily::Monospace => "monospace",
            }
            .into(),
        ));
    }
    if visible & SIZE != 0 {
        rows.push(("font-size", format!("{}px", s.font_size)));
    }
    if visible & WEIGHT != 0 {
        rows.push(("font-weight", s.font_weight.to_string()));
    }
    if visible & COLOR != 0 {
        rows.push(("color", super::css_color(engine, s.foreground)));
    }
}
