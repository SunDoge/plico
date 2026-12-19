/// AppKit indices count UTF-16 units; Plico preedit selection counts UTF-8 bytes.
pub fn byte_at(text: &str, index: usize) -> usize {
    let mut n = 0;
    for (byte, c) in text.char_indices() {
        n += c.len_utf16();
        if n > index {
            return byte;
        }
    }
    text.len()
}
pub fn document(text: &str, anchor: usize, cursor: usize, marked: &str) -> String {
    let start = anchor.min(cursor);
    let end = anchor.max(cursor);
    if marked.is_empty() || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
        return text.to_owned();
    }
    format!("{}{marked}{}", &text[..start], &text[end..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_never_splits_a_surrogate_pair() {
        let s = "中😀e\u{301}";
        assert_eq!(
            [0, 1, 2, 3, 4, 5, usize::MAX].map(|i| byte_at(s, i)),
            [0, 3, 3, 7, 8, 10, 10]
        );
    }
    #[test]
    fn marked_text_replaces_a_reversed_selection() {
        assert_eq!(document("a😀z", 5, 1, "汉字"), "a汉字z");
        assert_eq!(document("a😀z", 1, 1, "汉字"), "a汉字😀z");
        assert_eq!(document("a😀z", 1, 5, ""), "a😀z");
        assert_eq!(document("a😀z", 2, 5, "汉字"), "a😀z");
    }
}
