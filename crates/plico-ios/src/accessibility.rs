use crate::native::{Action, Inbox};
use objc2::{
    DefinedClass, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::AnyObject,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSObject, NSString};
use objc2_ui_kit::*;
use plico_renderer::{
    SemanticAction, SemanticNode, SemanticRole as Role, SemanticSnapshot,
    SemanticToggleState as Toggle,
};
use std::{cell::Cell, collections::HashMap};

struct Target {
    inbox: Inbox,
    id: u64,
    activate: Cell<bool>,
    adjustable: Cell<bool>,
}

define_class!(
    #[unsafe(super(UIAccessibilityElement, UIResponder, NSObject))]
    #[name = "PlicoAccessibleElement"]
    #[ivars = Target]
    struct Element;
    impl Element {
        #[unsafe(method(accessibilityActivate))]
        fn activate(&self) -> bool {
            let target = self.ivars();
            if target.activate.get() {
                target.inbox.send(Action::Access(SemanticAction::Click { target: target.id }));
                true
            } else {
                false
            }
        }

        #[unsafe(method(accessibilityIncrement))]
        fn increment(&self) {
            let target = self.ivars();
            if target.adjustable.get() {
                target.inbox.send(Action::Access(SemanticAction::Increment { target: target.id }));
            }
        }

        #[unsafe(method(accessibilityDecrement))]
        fn decrement(&self) {
            let target = self.ivars();
            if target.adjustable.get() {
                target.inbox.send(Action::Access(SemanticAction::Decrement { target: target.id }));
            }
        }

        #[unsafe(method(accessibilityPerformEscape))]
        fn escape(&self) -> bool {
            self.ivars().inbox.send(Action::CommitBack);
            true
        }
    }
);

impl Element {
    fn update(&self, node: &SemanticNode) {
        let [x, y, right, bottom] = node.bounds.map(f64::from);
        self.setAccessibilityFrameInContainerSpace(CGRect::new(
            CGPoint::new(x, y),
            CGSize::new(right - x, bottom - y),
        ));
        self.setIsAccessibilityElement(true);
        self.setAccessibilityLabel(node.label.as_deref().map(NSString::from_str).as_deref());
        self.setAccessibilityHint(
            node.relations
                .as_ref()
                .and_then(|r| r.description.as_deref())
                .map(NSString::from_str)
                .as_deref(),
        );
        let value = node
            .value
            .clone()
            .or_else(|| node.numeric_value.map(|v| v.to_string()))
            .or_else(|| {
                node.states.checked.or(node.states.pressed).map(|state| {
                    match state {
                        Toggle::Off => "Off",
                        Toggle::On => "On",
                        Toggle::Mixed => "Mixed",
                    }
                    .to_owned()
                })
            });
        self.setAccessibilityValue(value.as_deref().map(NSString::from_str).as_deref());
        let button = matches!(
            node.role,
            Role::Button
                | Role::Tab
                | Role::RadioButton
                | Role::CheckBox
                | Role::Switch
                | Role::ComboBox
                | Role::Option
                | Role::MenuItem
        );
        self.ivars()
            .activate
            .set(!node.disabled && (button || matches!(node.role, Role::TextInput | Role::Link)));
        self.ivars()
            .adjustable
            .set(!node.disabled && matches!(node.role, Role::Slider | Role::SpinButton));
        // SAFETY: UIKit exports the following immutable trait constants.
        let traits = unsafe {
            let mut traits = match node.role {
                Role::Link => UIAccessibilityTraitLink,
                Role::Heading => UIAccessibilityTraitHeader,
                Role::Label => UIAccessibilityTraitStaticText,
                Role::Image => UIAccessibilityTraitImage,
                Role::Slider | Role::SpinButton => UIAccessibilityTraitAdjustable,
                _ if button => UIAccessibilityTraitButton,
                _ => UIAccessibilityTraitNone,
            };
            if node.disabled {
                traits |= UIAccessibilityTraitNotEnabled;
            }
            if node.states.selected == Some(true) {
                traits |= UIAccessibilityTraitSelected;
            }
            traits
        };
        self.setAccessibilityTraits(traits);
    }
}

pub(super) struct Elements {
    inbox: Inbox,
    live: HashMap<u64, Retained<Element>>,
    order: Vec<u64>,
    revision: Option<u64>,
}

impl Elements {
    pub fn new(inbox: Inbox) -> Self {
        Self {
            inbox,
            live: HashMap::new(),
            order: Vec::new(),
            revision: None,
        }
    }
    pub fn clear(&mut self, view: &UIView) {
        // SAFETY: nil restores UIKit's default accessibility container.
        unsafe { view.setAccessibilityElements(None, view.mtm()) };
        self.live.clear();
        self.order.clear();
        self.revision = None;
    }

    pub fn sync(&mut self, view: &UIView, snapshot: &SemanticSnapshot) {
        if self.revision == Some(snapshot.revision) {
            return;
        }
        self.revision = Some(snapshot.revision);
        let nodes: HashMap<_, _> = snapshot.nodes.iter().map(|node| (node.id, node)).collect();
        let mut stack: Vec<_> = if let Some(modal) = snapshot.modal_root {
            vec![modal]
        } else {
            snapshot.root_children.iter().rev().copied().collect()
        };
        let mut order = Vec::new();
        let mut live = HashMap::new();
        while let Some(id) = stack.pop() {
            let Some(&node) = nodes.get(&id) else {
                continue;
            };
            stack.extend(node.children.iter().rev().copied());
            let [x, y, right, bottom] = node.bounds;
            if right <= x
                || bottom <= y
                || (node.label.is_none() && node.value.is_none() && node.numeric_value.is_none())
            {
                continue;
            }
            let element = self.live.remove(&id).unwrap_or_else(|| {
                let obj = Element::alloc(view.mtm()).set_ivars(Target {
                    inbox: self.inbox.clone(),
                    id,
                    activate: Cell::new(false),
                    adjustable: Cell::new(false),
                });
                // SAFETY: the retained UIView is the element's accessibility container.
                unsafe { msg_send![super(obj),initWithAccessibilityContainer:view] }
            });
            element.update(node);
            order.push(id);
            live.insert(id, element);
        }
        if order != self.order {
            let items: Vec<&AnyObject> =
                order.iter().map(|id| -> &AnyObject { &live[id] }).collect();
            let array = NSArray::from_slice(&items);
            // SAFETY: every array member is a UIAccessibilityElement subclass.
            unsafe { view.setAccessibilityElements(Some(&array), view.mtm()) };
            self.order = order;
        }
        self.live = live;
    }
}
