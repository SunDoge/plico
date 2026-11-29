//! MyGO ui/inspector_details.go and inspector_panel.go, revision 74c3f26d.
use super::{
    markup::{self, Markup, Palette},
    path,
};
use crate::{Engine, Entity, Key, Kind, prelude::*};
use std::fmt::Write;

struct Section {
    title: &'static str,
    rows: Vec<(&'static str, String)>,
}

pub(super) struct Properties([Section; 3]);

impl Properties {
    pub fn read(engine: &Engine, root: Entity, id: Entity) -> Self {
        let node = engine.nodes.get(id).expect("declared inspector element");
        let style = &node.style;
        let mut element = vec![
            ("type", path::name(root, id, node.kind)),
            ("id", format!("{:016x}", id.raw())),
        ];
        match node.identity.key {
            Key::Static(key) => element.push(("key", format!("{key:?}"))),
            Key::Number(key) => element.push(("key", key.to_string())),
            _ => {}
        }
        if node.kind == Kind::Text && !node.text.is_empty() {
            element.push(("text", format!("{:?}", markup::clip(&node.text, 200))));
        }
        element.push(("direction", format!("{:?}", style.layout.direction)));
        let mut state = vec![
            ("focused", (engine.focused() == Some(id)).to_string()),
            ("hovered", engine.hovered_within(id).to_string()),
            ("pressed", engine.pressed(id).to_string()),
            ("disabled", style.disabled.to_string()),
        ];
        if node.retained_exit {
            state.push(("leaving", true.to_string()));
        }
        let mut access = Vec::new();
        if let Some(role) = style.role {
            access.push(("role", format!("{role:?}")));
        }
        let name = engine.accessible_name(id).unwrap_or_default();
        let name = if node.kind == Kind::Text && node.semantic_label.is_none() {
            markup::clip(&name, 80)
        } else {
            name.into_owned()
        };
        access.push(("name", format!("{name:?}")));
        access.push(("tab-stop", style.tab_stop.to_string()));
        access.push(("semantic-hidden", style.semantic_hidden.to_string()));
        if let Some(meta) = engine.accessibility_metadata(id) {
            for (label, value) in [
                ("description", &meta.description),
                ("keyshortcuts", &meta.keyboard_shortcut),
            ] {
                if let Some(value) = value {
                    access.push((label, format!("{value:?}")));
                }
            }
        }
        if let Some(rel) = engine.accessibility_relations(id) {
            for (label, count) in [
                ("describedby", rel.described_by.len()),
                ("errormessage", rel.error_messages.len()),
            ] {
                if count > 0 {
                    access.push((label, format!("{count} elements")));
                }
            }
        }
        if style.input_invalid
            || engine
                .accessibility_relations(id)
                .is_some_and(|rel| rel.invalid)
        {
            access.push(("invalid", true.to_string()));
        }
        if style.collection_multi {
            access.push(("multiselectable", true.to_string()));
        }
        let item = style.collection_item;
        for (label, value) in [
            ("rowcount", style.table_row_count),
            ("colcount", style.table_column_count),
            ("rowindex", style.table_row_index),
            ("colindex", style.table_column_index),
            ("posinset", item.map(|(pos, _, _)| pos)),
            ("setsize", item.map(|(_, size, _)| size)),
        ] {
            if let Some(value) = value {
                access.push((label, value.to_string()));
            }
        }
        for (label, value) in [("selected", style.selected), ("expanded", style.expanded)] {
            if let Some(value) = value {
                access.push((label, value.to_string()));
            }
        }
        Self([
            Section {
                title: "Element",
                rows: element,
            },
            Section {
                title: "State",
                rows: state,
            },
            Section {
                title: "Accessibility",
                rows: access,
            },
        ])
    }

    pub fn clipboard(&self) -> String {
        let mut output = String::new();
        for section in &self.0 {
            if !output.is_empty() {
                output.push('\n');
            }
            output.push_str(section.title);
            for (key, value) in &section.rows {
                write!(output, "\n  {key}: {value}").unwrap();
            }
        }
        output
    }

    pub fn show(&self, cx: &mut UiContext, id: Entity) {
        let palette = Palette::new(cx.theme().is_dark());
        column(cx)
            .key(id.raw())
            .max_height(Length::Percent(45.))
            .scroll_y(true)
            .children(|cx| {
                for section in &self.0 {
                    column(cx)
                        .key(section.title)
                        .padding_x(10.)
                        .padding_y(6.)
                        .gap(2.)
                        .shrink(0.)
                        .children(|cx| {
                            text(cx, section.title).weight(700).font_size(11);
                            column(cx)
                                .padding_left(8.)
                                .gap(2.)
                                .selectable(true)
                                .font_family(crate::FontFamily::Monospace)
                                .children(|cx| {
                                    for (key, value) in &section.rows {
                                        let mut line = Markup::default();
                                        line.push(key, palette.tag);
                                        line.push(": ", palette.text);
                                        let color = if value.starts_with('"') {
                                            palette.string
                                        } else if matches!(value.as_str(), "true" | "false") {
                                            palette.literal
                                        } else {
                                            palette.text
                                        };
                                        line.push(value, color);
                                        text(cx, &line.label)
                                            .key(*key)
                                            .spans(&line.spans)
                                            .font_size(12)
                                            .min_width(0.);
                                    }
                                });
                        });
                }
            });
    }
}
