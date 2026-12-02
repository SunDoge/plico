// Calendar domain cases from MyGO ui/chart/chart_test.go, TestTimeNice.
use chrono::{DateTime, Datelike, FixedOffset, TimeZone, Utc};
use plico::chart::Time;

#[test]
fn calendar_boundaries_follow_the_chosen_interval_and_endpoint_zone() {
    let cases = [
        (
            "2026-03-05T14:07:00+09:00",
            "2026-03-05T15:53:00+09:00",
            5,
            "2026-03-05T14:00:00+09:00",
            "2026-03-05T16:00:00+09:00",
        ),
        (
            "2026-01-15T00:00:00Z",
            "2026-04-02T00:00:00Z",
            3,
            "2026-01-01T00:00:00Z",
            "2026-05-01T00:00:00Z",
        ),
        (
            "2019-06-01T00:00:00Z",
            "2026-03-01T00:00:00Z",
            4,
            "2018-01-01T00:00:00Z",
            "2028-01-01T00:00:00Z",
        ),
        (
            "2026-03-05T00:00:00Z",
            "2026-03-19T00:00:00Z",
            2,
            "2026-03-01T00:00:00Z",
            "2026-03-22T00:00:00Z",
        ),
        (
            "2026-01-01T00:00:00.120Z",
            "2026-01-01T00:00:00.870Z",
            5,
            "2026-01-01T00:00:00Z",
            "2026-01-01T00:00:01Z",
        ),
    ];
    let parse = |s: &str| s.parse::<DateTime<FixedOffset>>().unwrap();
    for (from, to, count, start, end) in cases {
        let (from, to, start, end) = (parse(from), parse(to), parse(start), parse(end));
        let domain = Time::new(from, to);
        let result = domain.clone().nice(count);
        assert_eq!(result, Time::new(start, end));
        assert_eq!(result.from.offset(), from.offset());
        assert_eq!(result.to.offset(), to.offset());
        assert_eq!(Time::new(to, from).nice(count), Time::new(end, start));
        assert_eq!(domain.clone().nice(0), domain);
        assert_eq!(Time::new(from, from).nice(count), Time::new(from, from));
    }
}

#[test]
fn rounding_across_year_zero_and_chrono_limits_preserves_the_domain() {
    let start = Utc.with_ymd_and_hms(-500, 6, 1, 0, 0, 0).unwrap();
    let end = Utc.with_ymd_and_hms(2026, 3, 1, 0, 0, 0).unwrap();
    for count in [1, 5] {
        let extended = Time::new(start, end).nice(count);
        assert!(extended.from <= start && extended.to >= end);
        assert_eq!((extended.from.month(), extended.from.day()), (1, 1));
    }
    let extreme = Time::new(DateTime::<Utc>::MIN_UTC, DateTime::<Utc>::MAX_UTC);
    assert_eq!(extreme.clone().nice(1), extreme);
}
