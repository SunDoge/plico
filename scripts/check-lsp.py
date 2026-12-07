#!/usr/bin/env python3
"""Probe real rust-analyzer completion of the owned Tree API over stdio."""
import json
import re
import subprocess

from lsp_probe import Analyzer, ROOT, completion_labels, position


def cases():
    examples = {
        "crates/plico-tree/examples/settings.rs": [
            ("component constructor", 'text("Settings")', "tex", "text"),
            ("component builder", ".font_size(if large { 28. } else { 20. })", ".font_s", "font_size"),
            ("layout header", ".padding(16.)", ".padd", "padding"),
            ("clock API", 'text("Settings")', "ui.no", "now"),
            ("frame request", 'text("Settings")', "ui.request_anim", "request_animation_frame"),
        ],
        "crates/plico-desktop/examples/custom_widget.rs": [
            ("button builder", ".primary()", ".pri", "primary"),
            ("button constructor", 'button("Save")', "butt", "button"),
            ("base builder", ".padding(f32::from(metrics.spacing) * 3.)", ".padd", "padding"),
            ("children body", "text(label)", "tex", "text"),
            ("component function", 'status_action(ui, "Custom component")', "status_act", "status_action"),
            ("Ui methods", "ui.theme()", "ui.the", "theme"),
            ("formatted text builder", ".font_size(18.)", ".font_s", "font_size"),
            ("checkbox response", ".enabled()", ".ena", "enabled"),
            ("generated icon constructor", "icon(&icons::FOLDER)", "ico", "icon"),
            ("SVG icon color", ".color(Color::Muted)", ".col", "color"),
            ("generated icon constant", "icons::SEARCH", "icons::SEAR", "SEARCH"),
        ],
        "apps/gallery/src/retained_motion.rs": [
            ("animated shader", ".animated(true)", ".anim", "animated"),
            ("shader uniforms", ".values(&[(0.8 + self.exposure * 0.7) as f32])", ".val", "values"),
        ],
    }
    gallery = {
        "collapsible": [("disclosure constructor", 'collapsible("Build details", open)', "collap", "collapsible")],
        "progress__activity": [("progress constructor", 'progress_bar(ui, "Receiving", -1., ProgressOptions::default())', "progress_b", "progress_bar")],
        "shader": [
            ("shader constructor", "shader(&PAINT)", "shad", "shader"),
            ("shader clip builder", ".clip(true)", ".cli", "clip"),
        ],
        "slider": [
            ("slider constructor", 'slider("Volume", value, 0. ..=100.)', "slid", "slider"),
            ("slider step builder", ".width(220.).show(ui)", ".ste", "step"),
        ],
        "popover": [
            ("popover constructor", 'anchored_popover("Quick settings", open)', "anchored_p", "anchored_popover"),
            ("popover children", '.show(ui, |ui| { switch("Notifications", enabled).show(ui); })', ".sho", "show"),
        ],
        "select": [
            ("select constructor", 'select("Release channel", selected, &options)', "sel", "select"),
            ("select width builder", ".width(190.)", ".wid", "width"),
        ],
        "numeric_text": [("button accessible name", '.aria_label("Decrease")', ".aria", "aria_label")],
        "text_input": [
            ("text input constructor", 'text_input("Project name", project)', "text_in", "text_input"),
            ("text input placeholder", ".width(220.).show(ui)", ".place", "placeholder"),
        ],
        "switch__states": [("switch configuration", ".disabled(true)", ".disa", "disabled")],
        "tooltip": [
            ("tooltip builder", '.tooltip("Exports a copy of the current project.")', ".tool", "tooltip"),
            ("modal constructor", 'modal("Export project", *dialog)', "moda", "modal"),
            ("modal response", "response.dismissed()", "response.dis", "dismissed"),
            ("disabled builder", ".disabled(true)", ".disa", "disabled"),
        ],
    }
    examples.update({f"apps/gallery/src/component_preview/{name}.rs": probes for name, probes in gallery.items()})
    for name, probes in examples.items():
        path = ROOT / name
        source = path.read_text()
        for label, old, prefix, expected in probes:
            tokens = re.findall(r'"(?:\\.|[^"\\])*"|\w+|[^\s]', old)
            match = re.search(r"\s*".join(re.escape(token) for token in tokens), source)
            if not match:
                raise ValueError(f"missing completion anchor {old!r} in {name}")
            start, end = match.span()
            yield label, path, source[:start] + prefix + source[end:], start + len(prefix), expected


def main():
    probes = list(cases())
    results = []
    with Analyzer(ready_symbol="TreeSource") as analyzer:
        for label, path, content, offset, expected in probes:
            uri = path.as_uri()
            analyzer.notify("textDocument/didOpen", {
                "textDocument": {"uri": uri, "languageId": "rust", "version": 1, "text": content},
            })
            result = analyzer.request("textDocument/completion", {
                "textDocument": {"uri": uri}, "position": position(content, offset),
            })
            labels = completion_labels(result)
            found = any(re.split(r"\(| = ", item, maxsplit=1)[0] == expected for item in labels)
            results.append({"case": label, "expected": expected, "found": found, "labels": labels})
            analyzer.notify("textDocument/didClose", {"textDocument": {"uri": uri}})
    report = {
        "server": subprocess.check_output(["rust-analyzer", "--version"], text=True).strip(),
        "cases": results,
    }
    path = ROOT / "reports/macros/lsp.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(report, indent=2) + "\n")
    failures = [case for case in results if not case["found"]]
    print(f"{len(results) - len(failures)}/{len(results)} completions found")
    for case in failures:
        print(f"{case['case']}: expected {case['expected']}, found {case['labels']}")
    assert not failures, "completion regression"


if __name__ == "__main__":
    main()
