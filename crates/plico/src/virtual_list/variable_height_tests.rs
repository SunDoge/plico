use super::VariableHeights;

#[test]
#[ignore = "manual CPU benchmark for sparse variable-height row lookup"]
fn profile_variable_list_row_lookup() {
    use super::HEIGHT_BLOCK;
    use std::{hint::black_box, time::Instant};

    let count = HEIGHT_BLOCK * 16_384 + 17;
    let mut heights = VariableHeights::new(count, 24.);
    for block in (0..16_384).step_by(4) {
        for row in [0, 13, 29, 57] {
            heights.set(
                block * HEIGHT_BLOCK + row,
                16.5 + ((block + row) % 29) as f32,
            );
        }
    }
    let queries: Vec<_> = (0..1_024)
        .map(|i| {
            let row = (i * 907 + 58) % count;
            (heights.top(row) + 0.5, row)
        })
        .collect();
    for &(offset, row) in &queries {
        assert_eq!(heights.row_at(offset), row);
    }
    let mut samples = Vec::new();
    let mut digest = 0u64;
    for frame in 0..440 {
        let start = Instant::now();
        for &(offset, _) in black_box(&queries) {
            digest = digest.rotate_left(5) ^ black_box(heights.row_at(offset)) as u64;
        }
        if frame >= 40 {
            samples.push(start.elapsed());
        }
    }
    samples.sort_unstable();
    eprintln!(
        "queries={} p50 {:?} p95 {:?} digest {digest:016x}",
        queries.len(),
        samples[200],
        samples[380]
    );
}

#[test]
#[ignore = "manual CPU benchmark for refreshing sparse variable row heights"]
fn profile_variable_list_height_updates() {
    use super::HEIGHT_BLOCK;
    use std::{hint::black_box, time::Instant};

    const BLOCKS: usize = 4096;
    let count = BLOCKS * HEIGHT_BLOCK;
    for block in [0, BLOCKS - 8] {
        let mut heights = VariableHeights::new(count, 24.);
        for index in (0..count).step_by(HEIGHT_BLOCK) {
            heights.set(index, 18. + (index % 11) as f32);
        }
        let anchor = block * HEIGHT_BLOCK;
        let mut samples = Vec::new();
        let mut digest = 0u64;
        for frame in 0..440 {
            let start = Instant::now();
            for index in 0..32 {
                heights.set(anchor + index, 15.25 + ((frame + index) % 11) as f32);
            }
            let top = heights.top(anchor + 24);
            let row = heights.row_at(top + 0.5);
            let extent = heights.top(count);
            black_box((top, row, extent));
            if frame >= 40 {
                samples.push(start.elapsed());
            }
            digest = digest.rotate_left(7) ^ top.to_bits() ^ extent.to_bits() ^ row as u64;
        }
        samples.sort_unstable();
        eprintln!(
            "block={block} p50 {:?} p95 {:?} digest {digest:016x}",
            samples[200], samples[380]
        );
    }
}

#[test]
#[ignore = "manual CPU benchmark for shifting sparse variable row heights"]
fn profile_variable_list_height_shifts() {
    use super::HEIGHT_BLOCK;
    use std::{hint::black_box, time::Instant};

    const BLOCKS: usize = 1024;
    let count = (BLOCKS + 4) * HEIGHT_BLOCK;
    for delta in [1, HEIGHT_BLOCK as isize] {
        let mut heights = VariableHeights::new(count, 24.);
        for block in 1..=BLOCKS {
            for row in (0..HEIGHT_BLOCK).step_by(2) {
                heights.set(
                    block * HEIGHT_BLOCK + row,
                    16.25 + ((block + row) % 17) as f32,
                );
            }
        }
        let extent = heights.top(count);
        let mut samples = Vec::new();
        let mut digest = 0u64;
        for frame in 0..220 {
            let start = Instant::now();
            heights.shift(black_box(if frame % 2 == 0 { delta } else { -delta }));
            let top = heights.top(count / 2);
            let actual_extent = heights.top(count);
            black_box((top, actual_extent));
            if frame >= 20 {
                samples.push(start.elapsed());
            }
            assert_eq!(actual_extent, extent);
            digest = digest.rotate_left(7) ^ top.to_bits();
        }
        samples.sort_unstable();
        eprintln!(
            "delta={delta} p50 {:?} p95 {:?} digest {digest:016x}",
            samples[100], samples[190]
        );
    }
}

#[test]
fn sparse_measurements_drive_offsets_and_lookup() {
    let mut heights = VariableHeights::new(1_000_000, 20.);
    let _ = heights.set(0, 40.);
    let _ = heights.set(130, 80.);
    assert_eq!(heights.top(1), 40.);
    assert_eq!(heights.top(2), 100.);
    assert_eq!(heights.row_at(39.), 0);
    assert_eq!(heights.row_at(40.), 1);
    assert!(heights.blocks.len() <= 2);
}

#[test]
fn row_lookup_preserves_pixel_edges_in_measured_and_estimated_blocks() {
    use super::HEIGHT_BLOCK;
    let count = 461;
    for measured in [
        &[][..],
        &[(0, 9.3), (29, 16.5), (57, 24.6), (133, 17.7), (460, 13.9)],
        &[(133, 17.7), (137, 10.2), (203, 13.9), (359, 6.4)],
    ] {
        let mut heights = VariableHeights::new(count, 11.7);
        for &(index, height) in measured {
            assert!(heights.set(index, height));
        }
        let mut edges = Vec::new();
        for first in (0..count).step_by(HEIGHT_BLOCK) {
            let mut y = heights.top(first);
            for row in first..(first + HEIGHT_BLOCK).min(count) {
                edges.push(y);
                y += heights.height(row);
            }
        }
        for (row, &edge) in edges.iter().enumerate() {
            assert_eq!(heights.row_at(edge.next_down()), row.saturating_sub(1));
            assert_eq!(heights.row_at(edge), row);
            assert_eq!(heights.row_at(edge.next_up()), row);
        }
        assert_eq!(heights.row_at(f64::INFINITY), count - 1);
    }
}

#[test]
fn resize_forgets_measurements_past_the_new_end() {
    let mut heights = VariableHeights::new(200, 20.);
    let _ = heights.set(10, 30.);
    let _ = heights.set(150, 70.);
    heights.resize(64);
    assert_eq!(heights.ids, vec![0]);
    assert_eq!(heights.top(64), 1_920.);
}

#[test]
fn pending_updates_rebuild_from_the_first_changed_block_after_resize() {
    let mut heights = VariableHeights::new(320, 20.);
    assert!(heights.set(0, 40.));
    assert!(heights.set(192, 80.));
    assert_eq!(heights.top(192), 11_500.);

    assert!(heights.set(193, 100.));
    assert!(heights.set(130, 60.));
    heights.resize(193);
    assert_eq!(heights.top(193), 11_580.);
    assert_eq!(heights.row_at(11_499.), 191);
    assert_eq!(heights.row_at(11_500.), 192);

    heights.resize(128);
    assert_eq!(heights.top(128), 5_120.);
    heights.resize(320);
    assert_eq!(heights.height(193), 40.);
    assert_eq!(heights.top(320), 12_800.);
}

#[test]
fn shift_moves_sparse_measurements_with_their_rows() {
    let mut heights = VariableHeights::new(200, 20.);
    let _ = heights.set(10, 30.);
    let _ = heights.set(70, 50.);
    heights.resize(205);
    heights.shift(5);
    assert_eq!(heights.height(15), 30.);
    assert_eq!(heights.height(75), 50.);
    heights.shift(-10);
    assert_eq!(heights.height(5), 30.);
    assert_eq!(heights.height(65), 50.);
}

#[test]
fn block_shifts_match_individual_measurements_at_both_ends() {
    let count = 205;
    let measured = [
        (0, 15.25),
        (1, 17.),
        (63, 19.5),
        (64, 32.),
        (73, 21.75),
        (127, 27.25),
        (192, 18.),
        (204, 31.),
    ];
    for delta in [-206, -129, -64, -63, -1, 0, 1, 63, 64, 129, 206] {
        let mut batch = VariableHeights::new(count, 20.);
        let mut reference = VariableHeights::new(count, 20.);
        for (index, height) in measured {
            assert!(batch.set(index, height));
            if let Some(shifted) = index.checked_add_signed(delta) {
                reference.set(shifted, height);
            }
        }
        // Populate the old index, then check the shifted totals and the
        // individual values even when pieces meet in a destination block.
        let _ = batch.top(count);
        batch.shift(delta);
        for index in 0..count {
            assert_eq!(
                batch.height(index),
                reference.height(index),
                "delta={delta}, row={index}"
            );
            assert_eq!(
                batch.top(index),
                reference.top(index),
                "delta={delta}, row={index}"
            );
        }
        assert_eq!(batch.top(count), reference.top(count), "delta={delta}");
    }
}
