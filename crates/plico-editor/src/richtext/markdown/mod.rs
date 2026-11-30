//! Markdown exchange follows MyGO ui/richtext/markdown.go and markdown_parse.go.
mod export;
mod import;

use super::Text;

impl Text {
    /// Import CommonMark and GitHub list, table and strikethrough extensions.
    pub fn from_markdown(markdown: &str) -> Self {
        import::read(markdown)
    }

    /// Export the formatting and structure represented by Markdown.
    pub fn to_markdown(&self) -> String {
        export::write(self)
    }
}
