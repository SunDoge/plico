//! Drive drawn and native menus through the same script methods.

use napi::bindgen_prelude::{Error, Result};
use napi_derive::napi;
use plico_renderer::testing::{native_menu_choice, native_menu_labels};
use plico_renderer::{
    EffectCompletion, EffectRequest, FrameSource, SemanticAction, SemanticNode, SemanticRole,
    SemanticSnapshot,
    platform::{EffectPayload, EffectResult},
};

use super::{TreeSession, test_error};

fn menu_item(role: SemanticRole) -> bool {
    matches!(
        role,
        SemanticRole::MenuItem | SemanticRole::MenuItemCheckBox | SemanticRole::MenuItemRadio
    )
}

fn root_menu(snapshot: &SemanticSnapshot) -> Option<&SemanticNode> {
    snapshot
        .exposed_node_indices()
        .filter_map(|i| {
            let menu = &snapshot.nodes[i];
            (menu.role == SemanticRole::Menu
                && !snapshot
                    .nodes
                    .iter()
                    .any(|row| menu_item(row.role) && row.controls.contains(&menu.id)))
            .then_some(menu)
        })
        .last()
}

fn menu_rows<'a>(
    snapshot: &'a SemanticSnapshot,
    parent: &SemanticNode,
    rows: &mut Vec<&'a SemanticNode>,
) {
    for &child in &parent.children {
        let Some(node) = snapshot.nodes.iter().find(|node| node.id == child) else {
            continue;
        };
        if menu_item(node.role) || node.role == SemanticRole::Separator {
            rows.push(node);
        } else if node.role != SemanticRole::Menu {
            menu_rows(snapshot, node, rows);
        }
    }
}

impl TreeSession {
    fn collect_native_menu(&mut self) -> Result<()> {
        while let Some(mut request) = self.tester.source.take_effect() {
            if let Some(completion) = self.clipboard.complete_effect(&mut request) {
                self.tester.source.complete_effect(completion);
            } else if matches!(request.payload, EffectPayload::ContextMenuShow(_)) {
                if let Some(previous) = self.native_menu.replace(request) {
                    self.finish_native_menu(previous, None);
                }
            } else {
                return Err(Error::from_reason(
                    "unexpected effect from retained menu fixture",
                ));
            }
        }
        Ok(())
    }

    fn finish_native_menu(&mut self, request: EffectRequest, command: Option<String>) {
        self.tester.source.complete_effect(EffectCompletion {
            id: request.id,
            op: request.payload.op(),
            result: EffectResult::ContextMenuSelection(command),
        });
    }

    fn choose_drawn_menu(&mut self, mut menu: u64, path: &[String]) -> Result<()> {
        for (index, label) in path.iter().enumerate() {
            let semantic = self.tester.semantics();
            let parent = semantic
                .nodes
                .iter()
                .find(|node| node.id == menu)
                .ok_or_else(|| Error::from_reason("submenu closed before it could be selected"))?;
            let mut rows = Vec::new();
            menu_rows(&semantic, parent, &mut rows);
            let row = rows
                .into_iter()
                .find(|node| menu_item(node.role) && node.label.as_ref() == Some(label))
                .ok_or_else(|| Error::from_reason(format!("no menu item {label:?}")))?;
            if row.disabled {
                return Err(Error::from_reason(format!("{label:?} is disabled")));
            }
            let submenu = row.states.popup == Some(plico_renderer::SemanticPopup::Menu);
            let leaf = index + 1 == path.len();
            if leaf == submenu {
                let message = if submenu {
                    "is a submenu"
                } else {
                    "is not a submenu"
                };
                return Err(Error::from_reason(format!("{label:?} {message}")));
            }
            if leaf || row.controls.is_empty() {
                if !self
                    .tester
                    .source
                    .handle_semantic_action(SemanticAction::Click { target: row.id })
                {
                    return Err(Error::from_reason(format!("could not activate {label:?}")));
                }
                self.tester.frame();
            }
            if leaf {
                return Ok(());
            }
            menu = *self
                .tester
                .semantics()
                .nodes
                .iter()
                .find(|node| node.id == row.id)
                .and_then(|opener| opener.controls.first())
                .ok_or_else(|| Error::from_reason(format!("submenu {label:?} did not open")))?;
        }
        Err(Error::from_reason("empty menu path"))
    }
}

#[napi]
impl TreeSession {
    #[napi]
    pub fn menu(&mut self) -> Result<Option<Vec<String>>> {
        let semantic = self.tester.semantics();
        if let Some(root) = root_menu(&semantic) {
            let mut rows = Vec::new();
            menu_rows(&semantic, root, &mut rows);
            return Ok(Some(
                rows.into_iter()
                    .map(|row| {
                        if row.role == SemanticRole::Separator {
                            "-".to_owned()
                        } else {
                            row.label.clone().unwrap_or_default()
                        }
                    })
                    .collect(),
            ));
        }
        self.collect_native_menu()?;
        Ok(self.native_menu.as_ref().and_then(|request| {
            let EffectPayload::ContextMenuShow(menu) = &request.payload else {
                return None;
            };
            Some(native_menu_labels(&menu.items))
        }))
    }

    #[napi]
    pub fn choose_menu_item(&mut self, path: Vec<String>) -> Result<()> {
        if let Some(menu) = root_menu(&self.tester.semantics()).map(|menu| menu.id) {
            return self.choose_drawn_menu(menu, &path);
        }
        self.collect_native_menu()?;
        let Some(request) = &self.native_menu else {
            return Err(Error::from_reason("no retained menu is open"));
        };
        let EffectPayload::ContextMenuShow(menu) = &request.payload else {
            unreachable!("only context menu effects are retained");
        };
        let path: Vec<_> = path.iter().map(String::as_str).collect();
        let command = native_menu_choice(&menu.items, &path).map_err(test_error)?;
        let request = self.native_menu.take().unwrap();
        self.finish_native_menu(request, Some(command));
        self.collect_native_menu()?;
        self.tester.frame();
        Ok(())
    }

    #[napi]
    pub fn close_menu(&mut self) -> Result<()> {
        let semantic = self.tester.semantics();
        if root_menu(&semantic).is_some() {
            let count = semantic
                .nodes
                .iter()
                .filter(|node| node.role == SemanticRole::Menu)
                .count();
            for _ in 0..count {
                self.key("Escape".to_owned(), None)?;
                if root_menu(&self.tester.semantics()).is_none() {
                    return Ok(());
                }
            }
            return Err(Error::from_reason("could not close the drawn menu"));
        }
        self.collect_native_menu()?;
        if let Some(request) = self.native_menu.take() {
            self.finish_native_menu(request, None);
        }
        self.tester.frame();
        Ok(())
    }
}
