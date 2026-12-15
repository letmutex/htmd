use html5ever::serialize::{HtmlSerializer, SerializeOpts, Serializer, TraversalScope};
use html5ever::{Attribute, QualName, local_name, ns};

use crate::dom::{DomNode, SyntheticTextElement};
use crate::util::text::concat_strings;

use super::{Node, NodeInner, depth::Edge};

impl Node<'_> {
    pub(crate) fn serialize_html(
        &self,
        traversal_scope: TraversalScope,
    ) -> std::io::Result<String> {
        if self.depth.is_limited() {
            return self.serialize_limited(traversal_scope);
        }
        match &self.inner {
            #[cfg(feature = "ego-tree")]
            NodeInner::Ego(node) => DomNode::serialize_html(*node, traversal_scope),
            #[cfg(feature = "rcdom")]
            NodeInner::Rc(node) => DomNode::serialize_html(node.as_rc(), traversal_scope),
            NodeInner::SyntheticElement(synth) => serialize_synthetic(synth, traversal_scope),
            NodeInner::SyntheticText(synth) => serialize_text_str(synth.text),
        }
    }

    pub(crate) fn serialize_opening_tag(&self) -> std::io::Result<Option<String>> {
        let Some(name) = self.qual_name() else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        let mut serializer = HtmlSerializer::new(&mut bytes, SerializeOpts::default());
        write_start_elem(&mut serializer, name, self.attrs().as_slice())?;
        String::from_utf8(bytes)
            .map(Some)
            .map_err(std::io::Error::other)
    }

    pub(crate) fn serialize_closing_tag(&self) -> Option<String> {
        let name = self.qual_name()?;
        if is_void_html_element(name) {
            return Some(String::new());
        }
        Some(concat_strings!("</", &name.local, ">"))
    }

    fn serialize_limited(&self, traversal_scope: TraversalScope) -> std::io::Result<String> {
        let children_only = matches!(traversal_scope, TraversalScope::ChildrenOnly(_));
        let mut bytes = Vec::new();
        let mut serializer = HtmlSerializer::new(&mut bytes, SerializeOpts::default());
        for edge in self.edges() {
            match edge {
                Edge::Open(node) if !children_only || node != *self => {
                    node.write_open(&mut serializer)?;
                }
                Edge::Close(node) if !children_only || node != *self => {
                    if let Some(name) = node.qual_name() {
                        serializer.end_elem(name.clone())?;
                    }
                }
                _ => {}
            }
        }
        String::from_utf8(bytes).map_err(std::io::Error::other)
    }

    fn write_open(&self, serializer: &mut impl Serializer) -> std::io::Result<()> {
        match &self.inner {
            #[cfg(feature = "ego-tree")]
            NodeInner::Ego(node) => match node.value() {
                super::EgoNodeData::Element(elem) => {
                    write_start_elem(serializer, &elem.name, &elem.attrs)
                }
                super::EgoNodeData::Text(contents) => serializer.write_text(contents),
                super::EgoNodeData::Comment(contents) => serializer.write_comment(contents),
                super::EgoNodeData::Doctype { name } => serializer.write_doctype(name),
                super::EgoNodeData::ProcessingInstruction { target, contents } => {
                    serializer.write_processing_instruction(target, contents)
                }
                super::EgoNodeData::Document | super::EgoNodeData::DocumentFragment => Ok(()),
            },
            #[cfg(feature = "rcdom")]
            NodeInner::Rc(node) => match &node.as_rc().data {
                markup5ever_rcdom::NodeData::Element { name, attrs, .. } => {
                    write_start_elem(serializer, name, &attrs.borrow())
                }
                markup5ever_rcdom::NodeData::Text { contents } => {
                    serializer.write_text(&contents.borrow())
                }
                markup5ever_rcdom::NodeData::Comment { contents } => {
                    serializer.write_comment(contents)
                }
                markup5ever_rcdom::NodeData::Doctype { name, .. } => serializer.write_doctype(name),
                markup5ever_rcdom::NodeData::ProcessingInstruction { target, contents } => {
                    serializer.write_processing_instruction(target, contents)
                }
                markup5ever_rcdom::NodeData::Document => Ok(()),
            },
            NodeInner::SyntheticElement(synth) => {
                write_start_elem(serializer, synth.qual_name, synth.attrs)
            }
            NodeInner::SyntheticText(synth) => serializer.write_text(synth.text),
        }
    }
}

fn write_start_elem(
    serializer: &mut impl Serializer,
    name: &QualName,
    attrs: &[Attribute],
) -> std::io::Result<()> {
    serializer.start_elem(
        name.clone(),
        attrs.iter().map(|attr| (&attr.name, &attr.value[..])),
    )
}

fn is_void_html_element(name: &QualName) -> bool {
    name.ns == ns!(html)
        && matches!(
            name.local,
            local_name!("area")
                | local_name!("base")
                | local_name!("basefont")
                | local_name!("bgsound")
                | local_name!("br")
                | local_name!("col")
                | local_name!("embed")
                | local_name!("frame")
                | local_name!("hr")
                | local_name!("img")
                | local_name!("input")
                | local_name!("keygen")
                | local_name!("link")
                | local_name!("meta")
                | local_name!("param")
                | local_name!("source")
                | local_name!("track")
                | local_name!("wbr")
        )
}

fn serialize_synthetic(
    synth: &SyntheticTextElement<'_>,
    traversal_scope: TraversalScope,
) -> std::io::Result<String> {
    use html5ever::serialize::{HtmlSerializer, SerializeOpts, Serializer};
    use std::io::Write;

    let include_node = matches!(traversal_scope, TraversalScope::IncludeNode);
    let mut bytes = Vec::new();
    let opts = SerializeOpts {
        traversal_scope,
        ..Default::default()
    };
    let mut serializer = HtmlSerializer::new(&mut bytes, opts);
    if include_node {
        write_start_elem(&mut serializer, synth.qual_name, synth.attrs)?;
    }
    serializer.write_text(synth.text)?;
    if include_node {
        serializer.end_elem(synth.qual_name.clone())?;
    }
    serializer.writer.flush()?;
    String::from_utf8(bytes).map_err(std::io::Error::other)
}

fn serialize_text_str(text: &str) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    html5ever::serialize::serialize(
        &mut bytes,
        &TextSerializable(text),
        html5ever::serialize::SerializeOpts {
            traversal_scope: TraversalScope::IncludeNode,
            ..Default::default()
        },
    )?;
    String::from_utf8(bytes).map_err(std::io::Error::other)
}

struct TextSerializable<'a>(&'a str);

impl html5ever::serialize::Serialize for TextSerializable<'_> {
    fn serialize<S: html5ever::serialize::Serializer>(
        &self,
        serializer: &mut S,
        _traversal_scope: TraversalScope,
    ) -> std::io::Result<()> {
        serializer.write_text(self.0)
    }
}
