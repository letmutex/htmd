use super::{Node, NodeInner, NodeType};
use std::io;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Depth(usize);

impl Depth {
    pub(crate) const UNLIMITED: Self = Self(usize::MAX);
    const MAX_LIMITED: usize = usize::MAX - 1;

    #[inline]
    pub(crate) fn from_limit(limit: usize) -> Self {
        Self(limit)
    }

    #[inline]
    pub(crate) fn is_limited(self) -> bool {
        self != Self::UNLIMITED
    }

    #[inline]
    pub(crate) fn omits_child_elements(self) -> bool {
        self.0 == 0
    }

    #[inline]
    pub(crate) fn descend(self, kind: NodeType) -> Option<Self> {
        if self.is_limited() && kind == NodeType::Element {
            self.0.checked_sub(1).map(Self)
        } else {
            Some(self)
        }
    }

    #[inline]
    pub(crate) fn ascend(self, kind: NodeType) -> Self {
        if self.is_limited() && kind == NodeType::Element {
            Self(self.0.saturating_add(1).min(Self::MAX_LIMITED))
        } else {
            self
        }
    }
}

// RcDom child slices borrow a RefCell. Keep an index and a shared parent
// handle so a traversal stack never needs a self-referential borrow.
enum ChildHandles<'a> {
    #[cfg(feature = "ego-tree")]
    Ego(ego_tree::iter::Children<'a, super::EgoNodeData>),
    #[cfg(feature = "rcdom")]
    Rc(super::RcNode<'a>, std::ops::Range<usize>),
    Synthetic(Option<Node<'a>>),
}

impl<'a> Iterator for ChildHandles<'a> {
    type Item = Node<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            #[cfg(feature = "ego-tree")]
            Self::Ego(children) => children.next().map(Node::from_ego_ref),
            #[cfg(feature = "rcdom")]
            Self::Rc(parent, indices) => parent
                .as_rc()
                .children
                .borrow()
                .get(indices.next()?)
                .cloned()
                .map(Node::from_rc_owned),
            Self::Synthetic(child) => child.take(),
        }
    }
}

pub(super) enum Edge<'a> {
    Open(Node<'a>),
    Close(Node<'a>),
    Exceeded,
}

#[inline]
fn has_container_edges(kind: NodeType) -> bool {
    matches!(kind, NodeType::Document | NodeType::Element)
}

impl<'a> Node<'a> {
    #[inline]
    pub(crate) fn with_depth(mut self, remaining: Depth) -> Self {
        self.depth = remaining;
        self
    }

    #[inline]
    pub(crate) fn within(self, parent: Depth) -> Option<Self> {
        if !parent.is_limited() {
            return Some(self.with_depth(Depth::UNLIMITED));
        }
        let remaining = parent.descend(self.node_type())?;
        Some(self.with_depth(remaining))
    }

    #[inline]
    pub(super) fn parent_depth(&self) -> Depth {
        self.depth.ascend(self.node_type())
    }

    fn child_handles(&self) -> ChildHandles<'a> {
        match &self.inner {
            #[cfg(feature = "ego-tree")]
            NodeInner::Ego(node) => ChildHandles::Ego(node.children()),
            #[cfg(feature = "rcdom")]
            NodeInner::Rc(node) => {
                ChildHandles::Rc(node.clone(), 0..node.as_rc().children.borrow().len())
            }
            NodeInner::SyntheticElement(synth) => {
                ChildHandles::Synthetic(Some(Node::from_synthetic_text(synth)))
            }
            NodeInner::SyntheticText(_) => ChildHandles::Synthetic(None),
        }
    }

    pub(super) fn edges(&self) -> impl Iterator<Item = Edge<'a>> + use<'a> {
        let mut stack = if has_container_edges(self.node_type()) {
            vec![(self.clone(), self.child_handles())]
        } else {
            Vec::new()
        };
        std::iter::once(Edge::Open(self.clone())).chain(std::iter::from_fn(move || {
            let (parent, children) = stack.last_mut()?;
            let Some(child) = children.next() else {
                return Some(Edge::Close(stack.pop()?.0));
            };
            let Some(child) = child.within(parent.depth) else {
                return Some(Edge::Exceeded);
            };
            if has_container_edges(child.node_type()) {
                stack.push((child.clone(), child.child_handles()));
            }
            Some(Edge::Open(child))
        }))
    }

    pub(crate) fn validate_depth(&self, limit: usize) -> io::Result<()> {
        let depth = Depth::from_limit(limit);
        if !depth.is_limited()
            || self
                .clone()
                .within(depth)
                .is_some_and(|root| !root.edges().any(|edge| matches!(edge, Edge::Exceeded)))
        {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("HTML nesting depth exceeds the configured limit of {limit}"),
        ))
    }
}
