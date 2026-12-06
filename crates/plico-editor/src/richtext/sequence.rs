// Persistent paragraph sequence following MyGO ui/richtext/seq.go.
use super::{Attributes, ListKind, Paragraph};
use std::{cmp::Ordering, ops::Range, sync::Arc};

#[cfg(test)]
#[path = "sequence/list_tests.rs"]
mod list_tests;
#[cfg(test)]
#[path = "sequence/paste_tests.rs"]
mod paste_tests;
mod positions;

pub(super) type Tree = Arc<Node>;

enum Body {
    Paragraph(Box<Paragraph>),
    IndexedParagraph(Box<positions::IndexedParagraph>),
    Branch(Tree, Tree),
}

pub(super) struct Node {
    body: Body,
    pub count: usize,
    pub runes: usize,
    pub units: usize,
    // One-based list depth. Zero marks a paragraph that resets numbering.
    numbered_depth: u16,
    numbered_at_depth: usize,
    has_paragraph_ids: bool,
    // A balanced tree cannot have 255 levels within an addressable leaf count.
    height: u8,
}

pub(super) fn leaf(paragraph: Paragraph) -> Tree {
    let numbered = paragraph.style.list == ListKind::Numbers;
    let has_paragraph_ids = !paragraph.style.id.is_empty();
    let numbered_depth = if numbered {
        u16::from(paragraph.style.indent) + 1
    } else {
        0
    };
    let runes = paragraph.len() + 1;
    // Each UTF-8 lead byte of a four-byte scalar contributes one extra UTF-16 unit.
    let units = runes
        + paragraph
            .runs
            .iter()
            .map(|run| run.text.bytes().filter(|&byte| byte >= 0xf0).count())
            .sum::<usize>();
    let ascii_run = matches!(paragraph.runs.as_slice(), [run] if run.text.len() == runes - 1);
    let body = if !ascii_run && runes > positions::STRIDE * 2 {
        Body::IndexedParagraph(Box::new(positions::IndexedParagraph::new(paragraph)))
    } else {
        Body::Paragraph(Box::new(paragraph))
    };
    Arc::new(Node {
        runes,
        units,
        body,
        count: 1,
        numbered_depth,
        numbered_at_depth: usize::from(numbered),
        has_paragraph_ids,
        height: 1,
    })
}

fn branch(left: Tree, right: Tree) -> Tree {
    let numbered_depth = left.numbered_depth.min(right.numbered_depth);
    let numbered_at_depth = left.numbered_at_depth
        * usize::from(left.numbered_depth == numbered_depth)
        + right.numbered_at_depth * usize::from(right.numbered_depth == numbered_depth);
    Arc::new(Node {
        count: left.count + right.count,
        runes: left.runes + right.runes,
        units: left.units + right.units,
        numbered_depth,
        numbered_at_depth,
        has_paragraph_ids: left.has_paragraph_ids || right.has_paragraph_ids,
        height: left.height.max(right.height) + 1,
        body: Body::Branch(left, right),
    })
}

fn children(node: &Node) -> (&Tree, &Tree) {
    let Body::Branch(left, right) = &node.body else {
        unreachable!("an unbalanced subtree must have children")
    };
    (left, right)
}

fn balance(left: Tree, right: Tree) -> Tree {
    if left.height > right.height + 1 {
        let (a, b) = children(&left);
        if a.height >= b.height {
            return branch(a.clone(), branch(b.clone(), right));
        }
        let (c, d) = children(b);
        return branch(branch(a.clone(), c.clone()), branch(d.clone(), right));
    }
    if right.height > left.height + 1 {
        let (a, b) = children(&right);
        if b.height >= a.height {
            return branch(branch(left, a.clone()), b.clone());
        }
        let (c, d) = children(a);
        return branch(branch(left, c.clone()), branch(d.clone(), b.clone()));
    }
    branch(left, right)
}

fn join(left: Option<Tree>, right: Option<Tree>) -> Option<Tree> {
    let (left, right) = match (left, right) {
        (Some(left), Some(right)) => (left, right),
        (one, None) | (None, one) => return one,
    };
    Some(join_nodes(left, right))
}

fn join_nodes(left: Tree, right: Tree) -> Tree {
    if left.height > right.height + 1 {
        let (a, b) = children(&left);
        return balance(a.clone(), join_nodes(b.clone(), right));
    }
    if right.height > left.height + 1 {
        let (a, b) = children(&right);
        return balance(join_nodes(left, a.clone()), b.clone());
    }
    branch(left, right)
}

pub(super) fn build(items: &[Tree]) -> Option<Tree> {
    match items.len() {
        0 => None,
        1 => Some(items[0].clone()),
        count => {
            let (left, right) = items.split_at(count / 2);
            join(build(left), build(right))
        }
    }
}

fn split(tree: Tree, index: usize) -> (Option<Tree>, Option<Tree>) {
    if index == 0 {
        return (None, Some(tree));
    }
    if index >= tree.count {
        return (Some(tree), None);
    }
    let (left, right) = children(&tree);
    if index < left.count {
        let (before, after) = split(left.clone(), index);
        return (before, join(after, Some(right.clone())));
    }
    let (before, after) = split(right.clone(), index - left.count);
    (join(Some(left.clone()), before), after)
}

pub(super) fn replace(tree: &Tree, first: usize, count: usize, items: &[Tree]) -> Tree {
    if count == items.len() {
        return replace_in_place(tree, first, items);
    }
    splice(tree, first..first + count, build(items))
}

fn splice(tree: &Tree, range: Range<usize>, replacement: Option<Tree>) -> Tree {
    let (left, rest) = split(tree.clone(), range.start);
    let right = rest.and_then(|rest| split(rest, range.len()).1);
    join(join(left, replacement), right).expect("text always has one paragraph")
}

pub(super) fn paste(
    tree: &Tree,
    range: Range<usize>,
    fragment: &Tree,
    first: Tree,
    last: Tree,
) -> Tree {
    debug_assert!(fragment.count >= 2);
    let prefix = if fragment.count > 2 {
        join_nodes(first, without_ids(&slice(fragment, 1..fragment.count - 1)))
    } else {
        first
    };
    splice(tree, range, Some(join_nodes(prefix, last)))
}

fn without_ids(tree: &Tree) -> Tree {
    if !tree.has_paragraph_ids {
        return tree.clone();
    }
    match &tree.body {
        Body::Branch(left, right) => branch(without_ids(left), without_ids(right)),
        Body::Paragraph(_) | Body::IndexedParagraph(_) => {
            let mut paragraph = tree.paragraph().clone();
            paragraph.style.id.clear();
            leaf(paragraph)
        }
    }
}

pub(super) fn slice(tree: &Tree, range: Range<usize>) -> Tree {
    debug_assert!(!range.is_empty());
    let (_, rest) = split(tree.clone(), range.start);
    split(rest.unwrap(), range.len()).0.unwrap()
}

fn replace_in_place(tree: &Tree, first: usize, items: &[Tree]) -> Tree {
    if items.is_empty() {
        return tree.clone();
    }
    match &tree.body {
        Body::Paragraph(_) | Body::IndexedParagraph(_) => items[0].clone(),
        Body::Branch(left, right) => {
            let (before, after) = items.split_at(left.count.saturating_sub(first).min(items.len()));
            branch(
                replace_in_place(left, first, before),
                replace_in_place(right, first.saturating_sub(left.count), after),
            )
        }
    }
}

/// Visit conservative, ordered ranges of changed paragraph identities.
/// Both trees cover the same number of paragraphs. If a structural edit
/// repartitioned a subtree, its whole range is a candidate for inspection.
pub(super) fn changed_paragraphs(
    old: &Tree,
    new: &Tree,
    start: usize,
    relevant: &impl Fn(&Range<usize>) -> bool,
    visit: &mut impl FnMut(Range<usize>),
) {
    if Arc::ptr_eq(old, new) {
        return;
    }
    let range = start..start + new.count;
    if !relevant(&range) {
        return;
    }
    if let (Body::Branch(a, b), Body::Branch(c, d)) = (&old.body, &new.body)
        && a.count == c.count
    {
        changed_paragraphs(a, c, start, relevant, visit);
        changed_paragraphs(b, d, start + a.count, relevant, visit);
    } else {
        visit(range);
    }
}

/// Count shared paragraph identities from one edge across tree rotations.
/// Keep the next subtree on top of each stack, splitting the larger one
/// until both cover the same interval in the chosen traversal direction.
pub(super) fn shared_edge(old: &Tree, new: &Tree, limit: usize, reverse: bool) -> usize {
    fn expand(stack: &mut Vec<&Tree>, reverse: bool) {
        let (left, right) = children(stack.pop().unwrap());
        let [later, next] = if reverse {
            [left, right]
        } else {
            [right, left]
        };
        stack.extend([later, next]);
    }

    let mut a = vec![old];
    let mut b = vec![new];
    let mut shared = 0;
    while shared < limit {
        let [Some(&left), Some(&right)] = [a.last(), b.last()] else {
            break;
        };
        match left.count.cmp(&right.count) {
            Ordering::Greater => expand(&mut a, reverse),
            Ordering::Less => expand(&mut b, reverse),
            Ordering::Equal if Arc::ptr_eq(left, right) => {
                shared += left.count;
                a.pop();
                b.pop();
            }
            Ordering::Equal if left.count == 1 => break,
            Ordering::Equal => {
                expand(&mut a, reverse);
                expand(&mut b, reverse);
            }
        }
    }
    shared.min(limit)
}

pub(super) fn leaf_at(tree: &Tree, index: usize) -> (usize, &Tree) {
    match &tree.body {
        Body::Paragraph(_) | Body::IndexedParagraph(_) => (0, tree),
        Body::Branch(left, _) if index < left.count => leaf_at(left, index),
        Body::Branch(left, right) => {
            let (start, node) = leaf_at(right, index - left.count);
            (start + left.runes, node)
        }
    }
}

impl Node {
    fn paragraph(&self) -> &Paragraph {
        match &self.body {
            Body::Paragraph(paragraph) => paragraph,
            Body::IndexedParagraph(indexed) => &indexed.paragraph,
            Body::Branch(..) => unreachable!("a branch has no paragraph"),
        }
    }

    pub(super) fn append_text(&self, range: Range<usize>, output: &mut String) {
        if range.is_empty() {
            return;
        }
        if let Body::Branch(left, right) = &self.body {
            left.append_text(range.start..range.end.min(left.runes), output);
            right.append_text(
                range.start.saturating_sub(left.runes)..range.end.saturating_sub(left.runes),
                output,
            );
            return;
        }
        // A leaf includes its separator. Only document-level callers clamp
        // away the virtual separator after the last paragraph.
        let len = self.runes - 1;
        let append_newline = range.end > len;
        let content = range.start..range.end.min(len);
        self.visit_text(content, |text, _| output.push_str(text));
        if append_newline {
            output.push('\n');
        }
    }

    pub(super) fn visit_text(&self, range: Range<usize>, mut visit: impl FnMut(&str, &Attributes)) {
        if range.is_empty() {
            return;
        }
        let len = self.runes - 1;
        match &self.body {
            Body::Paragraph(plain) => {
                if let [run] = plain.runs.as_slice()
                    && run.text.len() == len
                {
                    visit(&run.text[range], &run.attributes);
                } else {
                    positions::visit_text(&plain.runs, range, visit);
                }
            }
            Body::IndexedParagraph(indexed) => {
                if range.start == 0 && range.end == len {
                    for run in &indexed.paragraph.runs {
                        visit(&run.text, &run.attributes);
                    }
                } else {
                    indexed.visit_text(range, visit);
                }
            }
            Body::Branch(..) => unreachable!(),
        }
    }

    /// Count numbered items of `depth` in the suffix immediately before
    /// `end`. Return false once a shallower or non-numbered paragraph stops it.
    pub(super) fn count_numbered_before(&self, end: usize, depth: u16, count: &mut usize) -> bool {
        if end == 0 {
            return true;
        }
        if end == self.count && self.numbered_depth >= depth {
            if self.numbered_depth == depth {
                *count += self.numbered_at_depth;
            }
            return true;
        }
        let Body::Branch(left, right) = &self.body else {
            return false;
        };
        if end > left.count && !right.count_numbered_before(end - left.count, depth, count) {
            return false;
        }
        left.count_numbered_before(end.min(left.count), depth, count)
    }

    /// Locate a document boundary in both scalar and UTF-16 coordinates.
    pub(super) fn boundary(&self, offset: usize, utf16: bool) -> (usize, usize) {
        // A scalar has two UTF-16 units only outside the BMP.
        if self.runes == self.units {
            return (offset, offset);
        }
        match &self.body {
            Body::Branch(left, right) => {
                let extent = if utf16 { left.units } else { left.runes };
                if offset < extent {
                    return left.boundary(offset, utf16);
                }
                let (r, u) = right.boundary(offset - extent, utf16);
                (left.runes + r, left.units + u)
            }
            Body::Paragraph(p) => positions::scan(
                p.runs.iter().flat_map(|run| run.text.chars()),
                0,
                0,
                offset,
                utf16,
            ),
            Body::IndexedParagraph(p) => p.boundary(offset, utf16),
        }
    }
    pub(super) fn locate(&self, offset: usize) -> (usize, usize, &Paragraph) {
        match &self.body {
            Body::Paragraph(paragraph) => (0, 0, paragraph),
            Body::IndexedParagraph(indexed) => (0, 0, &indexed.paragraph),
            Body::Branch(left, _) if offset < left.runes => left.locate(offset),
            Body::Branch(left, right) => {
                let (index, start, paragraph) = right.locate(offset - left.runes);
                (left.count + index, left.runes + start, paragraph)
            }
        }
    }

    pub(super) fn get(&self, index: usize) -> Option<&Paragraph> {
        match &self.body {
            Body::Paragraph(paragraph) => (index == 0).then_some(paragraph),
            Body::IndexedParagraph(indexed) => (index == 0).then_some(&indexed.paragraph),
            Body::Branch(left, _) if index < left.count => left.get(index),
            Body::Branch(left, right) => right.get(index - left.count),
        }
    }

    pub(super) fn range(&self, start: usize, end: usize) -> Paragraphs<'_> {
        let mut iter = Paragraphs {
            pending: Vec::new(),
            remaining: end - start,
            start_rune: 0,
        };
        if start < end {
            iter.seek(self, start);
        }
        iter
    }
}

pub struct Paragraphs<'a> {
    pending: Vec<&'a Node>,
    remaining: usize,
    start_rune: usize,
}

impl<'a> Paragraphs<'a> {
    fn seek(&mut self, mut node: &'a Node, mut index: usize) {
        while let Body::Branch(left, right) = &node.body {
            if index < left.count {
                self.pending.push(right);
                node = left;
            } else {
                index -= left.count;
                self.start_rune += left.runes;
                node = right;
            }
        }
        self.pending.push(node);
    }
    fn next_leaf(&mut self) -> Option<&'a Node> {
        if self.remaining == 0 {
            return None;
        }
        let mut next = self.pending.pop()?;
        while let Body::Branch(left, right) = &next.body {
            self.pending.push(right);
            next = left;
        }
        self.remaining -= 1;
        Some(next)
    }

    pub(super) fn with_ranges(mut self) -> impl Iterator<Item = (Range<usize>, &'a Paragraph)> {
        std::iter::from_fn(move || {
            let leaf = self.next_leaf()?;
            let start = self.start_rune;
            self.start_rune += leaf.runes;
            Some((start..self.start_rune - 1, leaf.paragraph()))
        })
    }
}

impl<'a> Iterator for Paragraphs<'a> {
    type Item = &'a Paragraph;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_leaf().map(Node::paragraph)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for Paragraphs<'_> {}
