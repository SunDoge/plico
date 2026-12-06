use super::*;
use crate::{HostView, Source};
use plico::{UiContext, component, widgets::column};
use plico_renderer::{FrameSource, TextContext};
use std::{hint::black_box, time::Instant};

struct SnapList {
    leading_height: f32,
}

impl HostView for SnapList {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(200.)
            .height(120.)
            .scroll_y(true)
            .scroll_snap(Snap::Mandatory)
            .children(|cx| {
                column(cx).height(self.leading_height).shrink(0.).end();
                for row in 0..1024_u64 {
                    column(cx)
                        .key(row)
                        .width(100.)
                        .height(12.)
                        .shrink(0.)
                        .snap_align_y(Align::Start)
                        .end();
                }
            });
    }
}

#[test]
fn retained_snap_mark_tracks_position_after_layout() {
    let mut source = Source::new(SnapList {
        leading_height: 20.,
    });
    let mut text = TextContext::new();
    source.build_frame(&mut text, 400, 300);
    let port = source
        .placed_nodes()
        .iter()
        .position(|node| node.scroll.scrollable[1])
        .unwrap();
    let marker = SnapMarker::Element(source.placed_nodes()[port + 514].node_id);
    let point = source
        .adapter
        .find_snap(&source.engine, port, 1, 0., SnapSearch::Marker(marker))
        .unwrap();
    assert_eq!(point.offset, 20. + 512. * 12.);
    let port_id = source.placed_nodes()[port].node_id;
    source
        .adapter
        .apply_snap(port_id, 1, point, false, Duration::ZERO);
    source.build_frame(&mut text, 400, 300);
    assert_eq!(source.placed_nodes()[port].scroll.offset[1], point.offset);
    source.update(|view| view.leading_height = 39.);
    source.build_frame(&mut text, 400, 300);
    assert_eq!(
        source.placed_nodes()[port].scroll.offset[1],
        39. + 512. * 12.
    );
}

struct SnapBranches;

impl HostView for SnapBranches {
    #[component]
    fn show(&mut self, cx: &mut UiContext<'_>) {
        column(cx)
            .width(200.)
            .height(120.)
            .scroll_y(true)
            .scroll_snap(Snap::Mandatory)
            .children(|cx| {
                column(cx).width(0.).height(40.).shrink(0.).children(|cx| {
                    column(cx)
                        .width(131.)
                        .height(12.)
                        .shrink(0.)
                        .snap_align_y(Align::Start)
                        .end();
                });
                column(cx)
                    .width(110.)
                    .height(140.)
                    .shrink(0.)
                    .scroll_y(true)
                    .snap_align_y(Align::Start)
                    .children(|cx| {
                        column(cx)
                            .width(111.)
                            .height(200.)
                            .shrink(0.)
                            .snap_align_y(Align::Start)
                            .end();
                    });
                column(cx)
                    .width(120.)
                    .height(50.)
                    .absolute(0., 40.)
                    .snap_align_y(Align::Start)
                    .children(|cx| {
                        column(cx)
                            .width(121.)
                            .height(12.)
                            .snap_align_y(Align::Start)
                            .end();
                    });
            });
        column(cx).width(140.).height(60.).children(|cx| {
            column(cx)
                .width(141.)
                .height(12.)
                .snap_align_y(Align::Start)
                .end();
        });
    }
}

#[test]
fn retained_snap_mark_respects_placement_boundaries() {
    let mut source = Source::new(SnapBranches);
    source.build_frame(&mut TextContext::new(), 400, 300);
    let placed = source.placed_nodes();
    let port = placed
        .iter()
        .position(|node| node.scroll.scrollable[1])
        .unwrap();
    let at_width = |width| {
        placed
            .iter()
            .find(|node| node.rect[2] - node.rect[0] == width)
            .unwrap()
    };
    let find = |width| {
        let marker = SnapMarker::Element(at_width(width).node_id);
        source
            .adapter
            .find_snap(&source.engine, port, 1, 0., SnapSearch::Marker(marker))
    };

    assert!(find(110.).is_some(), "the nested scrollport is a mark");
    assert!(
        find(111.).is_none(),
        "the inner mark belongs to the nested scrollport"
    );
    assert!(find(120.).is_none(), "absolute node");
    assert!(find(121.).is_none(), "absolute subtree");
    let parent = at_width(131.).parent_node_id.unwrap();
    assert!(!source.adapter.placed_indices.contains_key(&parent));
    assert!(
        find(131.).is_some(),
        "the unplaced parent does not hide the mark"
    );
    assert!(find(141.).is_none(), "sibling subtree");
}

#[test]
#[ignore = "release microbenchmark"]
fn profile_retained_snap_mark() {
    const QUERIES: usize = 2048;
    let mut source = Source::new(SnapList {
        leading_height: 20.,
    });
    source.build_frame(&mut TextContext::new(), 400, 300);
    let port = source
        .placed_nodes()
        .iter()
        .position(|node| node.scroll.scrollable[1])
        .unwrap();
    for row in [32, 512, 960] {
        let marker = SnapMarker::Element(source.placed_nodes()[port + 2 + row].node_id);
        let mut samples = [Duration::ZERO; 23];
        for sample in &mut samples {
            let start = Instant::now();
            for query in 0..QUERIES {
                black_box(
                    source
                        .adapter
                        .find_snap(
                            &source.engine,
                            port,
                            1,
                            black_box(query as f32),
                            SnapSearch::Marker(black_box(marker)),
                        )
                        .unwrap()
                        .offset,
                );
            }
            *sample = start.elapsed();
        }
        samples.sort_unstable();
        println!("row {row}, {QUERIES} queries, p50 {:?}", samples[11]);
    }
}

#[test]
fn snap_destination_preserves_order_and_direction() {
    let mut source = Source::new(SnapList {
        leading_height: 20.,
    });
    source.build_frame(&mut TextContext::new(), 400, 300);
    let placed = source.placed_nodes();
    let port = placed
        .iter()
        .position(|node| node.scroll.scrollable[1])
        .unwrap();
    let destination = |at, from| {
        source
            .adapter
            .snap_destination(&source.engine, port, 1, at, from)
            .unwrap()
    };
    let first_row = SnapMarker::Element(placed[port + 2].node_id);
    let second_row = SnapMarker::Element(placed[port + 3].node_id);
    assert_eq!(destination(26., None).offset, 20.);
    assert!(destination(26., None).marker == Some(first_row));
    assert!(destination(26., Some(20.)).marker == Some(second_row));
    assert!(destination(26., Some(32.)).marker == Some(first_row));
    let end = placed[port].scroll.range[1];
    assert_eq!(destination(end + 8., Some(end)).offset, end);
    assert!(destination(end + 8., Some(end)).marker.is_none());
}

#[test]
#[ignore = "release microbenchmark"]
fn profile_snap_destination() {
    const QUERIES: usize = 2048;
    let mut source = Source::new(SnapList {
        leading_height: 20.,
    });
    source.build_frame(&mut TextContext::new(), 400, 300);
    let port = source
        .placed_nodes()
        .iter()
        .position(|node| node.scroll.scrollable[1])
        .unwrap();
    let mut samples = [Duration::ZERO; 23];
    let mut checksum = 0.;
    for sample in &mut samples {
        let start = Instant::now();
        for query in 0..QUERIES {
            let row = query * 13 % 990;
            let at = 20. + row as f32 * 12.;
            let from = (query % 2 == 0).then_some(at - 6.);
            let point = source
                .adapter
                .snap_destination(&source.engine, port, 1, black_box(at + 3.), black_box(from))
                .unwrap();
            checksum += black_box(point.offset);
        }
        *sample = start.elapsed();
    }
    samples.sort_unstable();
    println!(
        "{QUERIES} nearest/directional queries, p50 {:?}, checksum {checksum}",
        samples[11]
    );
}
