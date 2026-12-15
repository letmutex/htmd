#[cfg(feature = "rcdom")]
use std::cell::Ref;
#[cfg(feature = "rcdom")]
use std::rc::Rc;

use crate::dom::SyntheticTextElement;
#[cfg(feature = "ego-tree")]
use crate::dom::ego_tree::EgoNodeData;

use super::{Depth, Node};

pub(super) enum NodeChildrenInner<'a> {
    Empty,
    #[cfg(feature = "ego-tree")]
    Ego(ego_tree::NodeRef<'a, EgoNodeData>),
    #[cfg(feature = "rcdom")]
    Rc(Ref<'a, [Rc<markup5ever_rcdom::Node>]>),
    Synthetic(&'a SyntheticTextElement<'a>),
}

/// A borrowed view of a DOM [`Node`]'s direct children.
pub struct NodeChildren<'a> {
    pub(super) inner: NodeChildrenInner<'a>,
    pub(super) depth: Depth,
}

impl NodeChildren<'_> {
    /// The number of direct children.
    ///
    /// Traverses the child list in linear time under the default `ego-tree`
    /// backend; prefer [`iter`](Self::iter) or [`is_empty`](Self::is_empty)
    /// when iterating or checking emptiness.
    #[inline]
    pub fn len(&self) -> usize {
        self.iter().count()
    }

    /// Whether the node has no direct children.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.first().is_none()
    }

    /// The first direct child, if any.
    #[inline]
    pub fn first(&self) -> Option<Node<'_>> {
        self.iter().next()
    }

    /// The last direct child, if any.
    #[inline]
    pub fn last(&self) -> Option<Node<'_>> {
        self.iter().next_back()
    }

    /// The direct child at `index`, or `None` if out of bounds.
    ///
    /// Traverses the child list linearly under the default `ego-tree` backend;
    /// prefer [`iter`](Self::iter) for sequential access.
    #[inline]
    pub fn get(&self, index: usize) -> Option<Node<'_>> {
        self.iter().nth(index)
    }

    /// Iterate over the direct children in document order.
    #[inline]
    pub fn iter(&self) -> NodeChildrenIter<'_> {
        let inner = match &self.inner {
            NodeChildrenInner::Empty => NodeChildrenIterInner::Empty,
            #[cfg(feature = "ego-tree")]
            NodeChildrenInner::Ego(parent) => NodeChildrenIterInner::Ego(parent.children()),
            #[cfg(feature = "rcdom")]
            NodeChildrenInner::Rc(slice) => NodeChildrenIterInner::Rc(slice.iter()),
            NodeChildrenInner::Synthetic(synth) => NodeChildrenIterInner::Synthetic(Some(synth)),
        };
        NodeChildrenIter {
            inner,
            depth: self.depth,
        }
    }
}

impl<'a, 'b> IntoIterator for &'b NodeChildren<'a> {
    type Item = Node<'b>;
    type IntoIter = NodeChildrenIter<'b>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl std::fmt::Debug for NodeChildren<'_> {
    #[inline]
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

#[derive(Clone)]
enum NodeChildrenIterInner<'a> {
    Empty,
    #[cfg(feature = "ego-tree")]
    Ego(ego_tree::iter::Children<'a, EgoNodeData>),
    #[cfg(feature = "rcdom")]
    Rc(std::slice::Iter<'a, Rc<markup5ever_rcdom::Node>>),
    Synthetic(Option<&'a SyntheticTextElement<'a>>),
}

impl<'a> Iterator for NodeChildrenIterInner<'a> {
    type Item = Node<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Empty => None,
            #[cfg(feature = "ego-tree")]
            Self::Ego(iter) => iter.next().map(Node::from_ego_ref),
            #[cfg(feature = "rcdom")]
            Self::Rc(iter) => iter.next().map(Node::from_rc_borrowed),
            Self::Synthetic(synth) => synth.take().map(Node::from_synthetic_text),
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        match self {
            Self::Empty => (0, Some(0)),
            #[cfg(feature = "ego-tree")]
            Self::Ego(iter) => {
                if iter.clone().next().is_some() {
                    (1, None)
                } else {
                    (0, Some(0))
                }
            }
            #[cfg(feature = "rcdom")]
            Self::Rc(iter) => iter.size_hint(),
            Self::Synthetic(synth) => {
                let len = usize::from(synth.is_some());
                (len, Some(len))
            }
        }
    }

    #[inline]
    fn count(self) -> usize {
        match self {
            Self::Empty => 0,
            #[cfg(feature = "ego-tree")]
            Self::Ego(iter) => iter.count(),
            #[cfg(feature = "rcdom")]
            Self::Rc(iter) => iter.count(),
            Self::Synthetic(synth) => usize::from(synth.is_some()),
        }
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        match self {
            Self::Empty => None,
            #[cfg(feature = "ego-tree")]
            Self::Ego(iter) => iter.nth(n).map(Node::from_ego_ref),
            #[cfg(feature = "rcdom")]
            Self::Rc(iter) => iter.nth(n).map(Node::from_rc_borrowed),
            Self::Synthetic(synth) => {
                let s = synth.take()?;
                (n == 0).then_some(Node::from_synthetic_text(s))
            }
        }
    }
}

impl DoubleEndedIterator for NodeChildrenIterInner<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        match self {
            Self::Empty => None,
            #[cfg(feature = "ego-tree")]
            Self::Ego(iter) => iter.next_back().map(Node::from_ego_ref),
            #[cfg(feature = "rcdom")]
            Self::Rc(iter) => iter.next_back().map(Node::from_rc_borrowed),
            Self::Synthetic(synth) => synth.take().map(Node::from_synthetic_text),
        }
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        match self {
            Self::Empty => None,
            #[cfg(feature = "ego-tree")]
            Self::Ego(iter) => iter.nth_back(n).map(Node::from_ego_ref),
            #[cfg(feature = "rcdom")]
            Self::Rc(iter) => iter.nth_back(n).map(Node::from_rc_borrowed),
            Self::Synthetic(synth) => {
                let s = synth.take()?;
                (n == 0).then_some(Node::from_synthetic_text(s))
            }
        }
    }
}

/// An iterator over the direct children of a [`Node`].
#[derive(Clone)]
pub struct NodeChildrenIter<'a> {
    inner: NodeChildrenIterInner<'a>,
    depth: Depth,
}

impl<'a> Iterator for NodeChildrenIter<'a> {
    type Item = Node<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.inner.find_map(|node| node.within(self.depth))
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let (lower, upper) = self.inner.size_hint();
        (
            if self.depth.omits_child_elements() {
                0
            } else {
                lower
            },
            upper,
        )
    }

    #[inline]
    fn count(self) -> usize {
        if self.depth.omits_child_elements() {
            self.inner
                .filter(|node| self.depth.descend(node.node_type()).is_some())
                .count()
        } else {
            self.inner.count()
        }
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        if self.depth.omits_child_elements() {
            for _ in 0..n {
                self.next()?;
            }
            self.next()
        } else {
            self.inner.nth(n)?.within(self.depth)
        }
    }

    #[inline]
    fn last(mut self) -> Option<Self::Item> {
        self.next_back()
    }
}

impl DoubleEndedIterator for NodeChildrenIter<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<Self::Item> {
        self.inner
            .by_ref()
            .rev()
            .find_map(|node| node.within(self.depth))
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        if self.depth.omits_child_elements() {
            for _ in 0..n {
                self.next_back()?;
            }
            self.next_back()
        } else {
            self.inner.nth_back(n)?.within(self.depth)
        }
    }
}

impl std::iter::FusedIterator for NodeChildrenIter<'_> {}
