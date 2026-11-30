//! Gap geometry and hatching from MyGO ui/inspector_layout.go.
pub(super) type Rect = [f32; 4];
pub(super) fn intersection(a: Rect, b: Rect) -> Option<Rect> {
    let r = [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ];
    (r[2] - r[0] >= 0.5 && r[3] - r[1] >= 0.5).then_some(r)
}

pub(super) fn flex_room(
    bounds: Rect,
    mut items: Vec<Rect>,
    horizontal: bool,
    wrap: bool,
) -> Vec<Rect> {
    let orient = |r: Rect| {
        if horizontal {
            r
        } else {
            [r[1], r[0], r[3], r[2]]
        }
    };
    let [start, cross, end, cross_end] = orient(bounds);
    for item in &mut items {
        *item = orient(*item);
    }
    items.sort_by(|a, b| a[1].total_cmp(&b[1]));
    let mut room = Vec::new();
    let mut add = |r| {
        room.extend(intersection(bounds, orient(r)));
    };
    let mut at_cross = cross;
    let mut rest = items.as_mut_slice();
    while !rest.is_empty() {
        let mut count = 1;
        let mut hi = rest[0][3];
        while count < rest.len() && (!wrap || rest[count][1] < hi) {
            hi = hi.max(rest[count][3]);
            count += 1;
        }
        let (line, remaining) = rest.split_at_mut(count);
        let (lo, hi) = if wrap {
            (line[0][1], hi)
        } else {
            (cross, cross_end)
        };
        add([start, at_cross, end, lo]);
        line.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut at = start;
        for item in line {
            add([at, lo, item[0], hi]);
            at = at.max(item[2]);
        }
        add([at, lo, end, hi]);
        at_cross = hi;
        rest = remaining;
    }
    if wrap {
        add([start, at_cross, end, cross_end]);
    }
    room
}

pub(super) fn drawing(
    clip: Rect,
    content: Rect,
    room: &[Rect],
    color: &str,
    lines: &str,
) -> String {
    use std::fmt::Write;
    let w = clip[2] - clip[0];
    let h = clip[3] - clip[1];
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs><pattern id="gap" patternUnits="userSpaceOnUse" width="6" height="6"><rect width="6" height="6" fill="{color}" opacity=".14"/><path d="M0 6L6 0" stroke="{color}" opacity=".6"/></pattern></defs>"##
    );
    for r in room.iter().filter_map(|&r| intersection(r, clip)) {
        write!(
            svg,
            r##"<rect x="{}" y="{}" width="{}" height="{}" fill="url(#gap)"/>"##,
            r[0] - clip[0],
            r[1] - clip[1],
            r[2] - r[0],
            r[3] - r[1]
        )
        .unwrap();
    }
    write!(svg,r##"<rect x="{}" y="{}" width="{}" height="{}" stroke="{color}" stroke-dasharray="3 3" fill="none"/>{lines}</svg>"##,content[0]-clip[0],content[1]-clip[1],content[2]-content[0],content[3]-content[1]).unwrap();
    svg
}

#[cfg(test)]
mod tests {
    use super::flex_room;

    #[test]
    fn reversed_children_and_wrapped_lines_leave_distinct_gaps() {
        let room = flex_room(
            [0., 0., 40., 30.],
            vec![[25., 0., 40., 10.], [0., 20., 40., 30.], [0., 0., 15., 10.]],
            true,
            true,
        );
        assert_eq!(room, [[15., 0., 25., 10.], [0., 10., 40., 20.]]);
        let room = flex_room(
            [0., 0., 40., 30.],
            vec![[10., 20., 20., 30.], [0., 0., 10., 10.]],
            false,
            false,
        );
        assert_eq!(room, [[0., 10., 40., 20.]]);
    }
}
