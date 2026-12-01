// Frequency and DC contracts from MyGO audio/resample_test.go, 2b2ff53d.
use plico_audio::{MAX_RESAMPLE_REACH, Resampler};
use std::f64::consts::TAU;

/// Generate separate input tones so the alias measurement cannot include the
/// passband control, then measure complex amplitude at the output frequency.
fn response(step: f64, tones: [f64; 2]) -> [f64; 2] {
    let sampler = Resampler::new(step).unwrap();
    let n = 4800;
    let start = sampler.reach();
    let source: Vec<[f32; 2]> = (0..(n as f64 * step).ceil() as usize + 2 * start + 2)
        .map(|i| tones.map(|hz| (0.5 * (TAU * hz * i as f64 / (48000. * step)).sin()) as f32))
        .collect();
    let mut projection = [[0.; 2]; 2];
    for i in 0..n {
        let pos = start as f64 + i as f64 * step;
        let frame = sampler.sample(pos.fract(), |delta| {
            source[(pos as isize + delta as isize) as usize]
        });
        for ch in 0..2 {
            let (s, c) = (TAU * tones[ch] * i as f64 / 48000.).sin_cos();
            projection[ch][0] += f64::from(frame[ch]) * s;
            projection[ch][1] += f64::from(frame[ch]) * c;
        }
    }
    projection.map(|[s, c]| 20. * (4. * s.hypot(c) / n as f64).log10())
}

#[test]
fn downsampling_preserves_passband_and_rejects_folded_stereo_tones() {
    for (step, pass, stop) in [
        (88200. / 48000., 20000., 24500.),
        (2., 18000., 30000.),
        (4., 6000., 90000.),
        (1.25, 1250., 25000.),
        (6., 3000., 27000.),
        (12., 12000., 30000.),
        (32., 8000., 25280.),
        (64., 4000., 64000.),
    ] {
        let [control, alias] = response(step, [pass, stop]);
        assert!(control.abs() < 0.1, "{step}x {pass} Hz: {control} dB");
        assert!(alias < -80., "{step}x {stop} Hz: {alias} dB");
    }
    let [center, _] = response(2., [22000., 32000.]);
    assert!((center + 6.).abs() < 0.1, "22 kHz cutoff: {center} dB");
}

#[test]
fn dc_gain_is_unity_at_every_phase_and_kernels_remain_bounded() {
    let mut sampler = Resampler::new(1.).unwrap();
    for step in [
        0.25,
        1.,
        1.000_001,
        1.9,
        8.,
        8.001,
        12.,
        64.,
        f64::MAX,
        1.5,
        0.75,
    ] {
        sampler.set_step(step).unwrap();
        let reach = sampler.reach();
        assert!(reach <= MAX_RESAMPLE_REACH);
        for i in 0..=257 {
            let got = sampler.sample(i as f64 / 257., |offset| {
                assert!((1 - reach as i32..=reach as i32).contains(&offset));
                [0.75, -0.125]
            });
            assert!(
                (got[0] - 0.75).abs() < 3e-6 && (got[1] + 0.125).abs() < 1e-6,
                "{step}@{i}: {got:?}"
            );
        }
    }
}

#[test]
fn spline_reproduces_ramps_and_integer_phases_read_only_the_requested_sample() {
    let mut sampler = Resampler::new(1.).unwrap();
    let mut offsets = vec![];
    assert_eq!(
        sampler.sample(0., |i| {
            offsets.push(i);
            [2., 3.]
        }),
        [2., 3.]
    );
    assert_eq!(offsets, [0]);
    sampler.set_step(0.5).unwrap();
    assert_eq!(sampler.reach(), 2);
    assert_eq!(
        sampler.sample(0.25, |i| [i as f32, -2. * i as f32]),
        [0.25, -0.5]
    );
    assert_eq!(
        sampler.sample(0.5, |i| [f32::from(i == 0), 0.]),
        [0.5625, 0.]
    );
    assert_eq!(
        sampler.sample(f64::NAN, |_| panic!("invalid phase requested a frame")),
        [0.; 2]
    );
    for step in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(sampler.set_step(step).is_err());
    }
    assert_eq!(sampler.reach(), 2);
}
