use super::super::Output;
#[cfg(feature = "wasm-host")]
use super::Kind;
use super::Node;

#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize)]
pub struct Patch {
    revision: u32,
    selected: bool,
    text: Vec<(u16, String)>,
    #[cfg(feature = "reader-service")]
    commands: Vec<super::super::super::service::Command>,
}

#[cfg(any(target_arch = "wasm32", test))]
pub fn between(previous: Option<&Output>, next: &Output) -> Option<Patch> {
    fn diff(
        previous: &[Node],
        next: &[Node],
        index: &mut u16,
        edits: &mut Vec<(u16, String)>,
    ) -> Option<()> {
        if previous.len() != next.len() {
            return None;
        }
        for (old, new) in previous.iter().zip(next) {
            if old.kind != new.kind {
                return None;
            }
            if old.text != new.text {
                edits.push((*index, new.text.clone()));
            }
            *index = index.checked_add(1)?;
            diff(&old.children, &new.children, index, edits)?;
        }
        Some(())
    }

    let previous = previous?;
    if previous.revision != next.revision {
        return None;
    }
    let mut text = Vec::new();
    diff(&previous.nodes, &next.nodes, &mut 0, &mut text)?;
    Some(Patch {
        revision: next.revision,
        selected: next.selected,
        text,
        #[cfg(feature = "reader-service")]
        commands: next.commands.clone(),
    })
}

#[cfg(feature = "wasm-host")]
pub fn apply(current: &mut Option<Output>, patch: &ArchivedPatch) -> bool {
    fn collect<'a>(nodes: &'a mut [Node], leaves: &mut Vec<Option<&'a mut String>>) {
        for node in nodes {
            leaves.push((!matches!(node.kind, Kind::Flex(_))).then_some(&mut node.text));
            collect(&mut node.children, leaves);
        }
    }

    let Some(frame) = current.as_mut() else {
        return false;
    };
    if frame.revision != patch.revision.to_native() {
        return false;
    }
    if !patch.text.is_empty() {
        let mut leaves = Vec::new();
        collect(&mut frame.nodes, &mut leaves);
        let mut previous = None;
        for edit in patch.text.iter() {
            let index = usize::from(edit.0.to_native());
            if previous.is_some_and(|last| last >= index)
                || !leaves.get(index).is_some_and(Option::is_some)
            {
                return false;
            }
            previous = Some(index);
        }
        for edit in patch.text.iter() {
            let label = leaves[usize::from(edit.0.to_native())]
                .as_deref_mut()
                .unwrap();
            label.clear();
            label.push_str(edit.1.as_str());
        }
    }
    frame.selected = patch.selected;
    #[cfg(feature = "reader-service")]
    {
        frame.commands = rkyv::deserialize::<_, rkyv::rancor::Error>(&patch.commands).unwrap();
    }
    true
}

#[cfg(all(test, feature = "wasm-host"))]
mod tests {
    use super::*;
    use crate::{state, tree::ReaderTree};
    use rkyv::rancor::Error;

    fn frame(tree: &mut ReaderTree, selected: bool, regions: u32) -> Output {
        let mut selected = selected;
        tree.declare(
            state(50, regions, 17),
            &mut selected,
            &[],
            #[cfg(feature = "reader-service")]
            &mut Default::default(),
        );
        Output {
            nodes: tree.snapshot(),
            revision: 0,
            selected,
            #[cfg(feature = "reader-service")]
            commands: Vec::new(),
        }
    }

    #[test]
    fn text_patch_validates_all_edits_before_modifying_the_frame() {
        let mut tree = ReaderTree::default();
        let mut original = Some(frame(&mut tree, false, 16));
        let marked = frame(&mut tree, true, 16);
        let mut patch = between(original.as_ref(), &marked).unwrap();
        assert_eq!(patch.text.len(), 1);

        patch.text.push((u16::MAX, "Invalid".into()));
        let bytes = rkyv::to_bytes::<Error>(&patch).unwrap();
        assert!(!apply(
            &mut original,
            rkyv::access::<ArchivedPatch, Error>(&bytes).unwrap()
        ));
        assert!(
            original
                .as_ref()
                .unwrap()
                .nodes
                .iter()
                .any(|node| node.has_text("Mark"))
        );

        patch.text.pop();
        let bytes = rkyv::to_bytes::<Error>(&patch).unwrap();
        assert!(apply(
            &mut original,
            rkyv::access::<ArchivedPatch, Error>(&bytes).unwrap()
        ));
        assert_eq!(original.as_ref().unwrap().nodes, marked.nodes);
        assert!(original.as_ref().unwrap().selected);
        assert!(between(Some(&marked), &frame(&mut tree, true, 17)).is_none());
    }
}
