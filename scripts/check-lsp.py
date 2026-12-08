#!/usr/bin/env python3
"""Probe real rust-analyzer completion of the owned Tree API over stdio."""
import json
import re
import subprocess
from time import sleep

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
            ("shader uniforms", ".values(&[(0.8 + self.shader_settings.exposure * 0.7) as f32])", ".val", "values"),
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


def editor_request(analyzer, method, params):
    # rust-analyzer can invalidate a read while committing a document change.
    for attempt in range(4):
        try:
            return analyzer.request(method, params)
        except RuntimeError as error:
            reason = error.args[0]
            if not isinstance(reason, dict) or reason.get("code") != -32801 or attempt == 3:
                raise
            sleep(0.05)



def owned_children_checks(analyzer):
    path = ROOT / "crates/plico-tree/examples/owned_children.rs"
    original = path.read_text()
    uri = path.as_uri()
    document = {"uri": uri}

    def open_text(content):
        analyzer.notify("textDocument/didOpen", {
            "textDocument": {**document, "languageId": "rust", "version": 1, "text": content},
        })

    def query(method, content, offset):
        return editor_request(analyzer, "textDocument/" + method, {
            "textDocument": document, "position": position(content, offset),
        })

    def has_signature(result, name):
        return any(
            re.search(r"\b" + re.escape(name) + r"(?:<[^>]*>)?\(", signature["label"])
            for signature in (result or {}).get("signatures", [])
        )

    for component in (True, False):
        source = original if component else original.replace("#[component]\n", "").replace(
            "ui.component(|ui: &mut Ui<'_>| settings(ui, self.expanded, &self.order, &mut self.count));",
            "settings(ui, self.expanded, &self.order, &mut self.count);",
        )
        prefix = "component" if component else "ordinary function"
        anchor = source.index('text("Nested")')

        open_text(source)
        hover = query("hover", source, source.index(".show(inner);", anchor) + len(".show("))
        definition = query("definition", source, anchor + 1)
        yield {"case": f"{prefix}: nested context hover", "expected": "&mut Ui",
               "found": "&mut Ui" in json.dumps(hover), "response": hover}
        yield {"case": f"{prefix}: nested text definition", "expected": "definition",
               "found": bool(definition), "response": definition}
        analyzer.notify("textDocument/didClose", {"textDocument": document})

        for location, insertion_at, binding in (
            ("outer children", source.index("text(title)"), "ui"),
            ("nested children", anchor, "inner"),
        ):
            for snippet, method, expected in (
                ("te$;", "completion", "text"),
                (f'text($"New").show({binding});', "signatureHelp", "text"),
                ('text("New").show($);', "signatureHelp", "show"),
                ('text("New").show($);', "completion", binding),
            ):
                cursor = snippet.index("$")
                end = source.index(";", insertion_at) + 1
                content = source[:insertion_at] + snippet.replace("$", "") + source[end:]
                open_text(source)
                analyzer.notify("textDocument/didChange", {
                    "textDocument": {**document, "version": 2},
                    "contentChanges": [{"text": content}],
                })
                result = query(method, content, insertion_at + cursor)
                if method == "completion":
                    labels = completion_labels(result)
                    found = any(re.split(r"\(| = ", item, maxsplit=1)[0] == expected for item in labels)
                else:
                    labels = [signature["label"] for signature in (result or {}).get("signatures", [])]
                    found = has_signature(result, expected)
                yield {
                    "case": f"{prefix}: {location} / {snippet} {method}",
                    "expected": expected, "found": found, "labels": labels,
                    # Macro-expanded argument positions can resolve to the enclosing show.
                    "known_gap": component and method == "signatureHelp"
                    and expected == "text" and not found and has_signature(result, "show"),
                }
                analyzer.notify("textDocument/didClose", {"textDocument": document})


def main():
    probes = list(cases())
    results = []
    with Analyzer(ready_symbol="TreeSource") as analyzer:
        for label, path, content, offset, expected in probes:
            uri = path.as_uri()
            analyzer.notify("textDocument/didOpen", {
                "textDocument": {"uri": uri, "languageId": "rust", "version": 1, "text": content},
            })
            result = editor_request(analyzer, "textDocument/completion", {
                "textDocument": {"uri": uri}, "position": position(content, offset),
            })
            labels = completion_labels(result)
            found = any(re.split(r"\(| = ", item, maxsplit=1)[0] == expected for item in labels)
            results.append({"case": label, "expected": expected, "found": found, "labels": labels})
            analyzer.notify("textDocument/didClose", {"textDocument": {"uri": uri}})
        results.extend(owned_children_checks(analyzer))
    report = {
        "server": subprocess.check_output(["rust-analyzer", "--version"], text=True).strip(),
        "cases": results,
    }
    path = ROOT / "reports/macros/lsp.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(report, indent=2) + "\n")
    failures = [case for case in results if not case["found"]]
    print(f"{len(results) - len(failures)}/{len(results)} LSP checks passed")
    for case in failures:
        status = "known gap" if case.get("known_gap") else "regression"
        response = case.get("labels", case.get("response"))
        if isinstance(response, list):
            response = response[:10]
        print(f"{status}: {case['case']}: expected {case['expected']}, found {response}")
    assert all(case.get("known_gap") for case in failures), "LSP regression"


if __name__ == "__main__":
    main()
