use super::*;
use std::{hint::black_box, time::Instant};

#[test]
fn outline_index_compares_colliding_keys_and_skips_cycles() {
    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Colliding(u8);
    impl Hash for Colliding {
        fn hash<H: std::hash::Hasher>(&self, hasher: &mut H) {
            0u8.hash(hasher);
        }
    }

    let roots = [Colliding(1), Colliding(3), Colliding(1)];
    let first = [Colliding(2), Colliding(3)];
    let second = [Colliding(1)];
    let children = |key: &Colliding| match key.0 {
        1 => Some(first.as_slice()),
        2 => Some(second.as_slice()),
        _ => None,
    };
    let mut state = OutlineState::default();
    state.set_expanded(Colliding(1), true);
    state.set_expanded(Colliding(2), true);
    state.refresh(&roots, &children, Some(1));
    assert_eq!(state.row_count(), 3);
    assert_eq!(state.depth(2), Some(1));
    for (index, key) in (1..=3).enumerate() {
        assert_eq!(state.index_of(&Colliding(key)), Some(index));
    }
    let mut copy = state.clone();
    assert_eq!(copy.index_of(&Colliding(2)), Some(1));
    copy.set_expanded(Colliding(1), false);
    copy.refresh(&roots, &children, Some(1));
    assert_eq!(copy.row_count(), 2);
    assert_eq!(copy.index_of(&Colliding(2)), None);
    assert_eq!(copy.index_of(&Colliding(3)), Some(1));
    assert_eq!(state.index_of(&Colliding(3)), Some(2));
}

#[test]
#[ignore = "manual CPU benchmark for rebuilding the flattened outline"]
fn profile_outline_tree_refresh() {
    let roots: Vec<_> = (0..64).collect();
    let children: Vec<Vec<_>> = (0..64)
        .map(|parent| (0..128).map(|row| 64 + parent * 128 + row).collect())
        .collect();
    report("integers", &roots, |key| {
        children.get(*key).map(Vec::as_slice)
    });

    let roots: Vec<_> = roots.iter().map(|key| format!("branch/{key:02}")).collect();
    let children: Vec<Vec<_>> = children
        .iter()
        .enumerate()
        .map(|(index, keys)| {
            keys.iter()
                .map(|key| format!("workspace/package/{index:02}/src/module-{key:04}.rs"))
                .collect()
        })
        .collect();
    report("owned strings", &roots, |key| {
        let index = key.strip_prefix("branch/")?.parse::<usize>().ok()?;
        children.get(index).map(Vec::as_slice)
    });
}

fn report<'a, K: Clone + Eq + Hash + 'a>(
    label: &str,
    roots: &'a [K],
    children: impl Fn(&K) -> Option<&'a [K]>,
) {
    let mut state = OutlineState::default();
    for root in roots {
        assert!(state.set_expanded(root.clone(), true));
    }
    let mut samples = Vec::new();
    for frame in 0..320 {
        let start = Instant::now();
        black_box(state.refresh(black_box(roots), &children, None));
        if frame >= 20 {
            samples.push(start.elapsed());
        }
        assert_eq!(state.row_count(), 8_256);
        assert_eq!(state.depth(state.row_count() - 1), Some(1));
        assert!(state.item(state.row_count() - 1) == children(&roots[63]).unwrap().last());
    }
    samples.sort_unstable();
    eprintln!("{label} p50 {:?} p95 {:?}", samples[150], samples[285]);
}
