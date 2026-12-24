//! Drive drawn and native menus through the same script methods.

use plico_renderer::testing::{native_menu_choice, native_menu_labels};
use plico_renderer::{
    EffectRequest, FrameSource, SemanticAction, SemanticNode, SemanticRole, SemanticSnapshot,
    platform::{EffectPayload, EffectResult},
};

use super::{CLIPBOARD, Fixture, RefCell, TestClipboard, TreeTester, UI};
type Result<T> = std::result::Result<T, String>;
thread_local! {
    pub(super) static MENU: RefCell<Option<EffectRequest>> = const { RefCell::new(None) };
}
struct Menus<'a> {
    tester: &'a mut TreeTester<Fixture>,
    clipboard: &'a mut TestClipboard,
    native_menu: &'a mut Option<EffectRequest>,
}
fn with_menu<R>(run: impl FnOnce(&mut Menus<'_>) -> R) -> R {
    UI.with_borrow_mut(|ui| {
        CLIPBOARD.with_borrow_mut(|clipboard| {
            MENU.with_borrow_mut(|native_menu| {
                run(&mut Menus {
                    tester: ui.as_mut().unwrap(),
                    clipboard,
                    native_menu,
                })
            })
        })
    })
}
pub(super) fn drain_effects(tester: &mut TreeTester<Fixture>) {
    CLIPBOARD.with_borrow_mut(|clipboard| {
        MENU.with_borrow_mut(|native_menu| {
            Menus {
                tester,
                clipboard,
                native_menu,
            }
            .collect_effects()
            .unwrap()
        })
    });
}
#[tyle::export]
pub fn menu_labels() -> Vec<String> {
    with_menu(|m| m.menu().unwrap().unwrap_or_default())
}
#[tyle::export]
pub fn choose_menu(path: Vec<String>) -> bool {
    with_menu(|m| m.choose_menu_item(path).is_ok())
}
#[tyle::export]
pub fn close_menu() {
    let count = UI.with_borrow(|ui| {
        ui.as_ref()
            .unwrap()
            .semantics()
            .nodes
            .iter()
            .filter(|node| node.role == SemanticRole::Menu)
            .count()
    });
    for _ in 0..count {
        if UI.with_borrow(|ui| root_menu(&ui.as_ref().unwrap().semantics()).is_none()) {
            break;
        }
        super::key("Escape".into());
    }
    with_menu(|m| m.close_menu().unwrap());
}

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

impl Menus<'_> {
    pub(super) fn collect_effects(&mut self) -> Result<()> {
        while let Some(mut request) = self.tester.source.take_effect() {
            if let Some(completion) = self.clipboard.complete_effect(&mut request) {
                self.tester.source.complete_effect(completion);
            } else if matches!(request.payload, EffectPayload::ContextMenuShow(_)) {
                if let Some(previous) = self.native_menu.replace(request) {
                    self.finish_native_menu(previous, None);
                }
            } else {
                return Err(String::from("unexpected effect from retained fixture"));
            }
        }
        Ok(())
    }

    fn finish_native_menu(&mut self, request: EffectRequest, command: Option<String>) {
        self.tester
            .source
            .complete_effect(request.reply(EffectResult::ContextMenuSelection(command)));
    }

    fn choose_drawn_menu(&mut self, mut menu: u64, path: &[String]) -> Result<()> {
        for (index, label) in path.iter().enumerate() {
            let semantic = self.tester.semantics();
            let parent = semantic
                .nodes
                .iter()
                .find(|node| node.id == menu)
                .ok_or_else(|| String::from("submenu closed before it could be selected"))?;
            let mut rows = Vec::new();
            menu_rows(&semantic, parent, &mut rows);
            let row = rows
                .into_iter()
                .find(|node| menu_item(node.role) && node.label.as_ref() == Some(label))
                .ok_or_else(|| format!("no menu item {label:?}"))?;
            if row.disabled {
                return Err(format!("{label:?} is disabled"));
            }
            let submenu = row.states.popup == Some(plico_renderer::SemanticPopup::Menu);
            let leaf = index + 1 == path.len();
            if leaf == submenu {
                let message = if submenu {
                    "is a submenu"
                } else {
                    "is not a submenu"
                };
                return Err(format!("{label:?} {message}"));
            }
            if leaf || row.controls.is_empty() {
                if !self
                    .tester
                    .source
                    .handle_semantic_action(SemanticAction::Click { target: row.id })
                {
                    return Err(format!("could not activate {label:?}"));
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
                .ok_or_else(|| format!("submenu {label:?} did not open"))?;
        }
        Err(String::from("empty menu path"))
    }
}

impl Menus<'_> {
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
        self.collect_effects()?;
        Ok(self.native_menu.as_ref().and_then(|request| {
            let EffectPayload::ContextMenuShow(menu) = &request.payload else {
                return None;
            };
            Some(native_menu_labels(&menu.items))
        }))
    }

    pub fn choose_menu_item(&mut self, path: Vec<String>) -> Result<()> {
        if let Some(menu) = root_menu(&self.tester.semantics()).map(|menu| menu.id) {
            return self.choose_drawn_menu(menu, &path);
        }
        self.collect_effects()?;
        let Some(request) = self.native_menu.as_ref() else {
            return Err(String::from("no retained menu is open"));
        };
        let EffectPayload::ContextMenuShow(menu) = &request.payload else {
            unreachable!("only context menu effects are retained");
        };
        let path: Vec<_> = path.iter().map(String::as_str).collect();
        let command = native_menu_choice(&menu.items, &path).map_err(|e| e.to_string())?;
        let request = self.native_menu.take().unwrap();
        self.finish_native_menu(request, Some(command));
        self.collect_effects()?;
        self.tester.frame();
        Ok(())
    }

    pub fn close_menu(&mut self) -> Result<()> {
        let semantic = self.tester.semantics();
        if root_menu(&semantic).is_some() {
            return Err(String::from("could not close the drawn menu"));
        }
        self.collect_effects()?;
        if let Some(request) = self.native_menu.take() {
            self.finish_native_menu(request, None);
        }
        self.tester.frame();
        Ok(())
    }
}
