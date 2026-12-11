use super::*;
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
fn multilingual_markdown_with_inline_styles_round_trips() {
    let line = concat!(
        "普通文本 **bold** and *italic*, ~~older~~ or <u>underlined</u>. ",
        "[A longer multilingual link 中文](https://example.com/news/research/article/1423). ",
        "A `code span` and ![an attachment](image.png).  ",
    );
    let document = Text::from_markdown(&line.repeat(96));
    let markdown = document.to_markdown();
    assert_eq!(Text::from_markdown(&markdown), document);
}
