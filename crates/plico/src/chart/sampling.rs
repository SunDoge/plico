// Translated from MyGO ui/chart/downsample.go and index.go. See third_party/README.md.

use std::ops::{Range, RangeInclusive};

const BLOCK: usize = 16;

/// Keep the first and last sample of each finite run and each pixel column's
/// extrema, in source order. X must be nondecreasing within a finite run;
/// it is expressed as a fraction of the plot. Output retains one neighbor
/// beyond each visible edge and reuses its existing allocation.
pub fn min_max(output: &mut Vec<[f32; 2]>, points: &[[f32; 2]], width: usize) {
    output.clear();
    if width == 0 {
        return;
    }
    let mut runs = points.split(|point| !finite(*point));
    for run in &mut runs {
        let x = |i: usize| run[i][0];
        if let Some(range) = visible(0..run.len(), x) {
            SampleOutput::new(output, run, x, width).scan(range);
        }
    }
}

/// Retain completed blocks of extrema for repeated pan, zoom and resize.
/// Call `update` with the entire unchanged prefix and any appended points.
/// Call `reset` before replacing or dropping any samples. The caller keeps
/// ownership of the samples and supplies the same slice to `query`.
#[derive(Default)]
pub struct MinMaxIndex {
    count: usize,
    runs: Vec<Range<usize>>,
    levels: Vec<Vec<[usize; 2]>>,
}

impl MinMaxIndex {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update(&mut self, points: &[[f32; 2]]) {
        let previous = self.count;
        assert!(
            points.len() >= previous,
            "reset the chart index before dropping samples"
        );
        self.count = points.len();
        for (index, &point) in points.iter().enumerate().skip(previous) {
            if !finite(point) {
                continue;
            }
            if let Some(run) = self.runs.last_mut().filter(|run| run.end == index) {
                run.end += 1;
            } else {
                self.runs.push(index..index + 1);
            }
        }
        if self.levels.is_empty() {
            self.levels.push(Vec::new());
        }
        for block in previous / BLOCK..points.len() / BLOCK {
            let start = block * BLOCK;
            let extrema = (start + 1..start + BLOCK).fold([start; 2], |extrema, index| {
                merge(points, extrema, [index; 2])
            });
            self.levels[0].push(extrema);
            let mut level = 0;
            while self.levels[level].len().is_multiple_of(2) {
                let pair = &self.levels[level][self.levels[level].len() - 2..];
                let extrema = merge(points, pair[0], pair[1]);
                level += 1;
                if level == self.levels.len() {
                    self.levels.push(Vec::new());
                }
                self.levels[level].push(extrema);
            }
        }
    }

    /// Query the indexed samples in a visible x-domain, emitting normalized x
    /// fractions and original y-values. A query never transforms the history.
    pub fn query(
        &self,
        output: &mut Vec<[f32; 2]>,
        points: &[[f32; 2]],
        domain: RangeInclusive<f32>,
        width: usize,
    ) {
        output.clear();
        assert_eq!(
            points.len(),
            self.count,
            "update the chart index before querying a new length"
        );
        let lo = *domain.start();
        let span = *domain.end() - lo;
        if width == 0 || !span.is_finite() || span <= 0. {
            return;
        }
        let x = |index: usize| (points[index][0] - lo) / span;
        for run in &self.runs {
            let start = run.start
                + points[run.clone()]
                    .partition_point(|point| (point[0] - lo) / span == f32::NEG_INFINITY);
            let end = start
                + points[start..run.end]
                    .partition_point(|point| (point[0] - lo) / span < f32::INFINITY);
            let Some(range) = visible(start..end, x) else {
                continue;
            };
            let mut samples = SampleOutput::new(output, points, x, width);
            if range.len() / (4 * BLOCK) <= width {
                samples.scan(range);
                continue;
            }
            samples.start(range.start);
            let mut index = range.start;
            while index < range.end {
                let block = index / BLOCK;
                let remaining = (range.end - index) / BLOCK;
                if index % BLOCK != 0 || remaining == 0 || !(0. ..=1.).contains(&x(index)) {
                    samples.add(index);
                    index += 1;
                    continue;
                }
                let level =
                    (usize::BITS - remaining.leading_zeros() - 1).min(block.trailing_zeros());
                let mut count = BLOCK << level;
                let column = samples.column(index);
                while count >= BLOCK {
                    let end = index + count - 1;
                    if x(end) <= 1. && samples.column(end) == column {
                        break;
                    }
                    count >>= 1;
                }
                if count < BLOCK {
                    samples.add(index);
                    index += 1;
                } else {
                    let level = (count / BLOCK).trailing_zeros() as usize;
                    let [low, high] = self.levels[level][index / count];
                    samples.add(low.min(high));
                    samples.add(low.max(high));
                    index += count;
                }
            }
            samples.finish(range.end - 1);
        }
    }
}

fn finite([x, y]: [f32; 2]) -> bool {
    x.is_finite() && y.is_finite()
}

fn merge(points: &[[f32; 2]], a: [usize; 2], b: [usize; 2]) -> [usize; 2] {
    [
        if points[b[0]][1] < points[a[0]][1] {
            b[0]
        } else {
            a[0]
        },
        if points[b[1]][1] > points[a[1]][1] {
            b[1]
        } else {
            a[1]
        },
    ]
}

fn lower_bound(mut range: Range<usize>, mut before: impl FnMut(usize) -> bool) -> usize {
    while range.start < range.end {
        let middle = range.start + range.len() / 2;
        if before(middle) {
            range.start = middle + 1;
        } else {
            range.end = middle;
        }
    }
    range.start
}

fn visible(run: Range<usize>, x: impl Fn(usize) -> f32) -> Option<Range<usize>> {
    let first = lower_bound(run.clone(), |index| x(index) < 0.);
    let end = lower_bound(run.clone(), |index| x(index) <= 1.);
    if first == run.end || (first == run.start && first == end) {
        return None;
    }
    Some(first.saturating_sub(1).max(run.start)..(end + 1).min(run.end))
}

struct SampleOutput<'a, X> {
    output: &'a mut Vec<[f32; 2]>,
    source: &'a [[f32; 2]],
    x: X,
    width: usize,
    last: Option<usize>,
    extrema: [usize; 2],
    bucket: f64,
}

impl<'a, X: Fn(usize) -> f32> SampleOutput<'a, X> {
    fn new(output: &'a mut Vec<[f32; 2]>, source: &'a [[f32; 2]], x: X, width: usize) -> Self {
        Self {
            output,
            source,
            x,
            width,
            last: None,
            extrema: [0; 2],
            bucket: 0.,
        }
    }

    fn column(&self, index: usize) -> f64 {
        (f64::from((self.x)(index)) * self.width as f64).floor()
    }

    fn emit(&mut self, index: usize) {
        if self.last != Some(index) {
            self.output.push([(self.x)(index), self.source[index][1]]);
            self.last = Some(index);
        }
    }

    fn start(&mut self, index: usize) {
        if !self.output.is_empty() {
            self.output.push([f32::NAN; 2]);
        }
        self.extrema = [index; 2];
        self.bucket = self.column(index);
        self.emit(index);
    }

    fn add(&mut self, index: usize) {
        let column = self.column(index);
        if column != self.bucket || !(0. ..=1.).contains(&(self.x)(index)) {
            self.flush();
            self.extrema = [index; 2];
            self.bucket = column;
        }
        self.extrema = merge(self.source, self.extrema, [index; 2]);
    }

    fn flush(&mut self) {
        let [a, b] = self.extrema;
        self.emit(a.min(b));
        self.emit(a.max(b));
    }

    fn finish(&mut self, index: usize) {
        self.flush();
        self.emit(index);
    }

    fn scan(&mut self, range: Range<usize>) {
        self.start(range.start);
        for index in range.clone().skip(1) {
            self.add(index);
        }
        self.finish(range.end - 1);
    }
}
