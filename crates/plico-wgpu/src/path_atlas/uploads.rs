//! Upload plans for completed atlas writes.
#[derive(Clone, Copy)]
pub(super) struct MaskUpload {
    pub(super) rect: [u32; 4],
    texels: u32,
}

impl MaskUpload {
    pub(super) fn new(rect: [u32; 4]) -> Self {
        Self {
            rect,
            texels: area(rect),
        }
    }

    fn merge(&mut self, next: Self) -> bool {
        let [left, top, right, bottom] = self.rect;
        let [x, y, end_x, end_y] = next.rect;
        let bounds = [left.min(x), top.min(y), right.max(end_x), bottom.max(end_y)];
        let texels = self.texels + next.texels;
        if area(bounds) > 2 * texels {
            return false;
        }
        self.rect = bounds;
        self.texels = texels;
        true
    }
}

fn area([left, top, right, bottom]: [u32; 4]) -> u32 {
    (right - left) * (bottom - top)
}

fn shelf_order(upload: &MaskUpload) -> (u32, u32) {
    (upload.rect[1], upload.rect[0])
}

fn coalesce(uploads: &mut Vec<MaskUpload>) {
    let mut written = 0;
    for index in 0..uploads.len() {
        let next = uploads[index];
        if written > 0 && uploads[written - 1].merge(next) {
            continue;
        }
        uploads[written] = next;
        written += 1;
    }
    uploads.truncate(written);
}

pub(super) fn select_uploads<'a>(
    dirty: &'a mut Vec<MaskUpload>,
    spatial: &'a mut Vec<MaskUpload>,
) -> &'a [MaskUpload] {
    // Draw order can alternate between allocation shelves. Try packing nearby
    // writes together while preserving the old plan as a bound on both copy
    // calls and uploaded texels.
    spatial.clear();
    if dirty.len() > 2 && !dirty.is_sorted_by_key(shelf_order) {
        spatial.extend_from_slice(dirty);
    }
    coalesce(dirty);
    if dirty.len() < 2 || spatial.is_empty() {
        return dirty;
    }
    spatial.sort_unstable_by_key(shelf_order);
    coalesce(spatial);
    let texels = |plan: &[MaskUpload]| plan.iter().map(|upload| area(upload.rect)).sum::<u32>();
    let old = (dirty.len(), texels(dirty));
    let new = (spatial.len(), texels(spatial));
    if new.0 <= old.0 && new.1 <= old.1 && new != old {
        spatial
    } else {
        dirty
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separated_draws_on_the_same_shelf_share_one_upload() {
        let mut dirty = [[0, 0, 16, 16], [96, 96, 112, 112], [16, 0, 32, 16]]
            .map(MaskUpload::new)
            .to_vec();
        let mut spatial = Vec::new();
        let planned = select_uploads(&mut dirty, &mut spatial);
        assert_eq!(
            planned.iter().map(|upload| upload.rect).collect::<Vec<_>>(),
            [[0, 0, 32, 16], [96, 96, 112, 112]],
        );
        assert_eq!(
            planned.iter().map(|upload| area(upload.rect)).sum::<u32>(),
            768
        );
    }

    #[test]
    fn spatial_order_keeps_the_original_plan_when_it_expands_transfers() {
        let mut dirty = [[0, 0, 16, 16], [0, 16, 16, 32], [36, 0, 52, 16]]
            .map(MaskUpload::new)
            .to_vec();
        let mut spatial = Vec::new();
        let planned = select_uploads(&mut dirty, &mut spatial);
        assert_eq!(
            planned.iter().map(|upload| upload.rect).collect::<Vec<_>>(),
            [[0, 0, 16, 32], [36, 0, 52, 16]],
        );
    }
}
