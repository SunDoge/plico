use gallery::mines::{Mines, Status};
use std::time::Duration;

#[test]
fn presets_and_custom_density_are_bounded() {
    assert_eq!(Mines::suggested_mines(9, 9), 10);
    assert_eq!(Mines::suggested_mines(16, 16), 40);
    assert_eq!(Mines::suggested_mines(30, 16), 99);
    for c in 1..=64 {
        for r in 1..=64 {
            assert!(Mines::suggested_mines(c, r) <= Mines::maximum_mines(c, r));
        }
    }
    let mut g = Mines::default();
    g.configure(0, 1000, usize::MAX);
    assert_eq!((g.columns, g.rows, g.mine_count), (1, 64, 55));
}
#[test]
fn first_reveal_is_safe_at_edges_and_center_and_seed_is_replayable() {
    for (c, r, m) in [
        (9, 9, 10),
        (16, 16, 40),
        (30, 16, 99),
        (2, 2, 3),
        (64, 64, 4087),
    ] {
        for i in [0, c * r / 2, c * r - 1] {
            let mut g = Mines::default();
            g.configure(c, r, m);
            let mut replay = g.clone();
            assert!(g.reveal(i));
            assert!(replay.reveal(i));
            assert_eq!(g, replay);
            assert_ne!(g.status, Status::Lost);
            assert!(!g.cells[i].mine);
            assert_eq!(g.cells.iter().filter(|c| c.mine).count(), m);
            if c * r >= m + 9 {
                assert_eq!(g.cells[i].adjacent, 0);
            }
            for j in 0..g.cells.len() {
                let adjacent = (0..g.cells.len())
                    .filter(|&k| {
                        k != j
                            && (k % c).abs_diff(j % c) <= 1
                            && (k / c).abs_diff(j / c) <= 1
                            && g.cells[k].mine
                    })
                    .count();
                assert_eq!(g.cells[j].adjacent as usize, adjacent);
            }
        }
    }
}
#[test]
fn flags_do_not_start_timer_and_empty_field_floods_and_wins() {
    let mut g = Mines::default();
    g.configure(9, 9, 0);
    assert!(g.flag(0));
    assert!(!g.reveal(0));
    assert_eq!(g.status, Status::Ready);
    g.time = Duration::from_secs(50);
    assert_eq!(g.elapsed(), Duration::ZERO);
    assert!(g.flag(0));
    assert!(g.reveal(40));
    assert_eq!(g.status, Status::Won);
    assert!(g.cells.iter().all(|c| c.open));
    assert!(!g.flag(0));
    assert!(!g.reveal(0));
}
#[test]
fn loss_reveals_unflagged_mines_and_freezes_timer() {
    let mut g = Mines::default();
    g.configure(9, 9, 10);
    g.reveal(40);
    let mine = g.cells.iter().position(|c| c.mine).unwrap();
    g.time += Duration::from_secs(12);
    assert!(g.reveal(mine));
    assert_eq!(g.status, Status::Lost);
    assert!(
        g.cells
            .iter()
            .filter(|c| c.mine && !c.flagged)
            .all(|c| c.open)
    );
    g.time += Duration::from_secs(20);
    assert_eq!(g.elapsed(), Duration::from_secs(12));
    assert!(!g.flag(1));
    g.restart();
    assert_eq!(g.status, Status::Ready);
    assert_eq!(g.flags(), 0);
}
#[test]
fn chord_requires_exact_flags_and_wrong_flags_can_explode() {
    let mut g = Mines::default();
    g.configure(9, 9, 10);
    g.reveal(40);
    let i = (0..81)
        .find(|&i| {
            g.cells[i].open
                && g.cells[i].adjacent > 0
                && (0..81).any(|j| {
                    j != i
                        && (j % 9).abs_diff(i % 9) <= 1
                        && (j / 9).abs_diff(i / 9) <= 1
                        && !g.cells[j].mine
                        && !g.cells[j].open
                })
        })
        .unwrap();
    assert!(!g.chord(i));
    let neighbors = (0usize..81)
        .filter(|&j| j != i && (j % 9).abs_diff(i % 9) <= 1 && (j / 9).abs_diff(i / 9) <= 1)
        .collect::<Vec<_>>();
    for &j in &neighbors {
        if g.cells[j].mine {
            g.flag(j);
        }
    }
    assert!(g.chord(i));
    assert_ne!(g.status, Status::Lost);
    // A constructed small field exercises the incorrect-flag branch exactly.
    let mut g = Mines::default();
    g.configure(2, 2, 1);
    g.status = Status::Running;
    g.cells[0].open = true;
    g.cells[0].adjacent = 1;
    g.cells[1].mine = true;
    g.cells[2].flagged = true;
    assert!(g.chord(0));
    assert_eq!(g.status, Status::Lost);
}
#[test]
fn opening_all_safe_cells_auto_flags_and_roundtrips() {
    let mut g = Mines::default();
    g.configure(9, 9, 10);
    g.reveal(40);
    for i in 0..81 {
        if !g.cells[i].mine {
            g.reveal(i);
        }
    }
    assert_eq!(g.status, Status::Won);
    assert_eq!(g.flags(), 10);
    let restored: Mines = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(restored.status, g.status);
    assert_eq!(restored.seed, g.seed);
    for (a, b) in restored.cells.iter().zip(&g.cells) {
        assert_eq!(
            (a.mine, a.open, a.flagged, a.adjacent),
            (b.mine, b.open, b.flagged, b.adjacent)
        );
        assert!((a.reveal_at - b.reveal_at).abs() < 1e-12);
    }
}
