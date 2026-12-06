use super::*;
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    hint::black_box,
    time::Instant,
};

#[test]
fn markdown_escapes_preserve_the_output_prefix_and_destination_bytes() {
    let mut output = String::from("> **");
    let start = output.len();
    write_escaped(&mut output, "42. [a]&x");
    escape_block_start(&mut output, start);
    assert_eq!(output, r"> **42\. \[a\]\&x");
    write_destination(&mut output, "a b(c)\\<中文>\r\n\t&");
    assert_eq!(
        output,
        r"> **42\. \[a\]\&x<a b(c)%5C%3C中文%3E%0D%0A%09&amp;>"
    );
}

#[test]
#[ignore = "manual CPU benchmark for mixed rich text Markdown export"]
fn profile_richtext_markdown_export() {
    let line = concat!(
        "普通文本 **bold** and *italic*, ~~older~~ or <u>underlined</u>. ",
        "[A longer multilingual link 中文](https://example.com/news/research/article/1423). ",
        "A `code span` and ![an attachment](image.png).  ",
    );
    let document = Text::from_markdown(&line.repeat(96));
    let markdown = document.to_markdown();
    assert_eq!(Text::from_markdown(&markdown), document);
    let mut digest = DefaultHasher::new();
    markdown.hash(&mut digest);
    let mut samples = Vec::new();
    for iteration in 0..440 {
        let start = Instant::now();
        black_box(black_box(&document).to_markdown());
        if iteration >= 40 {
            samples.push(start.elapsed());
        }
    }
    samples.sort_unstable();
    eprintln!(
        "bytes={} p50 {:?} p95 {:?} digest {:016x}",
        markdown.len(),
        samples[200],
        samples[380],
        digest.finish()
    );
}
