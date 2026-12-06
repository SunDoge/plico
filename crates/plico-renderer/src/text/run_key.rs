use super::TextRun;
use std::{
    hash::{Hash, Hasher},
    sync::Arc,
};

/// Keep the immutable authored runs instead of allocating a second style
/// array. Independently created runs still compare by value.
#[derive(Clone)]
pub(super) struct TextRunsKey(pub(super) Arc<[TextRun]>);

impl PartialEq for TextRunsKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || self.0.len() == other.0.len()
                && self
                    .0
                    .iter()
                    .zip(other.0.iter())
                    .all(|(left, right)| TextRunBits::from(left) == TextRunBits::from(right))
    }
}

impl Eq for TextRunsKey {}

impl Hash for TextRunsKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.len().hash(state);
        for run in self.0.iter() {
            TextRunBits::from(run).hash(state);
        }
    }
}

// Cache float properties by their bits. Public TextRun equality continues
// to use the usual float semantics.
#[derive(Hash, PartialEq, Eq)]
struct TextRunBits {
    start: usize,
    end: usize,
    font_size: u32,
    font_weight: u32,
    font_italic: bool,
    strikethrough: bool,
    line_height: Option<(u32, bool)>,
    color: [u8; 4],
}

impl From<&TextRun> for TextRunBits {
    fn from(run: &TextRun) -> Self {
        Self {
            start: run.range.start,
            end: run.range.end,
            font_size: run.font_size.to_bits(),
            font_weight: run.font_weight.to_bits(),
            font_italic: run.font_italic,
            strikethrough: run.strikethrough,
            line_height: run
                .line_height
                .map(|(value, relative)| (value.to_bits(), relative)),
            color: run.color,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::hash::{BuildHasher, RandomState};

    #[test]
    fn layout_keys_compare_independent_runs_by_value_and_float_bits() {
        let span = TextRun {
            range: 0..4,
            font_size: f32::from_bits(0x7fc0_0001),
            font_weight: 400.,
            font_italic: false,
            line_height: Some((0., false)),
            strikethrough: false,
            color: [64, 96, 128, 255],
        };
        let key = TextRunsKey(Arc::from([span.clone()]));
        let equivalent = TextRunsKey(Arc::from([span.clone()]));
        assert!(!Arc::ptr_eq(&key.0, &equivalent.0));
        assert!(key == equivalent);
        let hasher = RandomState::new();
        assert_eq!(hasher.hash_one(&key), hasher.hash_one(&equivalent));

        let different = TextRunsKey(Arc::from([TextRun {
            line_height: Some((-0., false)),
            ..span.clone()
        }]));
        assert!(key != different);
        let different = TextRunsKey(Arc::from([TextRun {
            font_size: f32::from_bits(0x7fc0_0002),
            ..span
        }]));
        assert!(key != different);
    }
}
