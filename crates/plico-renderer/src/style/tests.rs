use super::*;

#[test]
fn retained_paint_records_stay_compact() {
    if usize::BITS == 64 {
        assert!(
            std::mem::size_of::<Paint>() <= 128,
            "Paint grew to {} bytes",
            std::mem::size_of::<Paint>()
        );
    }
}
