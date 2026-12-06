//! Series-parallel transistor networks.
//!
//! A pull-down network is an arbitrary series-parallel composition of NMOS
//! transistors; the pull-up network is its dual. The same tree type is used
//! with different leaf payloads: net ids for reported circuits and function
//! ids while searching.

use alloc::string::String;
use alloc::vec::Vec;

/// A series-parallel network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpTree<L> {
    /// A single device.
    Leaf(L),
    /// Devices connected in series (the order is irrelevant).
    Series(Vec<SpTree<L>>),
    /// Branches connected in parallel (the order is irrelevant).
    Parallel(Vec<SpTree<L>>),
}

impl<L: Clone + core::fmt::Debug> SpTree<L> {
    /// Number of leaves (transistors).
    #[must_use]
    pub fn leaf_count(&self) -> usize {
        match self {
            Self::Leaf(_) => 1,
            Self::Series(children) | Self::Parallel(children) => {
                children.iter().map(Self::leaf_count).sum()
            }
        }
    }

    /// Collect the leaves in depth-first order.
    pub fn collect_leaves<'a>(&'a self, out: &mut Vec<&'a L>) {
        match self {
            Self::Leaf(leaf) => out.push(leaf),
            Self::Series(children) | Self::Parallel(children) => {
                for child in children {
                    child.collect_leaves(out);
                }
            }
        }
    }

    /// Clone all leaves in depth-first order.
    #[must_use]
    pub fn leaves(&self) -> Vec<L> {
        let mut out = Vec::new();
        self.collect_leaves(&mut out);
        out.into_iter().cloned().collect()
    }

    /// Map every leaf with a function.
    #[must_use]
    pub fn map<M: Clone>(&self, map: &impl Fn(&L) -> M) -> SpTree<M> {
        match self {
            Self::Leaf(leaf) => SpTree::Leaf(map(leaf)),
            Self::Series(children) => {
                SpTree::Series(children.iter().map(|child| child.map(map)).collect())
            }
            Self::Parallel(children) => {
                SpTree::Parallel(children.iter().map(|child| child.map(map)).collect())
            }
        }
    }

    /// The dual network: series becomes parallel and vice versa.
    ///
    /// For a static CMOS gate the pull-up network is the dual of the pull-down
    /// network with the same transistor gates.
    #[must_use]
    pub fn dual(&self) -> SpTree<L> {
        match self {
            Self::Leaf(leaf) => SpTree::Leaf(leaf.clone()),
            Self::Series(children) => {
                SpTree::Parallel(children.iter().map(|child| child.dual()).collect())
            }
            Self::Parallel(children) => {
                SpTree::Series(children.iter().map(|child| child.dual()).collect())
            }
        }
    }

    /// Flatten nested nodes of the same kind and sort children canonically.
    #[must_use]
    pub fn canonical(&self) -> SpTree<L>
    where
        L: Ord,
    {
        match self {
            Self::Leaf(leaf) => Self::Leaf(leaf.clone()),
            Self::Series(children) => {
                let mut flat = Vec::new();
                for child in children {
                    match child.canonical() {
                        SpTree::Series(grand_children) => flat.extend(grand_children),
                        other => flat.push(other),
                    }
                }
                flat.sort_by_cached_key(|node| node.canonical_key());
                if flat.len() == 1 {
                    flat.pop().expect("non-empty")
                } else {
                    Self::Series(flat)
                }
            }
            Self::Parallel(children) => {
                let mut flat = Vec::new();
                for child in children {
                    match child.canonical() {
                        SpTree::Parallel(grand_children) => flat.extend(grand_children),
                        other => flat.push(other),
                    }
                }
                flat.sort_by_cached_key(|node| node.canonical_key());
                if flat.len() == 1 {
                    flat.pop().expect("non-empty")
                } else {
                    Self::Parallel(flat)
                }
            }
        }
    }

    /// Structural key used for canonical ordering and deduplication.
    #[must_use]
    pub fn canonical_key(&self) -> String
    where
        L: core::fmt::Debug,
    {
        let mut text = String::new();
        self.push_key(&mut text);
        text
    }

    fn push_key(&self, out: &mut String) {
        use core::fmt::Write;
        match self {
            Self::Leaf(leaf) => {
                let _ = write!(out, "L{leaf:?};");
            }
            Self::Series(children) => {
                out.push('S');
                for child in children {
                    child.push_key(out);
                }
                out.push('s');
            }
            Self::Parallel(children) => {
                out.push('P');
                for child in children {
                    child.push_key(out);
                }
                out.push('p');
            }
        }
    }
}

/// Build a series or parallel node, flattening identical nested nodes.
#[must_use]
pub fn combine<L: Clone + Ord + core::fmt::Debug>(
    left: SpTree<L>,
    right: SpTree<L>,
    series: bool,
) -> SpTree<L> {
    let mut children = Vec::new();
    push_combined(&mut children, left, series);
    push_combined(&mut children, right, series);
    children.sort_by_cached_key(|node| node.canonical_key());
    if series {
        SpTree::Series(children)
    } else {
        SpTree::Parallel(children)
    }
}

fn push_combined<L: Clone + Ord + core::fmt::Debug>(
    out: &mut Vec<SpTree<L>>,
    node: SpTree<L>,
    series: bool,
) {
    match (series, node) {
        (true, SpTree::Series(children)) | (false, SpTree::Parallel(children)) => {
            out.extend(children);
        }
        (_, node) => out.push(node),
    }
}

/// All distinct canonical series-parallel shapes with `leaves` leaf positions
/// labelled `0..leaves-1`.
///
/// The leaf order inside a shape is fixed; callers assign actual signals to
/// leaf positions. The returned vector is ordered deterministically.
#[must_use]
pub fn shapes(leaves: usize) -> Vec<SpTree<u8>> {
    if leaves == 0 {
        return Vec::new();
    }
    if leaves == 1 {
        return alloc::vec![SpTree::Leaf(0)];
    }
    let mut result = Vec::new();
    let mut keys = alloc::collections::BTreeSet::new();
    for left_count in 1..=leaves / 2 {
        let right_count = leaves - left_count;
        for left in shapes(left_count) {
            for right in shapes(right_count) {
                let right = shift_leaves(&right, left_count as u8);
                for series in [true, false] {
                    let node = combine(left.clone(), right.clone(), series).canonical();
                    let key = node.canonical_key();
                    if keys.insert(key) {
                        result.push(node);
                    }
                }
            }
        }
    }
    result
}

fn shift_leaves(shape: &SpTree<u8>, offset: u8) -> SpTree<u8> {
    match shape {
        SpTree::Leaf(leaf) => SpTree::Leaf(leaf + offset),
        SpTree::Series(children) => SpTree::Series(
            children
                .iter()
                .map(|child| shift_leaves(child, offset))
                .collect(),
        ),
        SpTree::Parallel(children) => SpTree::Parallel(
            children
                .iter()
                .map(|child| shift_leaves(child, offset))
                .collect(),
        ),
    }
}

/// Post-order instruction for fast evaluation of a shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insn {
    /// Push the value of the leaf position with this index.
    Leaf(u8),
    /// Pop two values and push their bitwise AND.
    And,
    /// Pop two values and push their bitwise OR.
    Or,
}

/// Compile a shape into a flat post-order program.
#[must_use]
pub fn compile_shape(shape: &SpTree<u8>) -> Vec<Insn> {
    let mut program = Vec::new();
    fn emit(shape: &SpTree<u8>, program: &mut Vec<Insn>) {
        match shape {
            SpTree::Leaf(leaf) => program.push(Insn::Leaf(*leaf)),
            SpTree::Series(children) => {
                for child in children {
                    emit(child, program);
                }
                for _ in 1..children.len() {
                    program.push(Insn::And);
                }
            }
            SpTree::Parallel(children) => {
                for child in children {
                    emit(child, program);
                }
                for _ in 1..children.len() {
                    program.push(Insn::Or);
                }
            }
        }
    }
    emit(shape, &mut program);
    program
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_swaps_series_and_parallel() {
        // (a + b) * c  ->  (a * b) + c
        let tree = SpTree::Series(alloc::vec![
            SpTree::Parallel(alloc::vec![SpTree::Leaf(1), SpTree::Leaf(2)]),
            SpTree::Leaf(3),
        ]);
        let dual = tree.dual();
        assert_eq!(dual.leaf_count(), 3);
        match dual {
            SpTree::Parallel(children) => {
                assert_eq!(children.len(), 2);
                assert!(matches!(children[0], SpTree::Series(_)));
            }
            other => panic!("unexpected dual {other:?}"),
        }
    }

    #[test]
    fn one_leaf_shapes() {
        assert_eq!(shapes(1), alloc::vec![SpTree::Leaf(0)]);
    }

    #[test]
    fn shape_counts() {
        assert_eq!(shapes(2).len(), 2);
        assert_eq!(shapes(3).len(), 4);
        // Shapes with 4 leaves are the series/parallel forms with depth <= 3.
        assert!(shapes(4).len() >= 10, "{}", shapes(4).len());
    }

    #[test]
    fn shape_leaf_positions_are_complete() {
        for leaf_count in 1..=4 {
            for shape in shapes(leaf_count) {
                let mut leaves = Vec::new();
                shape.collect_leaves(&mut leaves);
                let mut sorted: Vec<u8> = leaves.iter().map(|leaf| **leaf).collect();
                sorted.sort_unstable();
                assert_eq!(sorted, (0..leaf_count as u8).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn compiled_program_evaluates_like_the_tree() {
        let shape = SpTree::Series(alloc::vec![
            SpTree::Parallel(alloc::vec![SpTree::Leaf(0), SpTree::Leaf(1)]),
            SpTree::Leaf(2),
        ]);
        let program = compile_shape(&shape);
        let values = [0b1100u64, 0b1010, 0b1111];
        let mut stack: Vec<u64> = Vec::new();
        for insn in program {
            match insn {
                Insn::Leaf(index) => stack.push(values[index as usize]),
                Insn::And => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left & right);
                }
                Insn::Or => {
                    let right = stack.pop().unwrap();
                    let left = stack.pop().unwrap();
                    stack.push(left | right);
                }
            }
        }
        assert_eq!(stack, alloc::vec![0b1110]);
    }
}
