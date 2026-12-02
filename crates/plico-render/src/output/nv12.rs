// Limited-range BT.709 coefficients from MyGO plugins/render/nv12.go (MIT, 2b2ff53d).
pub(super) fn rgba_to_nv12(src: &[u8], width: usize, dst: &mut [u8]) {
    let pixels = src.len() / 4;
    let (y, uv) = dst.split_at_mut(pixels);
    for (luma, p) in y.iter_mut().zip(src.as_chunks::<4>().0) {
        let [r, g, b, _] = p.map(i32::from);
        *luma = (((16 << 16) + 11966 * r + 40254 * g + 4064 * b + (1 << 15)) >> 16) as u8;
    }
    for (rows, chroma) in src.chunks_exact(8 * width).zip(uv.chunks_exact_mut(width)) {
        let (top, bottom) = rows.split_at(4 * width);
        for ((a, b), out) in top
            .as_chunks::<8>()
            .0
            .iter()
            .zip(bottom.as_chunks::<8>().0)
            .zip(chroma.as_chunks_mut::<2>().0)
        {
            let sum = |i: usize| {
                i32::from(a[i]) + i32::from(a[i + 4]) + i32::from(b[i]) + i32::from(b[i + 4])
            };
            let (r, g, b) = (sum(0), sum(1), sum(2));
            out[0] = ((((128 << 18) - 6596 * r - 22189 * g + 28784 * b + (1 << 17)) >> 18)
                .clamp(0, 255)) as u8;
            out[1] = ((((128 << 18) + 28784 * r - 26145 * g - 2639 * b + (1 << 17)) >> 18)
                .clamp(0, 255)) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bt709_uses_limited_range_and_averages_the_block_chroma() {
        let mut dst = [0; 6];
        super::rgba_to_nv12(&[255, 0, 0, 255].repeat(4), 2, &mut dst);
        assert_eq!(dst, [63, 63, 63, 63, 102, 240]);
        super::rgba_to_nv12(
            &[
                0, 0, 0, 0, 255, 255, 255, 255, 255, 0, 0, 255, 0, 0, 255, 255,
            ],
            2,
            &mut dst,
        );
        assert_eq!(dst, [16, 235, 63, 32, 150, 153]);
    }
}
