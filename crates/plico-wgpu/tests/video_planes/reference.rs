// CPU oracle for 4:2:0 sampling. Compute in byte units separately
// from the UNORM shader math.
pub fn rgba(
    [width, height]: [u32; 2],
    luma: &[u8],
    chroma: &[u8],
    matrix: u32,
    full: bool,
    siting: plico_wgpu::ChromaSiting,
) -> Vec<u8> {
    let cw = width.div_ceil(2) as i32;
    let ch = height.div_ceil(2) as i32;
    let (red_weight, blue_weight) =
        [(0.299, 0.114), (0.2126, 0.0722), (0.2627, 0.0593)][matrix as usize];
    let first_center = match siting {
        plico_wgpu::ChromaSiting::Centered => [1., 1.],
        plico_wgpu::ChromaSiting::Left => [0.5, 1.],
        plico_wgpu::ChromaSiting::TopLeft => [0.5, 0.5],
    };
    let mut result = Vec::with_capacity((width * height * 4) as usize);
    let at = |x: i32, y: i32, channel| {
        let index = y.clamp(0, ch - 1) * cw + x.clamp(0, cw - 1);
        f64::from(chroma[(index * 2) as usize + channel]) - 128.
    };
    for y in 0..height {
        for x in 0..width {
            let sx = (f64::from(x) + 0.5 - first_center[0]) * 0.5;
            let sy = (f64::from(y) + 0.5 - first_center[1]) * 0.5;
            let ix = sx.floor() as i32;
            let iy = sy.floor() as i32;
            let dx = sx - f64::from(ix);
            let dy = sy - f64::from(iy);
            let sample = |channel| {
                let top = at(ix, iy, channel) * (1. - dx) + at(ix + 1, iy, channel) * dx;
                let bottom = at(ix, iy + 1, channel) * (1. - dx) + at(ix + 1, iy + 1, channel) * dx;
                top * (1. - dy) + bottom * dy
            };
            let value = f64::from(luma[(y * width + x) as usize]);
            let (value, scale) = if full {
                (value, 1.)
            } else {
                ((value - 16.) * 255. / 219., 255. / 224.)
            };
            let red = 2. * (1. - red_weight) * sample(1) * scale;
            let blue = 2. * (1. - blue_weight) * sample(0) * scale;
            let green = -(red_weight * red + blue_weight * blue) / (1. - red_weight - blue_weight);
            result.extend(
                [red, green, blue].map(|offset| (value + offset).round().clamp(0., 255.) as u8),
            );
            result.push(255);
        }
    }
    result
}
