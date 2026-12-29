#!/usr/bin/env python3
"""Check optional widget bindings in independent native Linux release binaries."""
import json
import platform
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# One lightweight program catches leaks from any of the shared implementations.
# Positive controls prevent missing/renamed symbols from passing silently.
# Each consumer links just its own artwork, even for assets defined side by side.
SAKUGA = {
    "sakuga_tabs": ('streak_tabs("Tabs", &["A", "B"], &mut 0).show(ui);', set()),
    "sakuga_input": ('dust_input("Name", &mut String::new(), "").show(ui);', set()),
    "sakuga_button": ('impact_button("OK", false).show(ui);', {"don.webp"}),
    "sakuga_switch": ('splash_switch("On", &mut false).show(ui);', {"toggle.webp"}),
    "sakuga_check": ('slash_checkbox("Yes", &mut false).show(ui);', {"zuza-dotted.svg"}),
    "sakuga_radio": ('pop_radio(&["A", "B"], &mut 0).show(ui);', {"pon.webp"}),
    "sakuga_rating": ('stars_rating("Score", &mut 0).show(ui);', {"pon.webp"}),
    "sakuga_slider": ('speed_slider("Level", &mut 50.).show(ui);', {"shu.webp"}),
    "sakuga_progress": ('storm_progress("Load", 0.4).show(ui);', {"don.webp", "gogo.webp"}),
    "sakuga_tip": ('speech_tooltip("Help", "Hint").show(ui);', {"kachi-hollow.svg"}),
    "sakuga_toast": ('let mut toast = StreakToast::default(); '
                     'toast.notify("Done"); toast.show(ui, "Dismiss");', {"zuza.webp"}),
}
CASES = {
    "label": 'text("Label").show(ui);',
    "formatted": 'text_fmt(format_args!("Label {}", 1)).show(ui);',
    "button": 'button("Test").show(ui);',
    "slider": 'slider("Level", &mut 0.5, 0. ..=1.).show(ui);',
    "pages": 'plico_tree::widgets::page_control("Page", &mut 0, 5).show(ui);',
    "channels": 'color_picker(&mut Color::rgba(255, 0, 0, 255)).show(ui);',
    "links": """
        let link = plico::InlineLink::web(0..5, "https://example.org", "Open").unwrap();
        text("Label").inline_links(&[link]).show_with_links(ui);
    """,
    "containers": """
        row().show(ui, |_| {});
        grid().show(ui, |_| {});
        box_().show(ui);
        modal("Dialog", true).show(ui, |_| {});
    """,
    "section": 'sidebar_section("Group").show(ui, |ui| text("Test").show(ui));',
    "disclosure": """
        sidebar_section("Group").disclosure(&mut false).show(ui, |ui| text("Test").show(ui));
    """,
    "leaf": """
        plico_tree::widgets::tree(ui, |ui| {
            tree_item(ui, "Leaf", false, None, 0, |_| {});
        });
    """,
    "branch": """
        plico_tree::widgets::tree(ui, |ui| {
            tree_item(ui, "Folder", false, Some(&mut false), 0, |_| {});
        });
    """,
    "table": """
        data_table(0..8, plico::Key::from, |i| i.to_string()).show(
            ui, &mut Default::default(), &[plico::widgets::TableColumnSpec::new("Name")],
            |ui, _, _| text("Value").show(ui),
        );
    """,
    "tabs": """
        tabs(&mut 0, &["One", "Two"]).show(ui);
        radio_group(&mut 0, &["A", "B"]).show(ui);
    """,
    "choice": 'select("Choice", &mut 0, &[SelectOption::new(0, 0, "A")]).show(ui);',
    "glass_choice": 'select("Choice", &mut 0, &[SelectOption::new(0, 0, "A")]).glass().show(ui);',
    "glass_tabs": 'plico_tree::widgets::liquid::tabs(ui, &mut 0, &["A", "B"], 64.);',
    "glass_button": 'button("Save").material(plico::LiquidGlass::regular()).show(ui);',
    "glass_panel": """
        menu("Actions", &mut true).material(plico::LiquidGlass::regular())
            .show(ui, &[MenuItem::new(1, "Open")]);
    """,
    "glass_menu": 'menu("Actions", &mut true).glass().show(ui, &[MenuItem::new(1, "Open")]);',
    "toolbar": 'plico_shadcn::toolbar_button(ui, "Go").show(ui);',
    "glass_toolbar": """
        plico_ui::toolbar_surface(plico::LiquidGlass::window()).show(ui, |ui| {
            plico_shadcn::toolbar_button(ui, "Go").show(ui);
        });
    """,
    "shader": "plico_tree::widgets::skeleton(ui, 100., 32., true);",
    "plain": """
        button("Save").show(ui);
        tag("Label").show(ui);
        avatar("Robin Chen").show(ui);
        plico_tree::widgets::sidebar_entry("Inbox", false).show(ui);
        m3::button("Save").show(ui);
        m3::switch("Active", &mut true).show(ui);
    """,
    "nova": """
        plico_shadcn::card().show(ui, |ui| {
            text("Details").show(ui);
            plico_shadcn::button("Save").primary().show(ui);
        });
    """,
    "fixed": 'each(0..1000).item_height(32.).show(ui, |ui, _| { text("Row").show(ui); });',
    "animated": """
        each(0..1000).item_height(32.).animate_moves(plico::Animation::SMOOTH)
            .show(ui, |ui, _| { text("Row").show(ui); });
    """,
    "many": "\n".join(
        f'each(0..1000).item_height(32.).height({100+i}.).show(ui, |ui, _| {{ text("Row {i}").show(ui); }});'
        for i in range(16)
    ),
    "bottom": """
        use plico_tree::widgets::mobile::{bottom_bar, Destination};
        let items = ["Files", "Search"].map(|label| Destination { label, icon: None, badge: "" });
        bottom_bar(ui, &mut 0, &items, Default::default());
    """,
    "commands": """
        menu("Actions", &mut true).show(ui, &[
            MenuItem::new(1, "Open"), MenuItem::new(2, "Save").radio(true)
        ]);
    """,
    "menu_icon": 'menu("Actions", &mut true).show(ui, &[MenuItem::new(1, "Open").icon(&plico::icons::X)]);',
    "menu_mark": 'menu("Actions", &mut true).show(ui, &[MenuItem::new(1, "Pin").checked(true)]);',
    "submenu": 'menu("Actions", &mut true).show(ui, &[MenuItem::submenu(1, "More", &[MenuItem::new(2, "Save")])]);',
    "fab": """
        use plico_tree::widgets::mobile::{floating_button, Look};
        floating_button(ui, "Add", None, Look::Material);
    """,
    "segments": """
        plico_tree::widgets::interaction::sliding_segments(ui, &mut 0, &["A", "B"], 0., 32., &[]);
    """,
    "fab_icon": """
        use plico_tree::widgets::mobile::{floating_button, Look};
        floating_button(ui, "Add", Some(&plico::icons::X), Look::Material);
    """,
    "bottom_icon": """
        use plico_tree::widgets::mobile::{bottom_bar, Destination};
        let item = Destination { label: "Files", icon: Some(&plico::icons::X), badge: "" };
        bottom_bar(ui, &mut 0, &[item], Default::default());
    """,
    "segments_icon": """
        plico_tree::widgets::interaction::sliding_segments(ui, &mut 0, &["A", "B"], 0., 32., &[plico::icons::X]);
    """,
    "remove": 'tag("Label").removable().show(ui);',
    "check": 'm3::checkbox("Active", &mut true).show(ui);',
    **{name: f"use plico_sakuga::*; {body}" for name, (body, _) in SAKUGA.items()},
    "photo": 'avatar("Robin Chen").image(&plico::ImageAsset::new(b"")).show(ui);',
}

# Declaration-only probes miss code reached through layout, painting and
# frame-source hooks. Keep the renderer CPU-only so wgpu's own WGSL frontend
# cannot hide a shader leak from the tree. TreeTester also exercises the shared
# draw_frame helper. Erasing the source there pulls in persisted_snapshot even
# for text_frame, which must never link rmp_serde.
FRAMES = {
    "text_frame": 'text("Label").show(ui);',
    "matched_frame": 'row().matched_geometry(7).show(ui, |_| {});',
    "glass_frame": 'row().material(plico::LiquidGlass::regular()).show(ui, |_| {});',
    "stored_frame": 'ui.persisted_state("visits", || 0u64);',
}

SVG_CASES = {
    "remove", "check", "menu_icon", "menu_mark", "submenu", "fab_icon",
    "bottom_icon", "segments_icon", "choice", "glass_choice", "branch", "disclosure",
}
STRETCH_CASES = {"glass_menu", "glass_choice"}
PANEL_CASES = STRETCH_CASES | {"glass_button", "glass_panel", "glass_toolbar", "glass_frame"}
WGSL_CASES = PANEL_CASES | {"glass_tabs", "shader"}


def library_flags(*packages):
    build = subprocess.run(
        ["cargo", "build", "--locked", "--release", "--timings", "--lib", *packages,
         "--message-format=json-render-diagnostics"],
        cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True,
    )
    paths = {}
    directories = set()
    for line in build.stdout.splitlines():
        msg = json.loads(line)
        if msg["reason"] != "compiler-artifact":
            continue
        name = msg["target"]["name"]
        for path in map(Path, msg["filenames"]):
            if path.suffix in (".rlib", ".so"):
                directories.add(path.parent)
            if path.suffix == ".rlib" and name in {
                "plico", "plico_tree", "plico_material", "plico_ui",
                "plico_shadcn", "plico_sakuga", "plico_kubai",
            }:
                paths[name] = path
    flags = []
    for directory in sorted(directories):
        flags += ["-L", f"dependency={directory}"]
    for name, path in paths.items():
        flags += ["--extern", f"{name}={path}"]
    return flags


def link(binary, flags, source):
    subprocess.run(
        ["rustc", "--edition=2024", "-O", *flags, "-", "-o", binary],
        cwd=ROOT, input=source, text=True, check=True,
    )
    subprocess.run([binary], check=True)
    return subprocess.check_output(["nm", "-C", "--defined-only", binary], text=True)


def probe(*, lettering):
    flags = library_flags(
        "-p", "plico-material", "-p", "plico-ui", "-p", "plico-shadcn", "-p", "plico-sakuga",
        *(["--features", "plico-sakuga/lettering"] if lettering else []),
    )
    assets = {p.name: p.read_bytes() for p in (ROOT / "crates/plico-sakuga/assets").iterdir() if p.is_file()}
    results = {}
    with tempfile.TemporaryDirectory() as directory:
        for name, body in (CASES | FRAMES).items():
            if lettering and name not in SAKUGA:
                continue
            binary = Path(directory) / name
            if name in FRAMES:
                program = f"""
                    let frame = plico_tree::TreeTester::new(
                        plico_tree::testing::TestView(|ui| {{ {body} }})
                    );
                    std::hint::black_box(frame);
                """
            else:
                program = f"""
                    let mut tree = plico_tree::Tree::new();
                    tree.declare(|ui| {{ {body} }});
                    std::hint::black_box(tree);
                """
            source = f"""
                #[allow(unused_imports)]
                use plico_tree::prelude::*;
                #[allow(unused_imports)]
                use plico_material as m3;
                fn main() {{ {program} }}
            """
            symbols = link(binary, flags, source)
            # Generic Vec and HashMap code can mention usvg as a type argument
            # after code folding. Only count functions owned by the parser.
            svg = re.search(r"^[\da-fA-F]+ [Tt] <?usvg::parser::", symbols, re.M) is not None
            raster = "image_webp::vp8::Vp8Decoder" in symbols
            animation = "::animate_channel" in symbols
            wgsl = "naga::front::wgsl::" in symbols
            # GNU nm may demangle methods as either <Type>::paint or Type::paint.
            panel = re.search(r"::panel_glass::PanelGlass>?::paint\b", symbols) is not None
            stretch = re.search(r"::popup::glass::GlassPopup>?::paint\b", symbols) is not None
            links = "::text::inline_target::declare" in symbols
            storage = "rmp_serde::" in symbols
            dots = re.search(r"::slider::pages::Dots>?::paint\b", symbols) is not None
            channels = "::color_picker::paint::channel" in symbols
            subprocess.run(["strip", binary], check=True)
            expected = SAKUGA[name][1] if name in SAKUGA else set()
            if not lettering:
                expected = expected & {"toggle.webp"}
            blob = binary.read_bytes()
            embedded = {filename for filename, data in assets.items() if data in blob}
            if embedded != expected:
                raise SystemExit(f"{name}: expected Sakuga assets {expected}, linked {embedded}")
            results[name] = dict(sakuga=sorted(embedded), svg=svg, webp=raster, animation=animation,
                                 wgsl=wgsl, panel=panel, stretch=stretch, links=links, storage=storage,
                                 dots=dots, channels=channels, stripped_bytes=binary.stat().st_size)
            print(name, results[name])
            if dots != (name == "pages") or channels != (name == "channels"):
                raise SystemExit(f"Unexpected slider painter linkage in {name}")
            needs_svg = name in SVG_CASES or any(f.endswith(".svg") for f in expected)
            needs_webp = name == "photo" or any(f.endswith(".webp") for f in expected)
            if svg != needs_svg or raster != needs_webp:
                raise SystemExit(f"Unexpected decoder linkage in {name}")
            if wgsl != (name in WGSL_CASES):
                raise SystemExit(f"Unexpected WGSL parser linkage in {name}")
            if panel != (name in PANEL_CASES) or stretch != (name in STRETCH_CASES):
                raise SystemExit(f"Unexpected panel or popup effect linkage in {name}")
            if links != (name == "links") or storage != (name == "stored_frame"):
                raise SystemExit(f"Unexpected link target or state storage linkage in {name}")
            if name in ("fixed", "many", "animated") and animation != (name == "animated"):
                raise SystemExit(f"Unexpected animation linkage in {name}")

    return results


def kubai_probes():
    # Isolate svg-raster from the CPU-only decoder probes above.
    flags = library_flags("-p", "plico-kubai", "--features", "plico-renderer/svg-raster")
    results = {}
    with tempfile.TemporaryDirectory() as directory:
        for family in ("line", "duotone", "layered"):
            name = f"kubai_{family}"
            binary = Path(directory) / name
            symbols = link(binary, flags, f"""
                use plico_tree::prelude::*;
                fn main() {{
                    let frame = plico_tree::TreeTester::render((24., 24.), |ui| {{
                        plico_kubai::icon(plico_kubai::{family}::folder()).show(ui);
                    }});
                    std::hint::black_box(frame);
                }}
            """)
            icons = set(re.findall(r"kubai_icons::(\w+)::icons_gen::(\w+)::ICON\b", symbols))
            filters = "plico_renderer::svg::raster::render" in symbols
            if icons != {(family, "folder")} or filters != (family == "layered"):
                raise SystemExit(f"{name} linked {len(icons)} icons, SVG coverage rasterizer={filters}")
            subprocess.run(["strip", binary], check=True)
            results[name] = dict(icons=len(icons), svg_filters=filters, stripped_bytes=binary.stat().st_size)
            print(name, results[name])
    return results


def main():
    results = probe(lettering=False)
    full = probe(lettering=True)
    results.update({f"{name}_lettering": result for name, result in full.items()})
    results.update(kubai_probes())
    # Measure within one build so compiler, standard library and linker costs cancel.
    growth = results["many"]["stripped_bytes"] - results["fixed"]["stripped_bytes"]
    report = ROOT / "reports" / "widget-linkage.json"
    report.parent.mkdir(exist_ok=True)
    report.write_text(json.dumps(results, indent=2) + "\n")
    # Relative growth alone misses a dependency leaking into every binary.
    if platform.machine() == "x86_64":
        check_size(results)
    if growth > 128 * 1024:
        raise SystemExit(f"15 extra each sites added {growth} bytes (budget 128 KiB)")


def check_size(results):
    for name in ("label", "formatted", "button", "fixed", "plain", "nova",
                 "containers", "segments", "section", "leaf", "table"):
        size = results[name]["stripped_bytes"]
        if size > 3 * 1024 * 1024:
            raise SystemExit(f"{name} linked {size} bytes (Linux x86-64 budget 3 MiB)")


if __name__ == "__main__":
    main()
