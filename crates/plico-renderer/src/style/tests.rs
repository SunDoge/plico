use super::*;

#[test]
fn retained_paint_records_stay_compact() {
    if usize::BITS == 64 {
        assert!(
            size_of::<Paint>() <= 128,
            "Paint grew to {} bytes",
            size_of::<Paint>()
        );
    }
}
