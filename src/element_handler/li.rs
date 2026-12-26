use std::borrow::Cow;

use crate::{
    element_handler::{
        Context, Element, HandlerResult, Handlers,
        element_util::{list_marker_spacing, serialize_if_extra_attrs_or_inline},
    },
    options::BulletListMarker,
    util::{
        node::get_node_tag_name,
        text::{TrimDocumentWhitespace, concat_strings, indent_text_except_first_line},
    },
};

pub(super) fn list_item_handler(
    handlers: &dyn Handlers,
    element: &Element,
) -> Option<HandlerResult> {
    serialize_if_extra_attrs_or_inline!(handlers, element, 0);
    // A list item is a container block: its children begin a block context.
    let mut content = handlers.walk_children_content(element.node, Context::BLOCK);
    let start = content.len() - content.trim_start_document_whitespace().len();
    if start > 0 {
        content.drain(..start);
    }

    let ul_li = || {
        let marker = if handlers.options().bullet_list_marker == BulletListMarker::Asterisk {
            "*"
        } else {
            "-"
        };
        let content = replace_leading_thematic_break(&content, marker);
        let spacing = list_marker_spacing(handlers.options().ul_bullet_spacing.into());
        let content = indent_text_except_first_line(&content, marker.len() + spacing.len(), true);

        Some(concat_strings!("\n", marker, spacing, content).into())
    };

    let ol_li = || {
        // Marker will be added in the ol handler
        Some(concat_strings!("\n", content, "\n").into())
    };

    if let Some(parent) = element.node.parent()
        && let Some(parent_tag_name) = get_node_tag_name(&parent)
        && parent_tag_name == "ol"
    {
        ol_li()
    } else {
        ul_li()
    }
}

/// Writes a leading [thematic break](https://spec.commonmark.org/0.31.2/#thematic-breaks)
/// with another character than the list marker, as `* * * *` is no list item.
fn replace_leading_thematic_break<'a>(content: &'a str, marker: &str) -> Cow<'a, str> {
    let (same, other) = if marker == "*" {
        ("* * *", "- - -")
    } else {
        ("- - -", "* * *")
    };
    match content.strip_prefix(same) {
        Some(rest) if rest.is_empty() || rest.starts_with('\n') => {
            Cow::Owned(concat_strings!(other, rest))
        }
        _ => Cow::Borrowed(content),
    }
}
