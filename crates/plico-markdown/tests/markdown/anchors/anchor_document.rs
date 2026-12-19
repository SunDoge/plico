use plico_markdown::{AnchorBlock, Block, BlockKind, Document};

pub fn filler() -> String {
    "A paragraph before the destination.\n\n".repeat(26)
}

fn find_block<'a>(blocks: &'a [Block], matches: &impl Fn(&Block) -> bool) -> Option<&'a Block> {
    blocks.iter().find_map(|block| {
        if matches(block) {
            Some(block)
        } else {
            find_block(&block.children, matches)
        }
    })
}

pub fn resolve<'a>(doc: &'a Document, name: &str) -> Option<AnchorBlock<'a>> {
    match name {
        "^Case" | "target" | "^Late" => {
            let suffix = if name == "target" { "^Case" } else { name };
            find_block(doc.blocks(), &|block| {
                block.kind == BlockKind::Paragraph && block.text.ends_with(suffix)
            })
            .map(AnchorBlock::from)
        }
        "^item" => find_block(doc.blocks(), &|block| {
            block.kind == BlockKind::Item
                && block
                    .children
                    .first()
                    .is_some_and(|child| child.text.ends_with(name))
        })
        .map(AnchorBlock::from),
        "^cell" | "^row" => {
            let table = find_block(doc.blocks(), &|block| block.table.is_some())?
                .table
                .as_ref()?;
            if name == "^row" {
                table.rows.last().map(AnchorBlock::from)
            } else {
                table
                    .rows
                    .iter()
                    .flat_map(|row| &row.cells)
                    .find(|cell| cell.text.ends_with(name))
                    .map(AnchorBlock::from)
            }
        }
        "FOREIGN" => {
            static OTHER: std::sync::OnceLock<Document> = std::sync::OnceLock::new();
            let doc = OTHER.get_or_init(|| {
                let mut document = Document::default();
                document.update("Other document", std::time::Duration::ZERO);
                document
            });
            doc.blocks().first().map(AnchorBlock::from)
        }
        _ => None,
    }
}
