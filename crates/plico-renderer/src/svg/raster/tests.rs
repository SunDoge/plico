use super::*;
use crate::svg::SvgImage;

const SHADOW: &str = r##"
    <feFlood flood-opacity="0" result="transparent"/>
    <feColorMatrix in="SourceAlpha" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0" result="shape"/>
    <feOffset dx="-2.3" dy="1.5"/>
    <feGaussianBlur stdDeviation="1.2"/>
    <feComposite in2="shape" operator="out"/>
    <feColorMatrix values="0 0 0 0 0.75 0 0 0 0 0.25 0 0 0 0 1 0 0 0 0.6 0"/>
    <feBlend in2="transparent" result="shade"/>
    <feBlend in="SourceGraphic" in2="shade"/>"##;

fn source(primitives: &str) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="36">
        <defs><filter id="my-effect" x="-8" y="-8" width="64" height="52"
            color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse">
            {primitives}
        </filter></defs>
        <g filter="url(#my-effect)">
          <rect x="6" y="5" width="20" height="24" rx="2.2" fill="#1981ab"/>
          <circle cx="28" cy="20" r="9.2" fill="#fb403d" opacity="0.71"/>
          <path d="M2 3H35" fill="none" stroke="#001aff" stroke-width="1.25"/>
        </g>
    </svg>"##
    )
}

fn compare(source: &str, optimized: bool) {
    let image = SvgImage::parse(source).unwrap();
    let document = image.document();
    assert_eq!(supports(&document.0), optimized, "{source}");
    for (sx, sy) in [(1., 1.), (1.25, 1.25), (2., 1.5)] {
        let transform = Transform::from_scale(sx, sy);
        let mut reference = Pixmap::new((48. * sx) as u32, (36. * sy) as u32).unwrap();
        let mut actual = reference.clone();
        resvg::render(&document.0, transform, &mut reference.as_mut());
        document.render(transform, &mut actual.as_mut());
        assert!(reference.pixels().iter().any(|p| p.alpha() > 0));
        if !optimized {
            assert!(
                reference.data() == actual.data(),
                "fallback at {sx} x {sy}: {source}"
            );
            continue;
        }
        let errors = actual
            .data()
            .iter()
            .zip(reference.data())
            .map(|(a, b)| a.abs_diff(*b));
        let peak = errors.clone().max().unwrap();
        let mean = errors.map(f64::from).sum::<f64>() / actual.data().len() as f64;
        assert!(
            mean < 0.1 && peak <= 8,
            "mean {mean}, peak {peak} at {sx} x {sy}: {source}"
        );
    }
}

#[test]
fn named_results_and_signed_offsets_follow_the_graph() {
    compare(&source(SHADOW), true);
    let rim = SHADOW.lines().skip(2).take(5).collect::<String>().replace(
        r#"operator="out""#,
        r#"operator="arithmetic" k2="-1" k3="1""#,
    );
    compare(
        &source(&format!(
            r#"{rim}<feBlend in2="SourceGraphic" mode="overlay"/>"#
        )),
        true,
    );
}

#[test]
fn drop_shadow_matches_both_color_spaces() {
    let svg = source(
        r##"<feDropShadow dx="-3.4" dy="2.6" stdDeviation="1.4" flood-color="#644bcd" flood-opacity="0.68"/>"##,
    );
    compare(&svg, true);
    compare(&svg.replace("sRGB", "linearRGB"), true);
    compare(&source("<feDropShadow/>"), true);
}

#[test]
fn implicit_filter_units_and_nested_transforms() {
    let svg = source("<feDropShadow/>").replace(
        r#" x="-8" y="-8" width="64" height="52"
            color-interpolation-filters="sRGB" filterUnits="userSpaceOnUse""#,
        "",
    );
    compare(&svg, true);
    let nested = svg
        .replace(
            "<g filter",
            r#"<g transform="translate(5 1) scale(0.81)" opacity=".73"><g filter"#,
        )
        .replace("</g>", "</g></g>");
    compare(&nested, true);
}

#[test]
fn horizontal_gradient_stroke_is_not_lost_with_a_filter() {
    // resvg::render_node cannot draw this isolated zero-height line.
    let svg = source("<feDropShadow/>")
        .replace(
            "<defs>",
            r##"<defs>
            <linearGradient id="rainbow" gradientUnits="userSpaceOnUse" x2="36">
                <stop stop-color="red"/><stop offset="1" stop-color="blue"/>
            </linearGradient>"##,
        )
        .replace(r##"stroke="#001aff""##, r##"stroke="url(#rainbow)""##);
    compare(&svg, false);
}

#[test]
fn source_alpha_blur_including_tight_filter_edges() {
    let svg = source(r#"<feGaussianBlur in="SourceAlpha" stdDeviation="2 1"/>"#);
    compare(&svg, true);
    let tight = svg.replace(
        r#"x="-8" y="-8" width="64" height="52""#,
        r#"x="12" y="8" width="25" height="16""#,
    );
    compare(&tight, true);
}

#[test]
fn incompatible_graphs_fall_back_even_with_familiar_names() {
    let svg = source(SHADOW).replace("my-effect", "sh");
    for changed in [
        svg.replace("sRGB", "linearRGB"),
        svg.replace(r#"in2="shape""#, r#"in2="SourceGraphic""#),
        svg.replace("0 0 0 0 0.75", "0 0 1 0 0.75"),
        svg.replace("feGaussianBlur ", r#"feGaussianBlur x="1" width="20" "#),
        svg.replace(r#"in2="shade""#, r#"in2="shade" mode="multiply""#),
        svg.replace(r#"flood-opacity="0""#, r#"flood-opacity="0.5""#),
        source(r#"<feGaussianBlur stdDeviation="1.2"/>"#),
        source(r#"<feDropShadow in="SourceAlpha" stdDeviation="1.2"/>"#),
        svg.replace(r##"filter="url(#sh)""##, ""),
    ] {
        compare(&changed, false);
    }
}

/// Pair both backends on identical, already parsed, uncached SVG documents.
#[test]
#[ignore = "manual CPU comparison, run with --release and --nocapture"]
fn bench_svg_filters() {
    use std::{hint::black_box, time::Instant};
    let drop = source(
        r##"<feDropShadow dx="-2" dy="1.5" stdDeviation="1.25" flood-color="#173cd9" flood-opacity=".65"/>"##,
    );
    for (name, svg) in [
        ("shadow-srgb", drop.clone()),
        ("shadow-linear", drop.replace("sRGB", "linearRGB")),
        (
            "blur-alpha",
            source(r#"<feGaussianBlur in="SourceAlpha" stdDeviation="1.25"/>"#),
        ),
        ("edge", source(SHADOW)),
    ] {
        let image = SvgImage::parse(&svg).unwrap();
        let doc = image.document();
        assert!(supports(&doc.0));
        for scale in [1, 2] {
            let ts = Transform::from_scale(scale as f32, scale as f32);
            let sample = |fast| {
                let start = Instant::now();
                let mut pixels = Pixmap::new(48 * scale, 36 * scale).unwrap();
                if fast {
                    doc.render(ts, &mut pixels.as_mut());
                } else {
                    resvg::render(&doc.0, ts, &mut pixels.as_mut());
                }
                black_box(pixels);
                start.elapsed().as_nanos()
            };
            sample(false);
            sample(true);
            let mut times = [Vec::new(), Vec::new()];
            for i in 0..200 {
                for index in [i % 2, 1 - i % 2] {
                    times[index].push(sample(index == 1));
                }
            }
            let [stock, fast] = times.map(|mut row| {
                row.sort_unstable();
                row[row.len() / 2] as f64 / 1000.
            });
            println!(
                "{name},{}x{},{stock:.2},{fast:.2},{:.2}x",
                48 * scale,
                36 * scale,
                stock / fast
            );
        }
    }
}
