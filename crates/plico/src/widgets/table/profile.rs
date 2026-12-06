use super::*;
use std::{hint::black_box, time::Instant};

#[test]
fn saved_column_order_widths_and_frozen_prefix_are_resolved_independently() {
    let mut columns = [
        TableColumnSpec::new("a", "A"),
        TableColumnSpec::new("b", "B"),
        TableColumnSpec::new("c", "C"),
        TableColumnSpec::new("d", "D"),
    ];
    columns[0].width = 40.;
    columns[1].width = 56.;
    columns[1].fixed = true;
    columns[1].frozen = true;
    columns[2].min_width = 36.;
    columns[3].width = 62.;
    columns[3].max_width = 52.;
    columns[3].frozen = true;
    let mut state = TableState::default();
    state.columns.widths = HashMap::from([("a", f32::INFINITY), ("b", 999.), ("d", 110.)]);
    assert!(matches!(
        state.displayed_columns(&columns),
        Cow::Borrowed(_)
    ));
    state.columns.order = vec!["d", "missing", "d", "b", "c"];
    let order = state.displayed_columns(&columns);
    assert_eq!(
        order.iter().map(|column| column.id).collect::<Vec<_>>(),
        ["d", "b", "c", "a"]
    );
    let resolved = state.columns.resolve(&columns, 220.);
    let values: Vec<_> = resolved
        .iter()
        .map(|column| {
            (
                column.index,
                column.width,
                column.flexible,
                column.frozen_at,
            )
        })
        .collect();
    assert_eq!(
        values,
        [
            (3, 52., false, Some(0.)),
            (1, 56., false, Some(52.)),
            (2, 56., true, None),
            (0, 56., true, None),
        ]
    );
}

#[test]
#[ignore = "manual CPU benchmark for table width and cell-order preparation"]
fn profile_table_column_preparation() {
    for count in [6, 96] {
        let columns: Vec<_> = (0..count)
            .map(|i| {
                let id = Box::leak(format!("column-{i:02}").into_boxed_str());
                let mut column = TableColumnSpec::new(id, id);
                column.width = if i % 4 == 0 { 0. } else { 75. };
                column.fixed = i % 7 == 1;
                column.frozen = i < 3;
                column
            })
            .collect();
        for customized in [false, true] {
            let mut state = TableState::default();
            if customized {
                state.columns.order = columns.iter().rev().map(|column| column.id).collect();
                state.columns.widths = columns
                    .iter()
                    .step_by(3)
                    .map(|column| (column.id, 115.))
                    .collect();
            }
            let mut times = Vec::new();
            for round in 0..120 {
                let start = Instant::now();
                for _ in 0..240 {
                    black_box(black_box(&state).columns.resolve(black_box(&columns), 840.));
                    black_box(black_box(&state).displayed_columns(black_box(&columns)));
                }
                if round >= 20 {
                    times.push(start.elapsed());
                }
            }
            times.sort_unstable();
            eprintln!(
                "columns={count} custom={customized} p50 {:?} p95 {:?}",
                times[50], times[95]
            );
        }
    }
}
