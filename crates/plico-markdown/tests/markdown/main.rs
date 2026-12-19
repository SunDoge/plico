use plico_markdown::Stream;

mod alerts;
mod anchors;
mod footnotes;
mod link_handlers;
mod link_menu;
mod link_tooltip;
mod restore;
mod selection;
mod stream;
mod table_semantics;
mod tasks;

fn stream(markdown: &str, finished: bool) -> Stream {
    let mut stream = Stream::default();
    stream.reduced_motion = true;
    stream.push(markdown);
    if finished {
        stream.finish();
    }
    stream
}
