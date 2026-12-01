//! Transfer plain text edits against the last acknowledged portable tree.
use plico::{Kind, ViewNode};
use rkyv::{Archive, Deserialize, Serialize};

#[derive(Archive, Serialize, Deserialize)]
pub enum TreeUpdate {
    Full(Vec<ViewNode>),
    Text(TextPatch),
}

#[derive(Archive, Serialize, Deserialize)]
pub struct TextPatch(Vec<(usize, String)>);

fn editable(node: &ViewNode) -> bool {
    matches!(node.kind, Kind::Text | Kind::Button | Kind::ButtonBase) && node.spans.is_empty()
}

impl TextPatch {
    /// Indices refer to preorder positions in the acknowledged tree. All other
    /// node properties must be identical for a text update to be valid.
    pub fn between(old: &[ViewNode], new: &[ViewNode]) -> Option<Self> {
        fn compare(
            old: &[ViewNode],
            new: &[ViewNode],
            index: &mut usize,
            edits: &mut Vec<(usize, String)>,
        ) -> bool {
            old.len() == new.len()
                && old.iter().zip(new).all(|(a, b)| {
                    let ViewNode {
                        key,
                        kind,
                        style,
                        text,
                        spans,
                        grid,
                        bitmap,
                        shader,
                        numeric,
                        children,
                    } = a;
                    if key != &b.key
                        || kind != &b.kind
                        || style != &b.style
                        || spans != &b.spans
                        || bitmap != &b.bitmap
                        || grid != &b.grid
                        || shader != &b.shader
                        || numeric != &b.numeric
                    {
                        return false;
                    }
                    let position = *index;
                    *index += 1;
                    if text != &b.text {
                        if !editable(b) {
                            return false;
                        }
                        edits.push((position, b.text.clone()));
                    }
                    compare(children, &b.children, index, edits)
                })
        }
        let mut edits = Vec::new();
        compare(old, new, &mut 0, &mut edits).then_some(Self(edits))
    }

    /// Reject malformed edits before modifying any previously displayed node.
    pub fn apply(self, previous: &mut [ViewNode]) -> crate::Result<()> {
        let Self(edits) = self;
        fn collect<'a>(
            nodes: &'a mut [ViewNode],
            index: &mut usize,
            edits: &mut &[(usize, String)],
            targets: &mut Vec<&'a mut String>,
        ) {
            for node in nodes {
                let Some((position, _)) = edits.first() else {
                    break;
                };
                if *position == *index && editable(node) {
                    targets.push(&mut node.text);
                    *edits = &edits[1..];
                }
                *index += 1;
                collect(&mut node.children, index, edits, targets);
            }
        }
        let mut rest = edits.as_slice();
        let mut targets = Vec::with_capacity(edits.len());
        collect(previous, &mut 0, &mut rest, &mut targets);
        if !rest.is_empty() {
            return Err(crate::Error::Tree {
                message: "invalid text edit target or order".into(),
            });
        }
        for (target, (_, value)) in targets.into_iter().zip(edits) {
            *target = value;
        }
        Ok(())
    }
}

impl TreeUpdate {
    pub fn resolve(self, previous: &mut Vec<ViewNode>) -> crate::Result<Vec<ViewNode>> {
        match self {
            Self::Full(nodes) => {
                crate::validate_nodes(&nodes)?;
                Ok(nodes)
            }
            Self::Text(patch) => {
                patch.apply(previous)?;
                Ok(std::mem::take(previous))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plico::prelude::*;

    #[test]
    fn applying_text_edits_is_atomic_and_structural_changes_require_a_full_tree() {
        let mut engine = plico::Engine::default();
        engine
            .frame_declarations(|cx| {
                column(cx).children(|cx| {
                    text(cx, "old");
                    text(cx, "second");
                });
            })
            .unwrap();
        let mut original = engine.snapshot();
        let mut updated = original.clone();
        updated[0].children[0].text = "new".into();
        let patch = TextPatch::between(&original, &updated).unwrap();
        for invalid in [0, 1, 99] {
            assert!(
                TextPatch(vec![(1, "partial".into()), (invalid, "invalid".into())])
                    .apply(&mut original)
                    .is_err()
            );
            assert_eq!(original[0].children[0].text, "old");
        }
        patch.apply(&mut original).unwrap();
        assert_eq!(original, updated);
        updated[0].children.swap(0, 1);
        assert!(TextPatch::between(&original, &updated).is_none());
    }
}

#[cfg(test)]
mod bitmap_tests {
    use super::*;
    use plico::{Engine, prelude::*};

    #[test]
    fn archived_rgba_frame_replays_pixels_fit_and_accessible_label() {
        let mut engine = Engine::default();
        let frame = Bitmap::from_rgba(2, 1, vec![255, 0, 0, 128, 0, 255, 0, 255]).unwrap();
        engine
            .frame_declarations(|cx| {
                bitmap(cx, &frame)
                    .size(8., 4.)
                    .fit(plico::ImageFit::FillBox)
                    .aria_label("Video");
            })
            .unwrap();
        let nodes = engine.snapshot();
        let archive =
            rkyv::to_bytes::<rkyv::rancor::Error>(&TreeUpdate::Full(nodes.clone())).unwrap();
        let message = rkyv::from_bytes::<TreeUpdate, rkyv::rancor::Error>(&archive).unwrap();
        let decoded = message.resolve(&mut vec![]).unwrap();
        assert!(TextPatch::between(&nodes, &decoded).is_some());
        let node = &decoded[0];
        let bitmap = node.bitmap.as_ref().unwrap();
        assert_eq!(bitmap.pixels(), frame.pixels());
        assert_eq!(bitmap.dimensions(), frame.dimensions());
        engine
            .frame_declarations(|cx| {
                cx.bitmap_element(plico::Key::Number(33), node.style, &node.text, bitmap)
            })
            .unwrap();
        let replay = engine.snapshot();
        assert_eq!(replay[0].bitmap.as_ref(), Some(&frame));
        assert_eq!(replay[0].text, "Video");
        assert_eq!(
            replay[0].style.image_placement.fit,
            plico::ImageFit::FillBox
        );
        let mut change = decoded;
        change[0]
            .bitmap
            .as_mut()
            .unwrap()
            .update_rgba(2, 1, vec![128; 8])
            .unwrap();
        assert!(TextPatch::between(&nodes, &change).is_none());
    }
}
