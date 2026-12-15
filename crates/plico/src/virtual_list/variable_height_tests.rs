use super::{HEIGHT_BLOCK, VariableHeights};

#[test]
fn sparse_measurements_keep_lookup_consistent_across_a_million_rows() {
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
    for i in 0..1_024 {
        let row = (i * 907 + 58) % count;
        let offset = heights.top(row) + 0.5;
        assert_eq!(heights.row_at(offset), row);
    }
}

#[test]
fn shifts_keep_the_total_height_when_no_measurements_are_lost() {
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
        for shift in [delta, -delta, delta, -delta] {
            heights.shift(shift);
            assert_eq!(heights.top(count), extent);
        }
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

#[test]
fn width_change_discards_indexed_and_pending_rows_without_reallocating() {
    let mut heights = VariableHeights::with_estimate(3000, 32.);
    heights.set(0, 48.);
    heights.set(100, 16.);
    assert_eq!(heights.top(1), 48.);
    heights.set(200, 90.);
    let storage = heights.blocks.capacity();
    heights.clear_measurements();
    assert_eq!(heights.blocks.capacity(), storage);
    assert_eq!(heights.top(3000), 96000.);
    assert_eq!(heights.row_at(32.), 1);
    assert!(heights.set(100, 16.));
    heights.resize(4000);
    assert_eq!(heights.top(4000), 127984.);
    heights.resize(100);
    heights.resize(4000);
    assert_eq!(heights.top(4000), 128000.);
}
