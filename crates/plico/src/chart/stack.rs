// Translated from MyGO ui/chart/stack.go. See third_party/README.md.

/// The two edges of a value in a stack, in data units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Segment {
    pub lo: f64,
    pub hi: f64,
}

/// How parallel series are stacked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stacking {
    #[default]
    Standard,
    Normalized,
    Center,
}

/// Stack each column of the input series. Missing and NaN values occupy no space.
pub fn stack(series: &[&[f64]], stacking: Stacking) -> Vec<Vec<Segment>> {
    let columns = series.iter().map(|series| series.len()).max().unwrap_or(0);
    let mut segments = vec![vec![Segment::default(); columns]; series.len()];
    for index in 0..columns {
        let (mut up, mut down, mut total) = (0., 0., 0.);
        for (series, output) in series.iter().zip(&mut segments) {
            let value = series
                .get(index)
                .copied()
                .filter(|value| !value.is_nan())
                .unwrap_or(0.);
            total += value.abs();
            output[index] = if value < 0. && stacking != Stacking::Center {
                let segment = Segment {
                    lo: down + value,
                    hi: down,
                };
                down += value;
                segment
            } else {
                let segment = Segment {
                    lo: up,
                    hi: up + value,
                };
                up += value;
                segment
            };
        }
        let (shift, scale) = match stacking {
            Stacking::Center => (-up * 0.5, 1.),
            Stacking::Normalized if total > 0. => (0., total.recip()),
            _ => continue,
        };
        for output in &mut segments {
            let segment = &mut output[index];
            segment.lo = (segment.lo + shift) * scale;
            segment.hi = (segment.hi + shift) * scale;
        }
    }
    segments
}
