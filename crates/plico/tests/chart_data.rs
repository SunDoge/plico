#[path = "chart_data/time_nice.rs"]
mod time_nice;

use chrono::{FixedOffset, LocalResult, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Utc};
use plico::chart::{
    Band, Linear, Log, MinMaxIndex, Segment, Stacking, SymLog, Time, extent, min_max, stack,
};

#[test]
fn linear_nices_and_formats_decimal_ticks_in_domain_order() {
    assert_eq!(extent(&[f64::NAN, 8., -2.]), (-2., 8.));
    assert_eq!(extent(&[f64::NAN]), (0., 1.));
    assert_eq!(Linear::new(0., 87.).nice(10), Linear::new(0., 90.));
    assert_eq!(Linear::new(87., 0.).nice(5), Linear::new(100., 0.));
    let scale = Linear::new(0.4, -0.4);
    let labels: Vec<_> = scale.ticks(4).into_iter().map(|tick| tick.label).collect();
    assert_eq!(labels, ["0.4", "0.2", "0.0", "-0.2", "-0.4"]);
    assert_eq!(scale.ticks_with(4, |x| format!("{x} Hz"))[2].label, "0 Hz");
    let large = Linear::new(-f64::MAX, f64::MAX);
    assert_eq!((large.at(0.), large.invert(0.5)), (0.5, 0.));
}

#[test]
fn band_steps_keep_inter_bar_space_selectable() {
    let labels = ["Jan", "Feb", "Mar"];
    let bands = Band::new(&labels).padding(0.3, 0.2);
    let jan = bands.band(0);
    let feb = bands.band(1);
    assert!(0. < jan.lo && jan.hi < feb.lo);
    assert_eq!(bands.index((jan.hi + feb.lo) * 0.5 - 0.002), Some(0));
    assert_eq!(bands.index((jan.hi + feb.lo) * 0.5 + 0.002), Some(1));
    assert_eq!(bands.index(1.08), None);
    assert_eq!(bands.index(f32::NAN), None);
    assert_eq!(bands.ticks()[1].label, "Feb");
}

#[test]
fn log_scales_retain_subnormals_and_descending_domains() {
    let wide = Log::new(f64::from_bits(1), 1.);
    let middle = 2_f64.powi(-537);
    assert!((wide.at(middle) - 0.5).abs() < 1e-6);
    assert!((wide.invert(0.5) / middle - 1.).abs() < 1e-12);
    let descending = Log::new(-1., -100.);
    assert_eq!(descending.at(-10.), 0.5);
    assert_eq!(descending.ticks(5).first().unwrap().value, -1.);
    assert_eq!(descending.ticks(5).last().unwrap().value, -100.);
    assert!(Log::new(-1., 100.).at(1.).is_nan());
    let clamped = Log {
        clamp: true,
        ..Log::new(1., 100.)
    };
    assert_eq!(clamped.at(0.), 0.);
    assert!(
        Log::new(1., 100.)
            .ticks(5)
            .iter()
            .any(|tick| tick.label.is_empty())
    );
    assert!(
        Log::new(1., 100.)
            .ticks_with(5, |_| "tick".into())
            .iter()
            .all(|tick| tick.label == "tick")
    );

    let signed = SymLog {
        constant: f64::from_bits(1),
        ..SymLog::new(-1., 1.)
    };
    assert_eq!(signed.at(0.), 0.5);
    assert!((signed.invert(0.75) / middle - 1.).abs() < 1e-12);
    assert_eq!(SymLog::new(-100., 100.).nice(1), SymLog::new(-100., 100.));
}

#[test]
fn calendar_ticks_align_to_local_dates_and_preserve_reverse_order() {
    let zone = FixedOffset::east_opt(19_800).unwrap();
    let start = zone.with_ymd_and_hms(2024, 2, 27, 15, 30, 0).unwrap();
    let end = zone.with_ymd_and_hms(2024, 3, 3, 15, 30, 0).unwrap();
    let reversed = Time::new(end, start);
    let labels: Vec<_> = reversed
        .ticks(5)
        .into_iter()
        .map(|tick| tick.label)
        .collect();
    assert_eq!(labels, ["Mar 3", "Mar 2", "Mar", "Feb 29", "Feb 28"]);
    assert_eq!(reversed.invert(0.5), Some(start + TimeDelta::hours(60)));
    assert_eq!(reversed.invert(f32::NAN), None);

    let from = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    let ms = Time::new(from, from + TimeDelta::milliseconds(10));
    let ticks = ms.ticks(5);
    assert_eq!(ticks[1].label, ".002");
    assert_eq!(ticks[1].at, 0.2);
}

#[derive(Clone, Copy)]
struct SpringZone;

impl TimeZone for SpringZone {
    type Offset = FixedOffset;

    fn from_offset(_: &Self::Offset) -> Self {
        Self
    }

    fn offset_from_local_date(&self, local: &NaiveDate) -> LocalResult<Self::Offset> {
        self.offset_from_local_datetime(&local.and_hms_opt(0, 0, 0).unwrap())
    }

    fn offset_from_local_datetime(&self, local: &NaiveDateTime) -> LocalResult<Self::Offset> {
        let one = FixedOffset::east_opt(3600).unwrap();
        let two = FixedOffset::east_opt(7200).unwrap();
        for offset in [one, two] {
            if self.offset_from_utc_datetime(
                &(*local - TimeDelta::seconds(i64::from(offset.local_minus_utc()))),
            ) == offset
            {
                return LocalResult::Single(offset);
            }
        }
        LocalResult::None
    }

    fn offset_from_utc_date(&self, utc: &NaiveDate) -> Self::Offset {
        self.offset_from_utc_datetime(&utc.and_hms_opt(0, 0, 0).unwrap())
    }

    fn offset_from_utc_datetime(&self, utc: &NaiveDateTime) -> Self::Offset {
        let jump = NaiveDate::from_ymd_opt(2026, 3, 29)
            .unwrap()
            .and_hms_opt(1, 0, 0)
            .unwrap();
        FixedOffset::east_opt(if *utc < jump { 3600 } else { 7200 }).unwrap()
    }
}

#[test]
fn hourly_ticks_skip_the_nonexistent_hour_at_a_clock_change() {
    let zone = SpringZone;
    let from = zone.with_ymd_and_hms(2026, 3, 29, 0, 0, 0).unwrap();
    let to = zone.with_ymd_and_hms(2026, 3, 29, 5, 0, 0).unwrap();
    let labels: Vec<_> = Time::new(from, to)
        .ticks(4)
        .into_iter()
        .map(|tick| tick.label)
        .collect();
    assert_eq!(labels, ["Mar 29", "01:00", "03:00", "04:00", "05:00"]);
}

#[test]
fn stacks_split_signed_values_and_treat_missing_as_empty() {
    let data: &[&[f64]] = &[&[2., 4.], &[-3., f64::NAN], &[5.]];
    let standard = stack(data, Stacking::Standard);
    assert_eq!(standard[1][0], Segment { lo: -3., hi: 0. });
    assert_eq!(standard[2][0], Segment { lo: 2., hi: 7. });
    assert_eq!(standard[2][1], Segment { lo: 4., hi: 4. });
    let normalized = stack(data, Stacking::Normalized);
    assert!((normalized[2][0].hi - 0.7).abs() < 1e-12);
    assert!((normalized[1][0].lo + 0.3).abs() < 1e-12);
    let centered = stack(&[&[1.], &[3.]], Stacking::Center);
    assert_eq!(centered[0][0], Segment { lo: -2., hi: -1. });
    assert_eq!(centered[1][0], Segment { lo: -1., hi: 2. });
}

#[test]
fn min_max_retains_visible_spikes_gaps_and_neighbors_in_order() {
    let points = [
        [-0.2, 0.],
        [0.01, 1.],
        [0.02, 50.],
        [0.03, -30.],
        [0.04, 0.],
        [f32::NAN, 0.],
        [0.7, 3.],
        [1.1, 4.],
    ];
    let mut output = Vec::with_capacity(20);
    min_max(&mut output, &points, 4);
    assert_eq!(&output[..4], &[points[0], points[2], points[3], points[4]]);
    assert!(output[4].iter().all(|p| p.is_nan()));
    assert_eq!(&output[5..], &points[6..]);
    assert_eq!(output.capacity(), 20);
}

#[test]
fn indexed_extrema_match_direct_sampling_after_append_and_zoom() {
    let mut points: Vec<_> = (0..16_000)
        .map(|i| [i as f32 / 8., ((i * 37) % 199) as f32])
        .collect();
    points[991][1] = f32::NAN;
    points[11001][1] = f32::INFINITY;
    let mut index = MinMaxIndex::default();
    index.update(&points[..17]);
    index.update(&points[..4631]);
    index.update(&points);
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    for (lo, hi, width) in [
        (0., 2000., 13),
        (83.5, 1900.7, 5),
        (760., 761., 300),
        (12., 199., 1),
    ] {
        let normalized: Vec<_> = points
            .iter()
            .map(|&[x, y]| [(x - lo) / (hi - lo), y])
            .collect();
        min_max(&mut expected, &normalized, width);
        index.query(&mut actual, &points, lo..=hi, width);
        assert_eq!(
            actual.len(),
            expected.len(),
            "{lo}..{hi} across {width} pixels"
        );
        for (a, b) in actual.iter().zip(&expected) {
            assert!(a == b || a[0].is_nan() && b[0].is_nan(), "{a:?} {b:?}");
        }
    }
}
