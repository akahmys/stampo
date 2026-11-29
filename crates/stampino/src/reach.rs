//! Where each step of a graph's field can matter (ARCHITECTURE.md §5.4, ADR-0020): its
//! reach, a box outside which its value is at least the widened band, so that a point
//! outside it leaves the step out; a union's parts, nested unions opened into one list,
//! found by a tree of their reaches; and the walk down from a step that keeps the steps
//! whose reach holds a point.
//!
//! A shape's reach is its box grown by the band, as the grids rasterize it; a union's and
//! a round union's the box holding its parts', none where one has none; an intersection's,
//! a round one's and a TPMS's body and sheet the boxes' meet, the larger being at least
//! each; a difference's, round or not, its first operand's; a shell's its solid's, the
//! wall being the solid's value outside it. A value left out is +∞: the smaller and the
//! larger, a blend beyond its radius and a shell's wall keep a value at least the band no
//! smaller than the band, and leave one below it as it was.

use std::collections::{BTreeMap, BTreeSet};

use stampino_param::BlendOperation;

use crate::raster::Bounds;
use crate::scalar::{Dual, Scalar};

/// A step, as its reach is found from its parts', by their places among the steps.
pub(crate) enum Kind<'a> {
    /// A shape, with its box grown by the band; none for a TPMS's sheet, which the body's
    /// box holds.
    Shape(Option<Bounds>),
    /// The smaller of the parts.
    Union(&'a [usize]),
    /// The larger of the first and the negation of the second.
    Difference([usize; 2]),
    /// The larger of the two.
    Larger([usize; 2]),
    /// The two blended.
    Blend(BlendOperation, [usize; 2]),
    /// A shell of the solid.
    Shell(usize),
    /// An offset of the solid by a signed distance.
    Offset(usize, f64),
}

/// A union whose parts, opened, number at least this many has a tree of their reaches.
const TREE_PARTS: usize = 8;

/// A tree's leaf holds at most this many parts.
const LEAF_PARTS: usize = 4;

/// The most parts all unions together are opened into, by the number of steps: a part
/// reached by many paths through nested unions is taken once in each union opened, so
/// that the lists, past this, would grow faster than the steps. A union whose opening
/// would pass it keeps its parts as they are.
const OPENED_PER_STEP: usize = 4;

/// Each step's reach, and a tree for each union that a step other than a union takes.
pub(crate) struct Reaches {
    /// Each step's reach; none where it has none, everywhere.
    reach: Vec<Option<Bounds>>,
    /// The step a value left out is decided by, a shape, a blend or a shell: its own, or
    /// its first part's.
    first: Vec<usize>,
    /// The trees, by the union's place.
    trees: BTreeMap<usize, Tree>,
}

impl Reaches {
    /// The reaches of `kinds`, each step after its parts.
    pub(crate) fn new(kinds: &[Kind<'_>]) -> Self {
        let mut reach: Vec<Option<Bounds>> = Vec::with_capacity(kinds.len());
        let mut first: Vec<usize> = Vec::with_capacity(kinds.len());
        for (k, kind) in kinds.iter().enumerate() {
            let reach_at = |i: &usize| reach.get(*i).copied().flatten();
            let first_of = |i: Option<&usize>| i.and_then(|i| first.get(*i).copied()).unwrap_or(k);
            let (r, f) = match kind {
                Kind::Shape(bounds) => (*bounds, k),
                Kind::Union(parts) => {
                    let all = parts.iter().map(reach_at).collect::<Option<Vec<_>>>();
                    (all.and_then(|b| b.into_iter().reduce(Bounds::hull)), first_of(parts.first()))
                }
                Kind::Difference([a, _]) => (reach_at(a), first_of(Some(a))),
                Kind::Larger([a, b]) => (meet(reach_at(a), reach_at(b)), first_of(Some(a))),
                Kind::Blend(operation, [a, b]) => {
                    let r = match operation {
                        BlendOperation::Union => {
                            reach_at(a).zip(reach_at(b)).map(|(a, b)| a.hull(b))
                        }
                        BlendOperation::Difference => reach_at(a),
                        BlendOperation::Intersection => meet(reach_at(a), reach_at(b)),
                    };
                    (r, k)
                }
                Kind::Shell(solid) => (reach_at(solid), k),
                Kind::Offset(solid, distance) => {
                    (reach_at(solid).map(|b| b.grown(distance.max(0.0))), k)
                }
            };
            reach.push(r);
            first.push(f);
        }
        let trees = trees(kinds, &reach);
        Self { reach, first, trees }
    }

    /// Whether the step at `k` can matter at `p`: `p` lies in its reach, or it has none.
    pub(crate) fn holds(&self, k: usize, p: [f64; 3]) -> bool {
        self.reach.get(k).copied().flatten().is_none_or(|b| b.holds(p))
    }

    /// The step deciding the step at `k` where it is left out.
    pub(crate) fn first(&self, k: usize) -> usize {
        self.first.get(k).copied().unwrap_or(k)
    }

    /// Appends an offset step on top of `solid` by `distance`, extending the reaches in place.
    pub(crate) fn push_offset(&mut self, solid: usize, distance: f64) {
        let k = self.reach.len();
        let r = self.reach.get(solid).copied().flatten().map(|b| b.grown(distance.max(0.0)));
        self.reach.push(r);
        self.first.push(k);
    }

    /// The tree of the union at `k`, if it has one.
    pub(crate) fn tree(&self, k: usize) -> Option<&Tree> {
        self.trees.get(&k)
    }
}

/// The box both hold, empty where they do not meet; one where the other is none.
fn meet(a: Option<Bounds>, b: Option<Bounds>) -> Option<Bounds> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.meet(b)),
        (a, None) => a,
        (None, b) => b,
    }
}

/// A tree for each union that a step other than a union takes, or no step, whose parts,
/// nested unions opened, are many or not its own.
fn trees(kinds: &[Kind<'_>], reach: &[Option<Bounds>]) -> BTreeMap<usize, Tree> {
    let (mut in_union, mut elsewhere) = (vec![false; kinds.len()], vec![false; kinds.len()]);
    for kind in kinds {
        let (parts, by_union): (&[usize], bool) = match kind {
            Kind::Shape(_) => (&[], false),
            Kind::Union(parts) => (parts, true),
            Kind::Difference(two) | Kind::Larger(two) | Kind::Blend(_, two) => (two, false),
            Kind::Shell(solid) | Kind::Offset(solid, _) => (std::slice::from_ref(solid), false),
        };
        let marks = if by_union { &mut in_union } else { &mut elsewhere };
        for k in parts {
            if let Some(m) = marks.get_mut(*k) {
                *m = true;
            }
        }
    }
    let mut budget = OPENED_PER_STEP.saturating_mul(kinds.len());
    let mut trees = BTreeMap::new();
    for (k, kind) in kinds.iter().enumerate() {
        let Kind::Union(parts) = kind else { continue };
        let taken = !in_union.get(k).copied().unwrap_or(false) || elsewhere.get(k) == Some(&true);
        if !taken {
            continue;
        }
        let flat = opened(kinds, parts, &mut budget);
        if flat.len() >= TREE_PARTS || flat.as_slice() != *parts {
            trees.insert(k, Tree::new(flat, reach));
        }
    }
    trees
}

/// `parts`, each union among them opened into its own, depth first and in their order, each
/// part once: a part taken again joins nothing new, the smaller of a value and itself. The
/// parts as they are where opening them would pass `budget`, which is taken down by those
/// opened.
fn opened(kinds: &[Kind<'_>], parts: &[usize], budget: &mut usize) -> Vec<usize> {
    let (mut flat, mut seen) = (Vec::new(), BTreeSet::new());
    let mut stack: Vec<usize> = parts.iter().rev().copied().collect();
    let mut spent = stack.len();
    while let Some(k) = stack.pop() {
        if !seen.insert(k) {
            continue;
        }
        match kinds.get(k) {
            Some(Kind::Union(inner)) => {
                stack.extend(inner.iter().rev());
                spent = spent.saturating_add(inner.len());
            }
            _ => flat.push(k),
        }
        if spent > *budget {
            return parts.to_vec();
        }
    }
    *budget -= spent;
    flat
}

/// A box tree of a union's parts' reaches: each node holds its children's boxes, split at
/// the middle of the parts along its longest side, or at most [`LEAF_PARTS`] parts.
pub(crate) struct Tree {
    /// Each node's box, and its two children or its parts' range in `items`.
    nodes: Vec<(Bounds, Node)>,
    /// The parts with a reach, by their position in `parts`, with it.
    items: Vec<(usize, Bounds)>,
    /// The positions of the parts with none, which every point takes.
    always: Vec<usize>,
    /// The union's parts, nested unions opened, in their order.
    parts: Vec<usize>,
}

/// A tree node's contents.
#[derive(Clone, Copy)]
enum Node {
    /// Its two children.
    Split(usize, usize),
    /// Its parts, a range of `items`.
    Items(usize, usize),
}

impl Tree {
    /// The tree of `parts`, by their reaches in `reach`; built with a stack, so that no
    /// depth of the tree is recursion's.
    fn new(parts: Vec<usize>, reach: &[Option<Bounds>]) -> Self {
        let (mut items, mut always) = (Vec::new(), Vec::new());
        for (i, k) in parts.iter().enumerate() {
            match reach.get(*k).copied().flatten() {
                Some(b) => items.push((i, b)),
                None => always.push(i),
            }
        }
        let mut nodes = Vec::new();
        let empty = Bounds { lo: [0.0; 3], hi: [0.0; 3] };
        if !items.is_empty() {
            nodes.push((empty, Node::Items(0, items.len())));
        }
        let mut stack = vec![(0, 0, items.len())];
        while let Some((at, start, end)) = stack.pop() {
            let Some(these) = items.get_mut(start..end) else { continue };
            let Some(b) = these.iter().map(|e| e.1).reduce(Bounds::hull) else { continue };
            let node = if end - start <= LEAF_PARTS {
                Node::Items(start, end)
            } else {
                let side = |a: usize| b.hi[a] - b.lo[a];
                let axis = [1, 2].into_iter().fold(0, |m, a| if side(a) > side(m) { a } else { m });
                let centre = |e: &(usize, Bounds)| e.1.lo[axis] + e.1.hi[axis];
                these.sort_by(|x, y| centre(x).total_cmp(&centre(y)).then(x.0.cmp(&y.0)));
                let (mid, left) = (start + (end - start) / 2, nodes.len());
                nodes.extend([(empty, Node::Items(0, 0)), (empty, Node::Items(0, 0))]);
                stack.extend([(left + 1, mid, end), (left, start, mid)]);
                Node::Split(left, left + 1)
            };
            if let Some(slot) = nodes.get_mut(at) {
                *slot = (b, node);
            }
        }
        Self { nodes, items, always, parts }
    }

    /// The union's parts, nested unions opened, in their order.
    pub(crate) fn parts(&self) -> &[usize] {
        &self.parts
    }

    /// Gives `found` the position in [`Tree::parts`] of each part whose reach holds `p`, or
    /// that has none, `stack` the walk's.
    pub(crate) fn query(&self, p: [f64; 3], stack: &mut Vec<usize>, mut found: impl FnMut(usize)) {
        self.always.iter().for_each(|i| found(*i));
        stack.clear();
        if !self.nodes.is_empty() {
            stack.push(0);
        }
        while let Some(n) = stack.pop() {
            let Some((b, node)) = self.nodes.get(n) else { continue };
            if !b.holds(p) {
                continue;
            }
            match *node {
                Node::Split(l, r) => stack.extend([r, l]),
                Node::Items(s, e) => {
                    for (i, b) in self.items.get(s..e).unwrap_or_default() {
                        if b.holds(p) {
                            found(*i);
                        }
                    }
                }
            }
        }
    }
}

/// The lists a walk down from a step uses, kept between points so that none is made again:
/// one is made for each thread's run of points, a leaf's.
#[derive(Default)]
pub(crate) struct Walk {
    /// Each step's mark, the walk's own where it is reached.
    stamps: Vec<u32>,
    /// This walk's mark.
    stamp: u32,
    /// The steps to visit.
    stack: Vec<usize>,
    /// The steps a visit joins.
    joined: Vec<usize>,
    /// A tree's nodes to visit.
    pub(crate) nodes: Vec<usize>,
    /// The steps kept, ascending.
    pub(crate) order: Vec<usize>,
    /// A union's parts found by its tree.
    pub(crate) contained: Vec<usize>,
    /// The values, by the type evaluated.
    f32s: Vec<(usize, (f32, usize))>,
    /// The values in `f64`.
    f64s: Vec<(usize, (f64, usize))>,
    /// The values with their gradients.
    duals: Vec<(usize, (Dual, usize))>,
}

impl Walk {
    /// Leaves in [`Walk::order`] the steps of `n` reached from `top` that `visit` keeps,
    /// each once, ascending: `visit` is given a step, a list to push the steps it joins
    /// onto and a tree's stack, and says whether it is kept.
    pub(crate) fn walk(
        &mut self,
        n: usize,
        top: usize,
        mut visit: impl FnMut(usize, &mut Vec<usize>, &mut Vec<usize>) -> bool,
    ) {
        if self.stamps.len() < n {
            self.stamps.resize(n, 0);
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.stamps.fill(0);
            self.stamp = 1;
        }
        self.order.clear();
        self.stack.clear();
        self.stack.push(top);
        while let Some(k) = self.stack.pop() {
            let Some(mark) = self.stamps.get_mut(k) else { continue };
            if *mark == self.stamp {
                continue;
            }
            *mark = self.stamp;
            self.joined.clear();
            if visit(k, &mut self.joined, &mut self.nodes) {
                self.order.push(k);
                self.stack.extend_from_slice(&self.joined);
            }
        }
        self.order.sort_unstable();
    }
}

/// A scalar whose values a [`Walk`] keeps a list of.
pub(crate) trait Held: Scalar {
    /// The walk's list of values of this type, by step, with the step deciding each.
    fn held(walk: &mut Walk) -> &mut Vec<(usize, (Self, usize))>;
}

impl Held for f32 {
    fn held(walk: &mut Walk) -> &mut Vec<(usize, (Self, usize))> {
        &mut walk.f32s
    }
}

impl Held for f64 {
    fn held(walk: &mut Walk) -> &mut Vec<(usize, (Self, usize))> {
        &mut walk.f64s
    }
}

impl Held for Dual {
    fn held(walk: &mut Walk) -> &mut Vec<(usize, (Self, usize))> {
        &mut walk.duals
    }
}
