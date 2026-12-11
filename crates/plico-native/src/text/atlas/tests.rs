use super::*;

#[test]
fn clearing_the_atlas_recreates_the_same_working_set() {
    let mut atlas = Atlas::new().unwrap();
    let text = "ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 àçü 中文🙂";
    let glyphs: Vec<_> = [14., 19.25, 29.5]
        .into_iter()
        .flat_map(|size| atlas.shape(text, size, 400).unwrap())
        .collect();
    let fill = |atlas: &mut Atlas| {
        for glyph in &glyphs {
            for phase in 0..4 {
                atlas.get(glyph, phase).unwrap();
            }
        }
        atlas.entry_count()
    };
    let misses = fill(&mut atlas);
    assert!(misses > 700);
    atlas.clear();
    assert_eq!(fill(&mut atlas), misses);
}
