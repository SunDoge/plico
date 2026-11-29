// Persistent paragraph sequence following MyGO ui/richtext/seq.go.
use super::Paragraph;
use std::sync::Arc;

pub(super) type Tree = Arc<Node>;

pub(super) enum Body {
    Paragraph(Box<Paragraph>),
    Branch(Tree, Tree),
}

pub(super) struct Node {
    pub body: Body,
    pub count: usize,
    pub runes: usize,
    pub units: usize,
    height: usize,
}

pub(super) fn leaf(paragraph: Paragraph) -> Tree {
    Arc::new(Node {
        runes: paragraph.len() + 1,
        units: paragraph
            .runs
            .iter()
            .map(|r| r.text.encode_utf16().count())
            .sum::<usize>()
            + 1,
        body: Body::Paragraph(Box::new(paragraph)),
        count: 1,
        height: 1,
    })
}

fn branch(left: Tree, right: Tree) -> Tree {
    Arc::new(Node {
        count: left.count + right.count,
        runes: left.runes + right.runes,
        units: left.units + right.units,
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
    let (left, rest) = split(tree.clone(), first);
    let right = rest.and_then(|rest| split(rest, count).1);
    join(join(left, build(items)), right).expect("text always has one paragraph")
}

pub(super) fn leaf_at(tree: &Tree, index: usize) -> (usize, &Tree) {
    match &tree.body {
        Body::Paragraph(_) => (0, tree),
        Body::Branch(left, _) if index < left.count => leaf_at(left, index),
        Body::Branch(left, right) => {
            let (start, node) = leaf_at(right, index - left.count);
            (start + left.runes, node)
        }
    }
}

impl Node {
    /// Locate a document boundary in both scalar and UTF-16 coordinates.
    pub(super) fn boundary(&self, offset: usize, utf16: bool) -> (usize, usize) {
        match &self.body {
            Body::Branch(left, right) => {
                let extent = if utf16 { left.units } else { left.runes };
                if offset < extent {
                    return left.boundary(offset, utf16);
                }
                let (r, u) = right.boundary(offset - extent, utf16);
                (left.runes + r, left.units + u)
            }
            Body::Paragraph(p) => {
                let mut runes = 0;
                let mut units = 0;
                for ch in p.runs.iter().flat_map(|run| run.text.chars()) {
                    if (utf16 && units + ch.len_utf16() > offset) || (!utf16 && runes == offset) {
                        break;
                    }
                    runes += 1;
                    units += ch.len_utf16();
                }
                (runes, units)
            }
        }
    }
    pub(super) fn locate(&self, offset: usize) -> (usize, usize, &Paragraph) {
        match &self.body {
            Body::Paragraph(paragraph) => (0, 0, paragraph),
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
            Body::Branch(left, _) if index < left.count => left.get(index),
            Body::Branch(left, right) => right.get(index - left.count),
        }
    }

    pub(super) fn range(&self, start: usize, end: usize) -> Paragraphs<'_> {
        let mut iter = Paragraphs {
            pending: Vec::new(),
            remaining: end - start,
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
}

impl<'a> Paragraphs<'a> {
    fn seek(&mut self, mut node: &'a Node, mut index: usize) {
        while let Body::Branch(left, right) = &node.body {
            if index < left.count {
                self.pending.push(right);
                node = left;
            } else {
                index -= left.count;
                node = right;
            }
        }
        self.pending.push(node);
    }
}

impl<'a> Iterator for Paragraphs<'a> {
    type Item = &'a Paragraph;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        let mut next = self.pending.pop()?;
        while let Body::Branch(left, right) = &next.body {
            self.pending.push(right);
            next = left;
        }
        self.remaining -= 1;
        match &next.body {
            Body::Paragraph(paragraph) => Some(paragraph),
            Body::Branch(..) => unreachable!(),
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for Paragraphs<'_> {}
