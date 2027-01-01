use crate::{
    element_handler::{
        Element, HandlerResult, Handlers,
        element_util::{
            list_marker_spacing, serialize_element_result, serialize_if_extra_attrs_or_inline,
        },
    },
    node::Node,
    options::{Options, TranslationMode},
    util::{
        node::get_node_tag_name,
        text::{
            TrimDocumentWhitespace, append_block, concat_strings, frame_as_block,
            indent_text_except_first_line,
        },
    },
};

pub(super) fn list_handler(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    // In faithful mode, ...
    if handlers.options().translation_mode == TranslationMode::Faithful {
        // ...a list is a CommonMark block, so it needs a block context, and
        // this element's attributes must be translatable as markdown.
        let has_start = element
            .attrs
            .first()
            .is_some_and(|attr| &attr.name.local == "start");
        serialize_if_extra_attrs_or_inline!(handlers, element, if has_start { 1 } else { 0 });

        // ...all children must be li elements.
        if !element.node.children().iter().all(|node| {
            let tag_name = get_node_tag_name(&node);
            // In addition to elements, there will be text nodes, generally
            // with whitespace; these should be ignored.
            tag_name == Some("li") || tag_name.is_none()
        }) {
            return Some(serialize_element_result(handlers, element));
        }
    }
    let parent = element.node.parent();
    let is_parent_li = parent
        .as_ref()
        .is_some_and(|p| get_node_tag_name(p) == Some("li"));

    let result = if element.tag == "ol" {
        let (content, translated) = get_ol_content(handlers, element);
        HandlerResult {
            content,
            markdown_translated: translated,
        }
    } else {
        // A list isn't a leaf or container block, so it passes on its context;
        // the list items it holds are the container blocks.
        handlers.walk_children(element.node, element.context)
    };

    if handlers.options().translation_mode == TranslationMode::Faithful
        && !result.markdown_translated
    {
        return Some(serialize_element_result(handlers, element));
    }

    let trimmed = result.content.trim_matches(|ch| ch == '\n');
    if trimmed.is_empty() {
        return None;
    }

    if is_parent_li {
        let before = if can_interrupt_paragraph(trimmed) {
            "\n"
        } else {
            "\n\n"
        };
        let after = if might_have_following_content(element.node) {
            // Without a blank line, following text can continue the last nested item's paragraph.
            "\n\n"
        } else {
            "\n"
        };
        Some(concat_strings!(before, trimmed, after).into())
    } else {
        Some(frame_as_block(trimmed).into())
    }
}

/// Whether a list may directly follow a [paragraph](https://spec.commonmark.org/0.31.2/#list-items).
fn can_interrupt_paragraph(list: &str) -> bool {
    let first_line = list.lines().next().unwrap_or_default();
    first_line.split_once(' ').is_some_and(|(marker, content)| {
        matches!(marker, "*" | "-" | "1.") && !content.trim_document_whitespace().is_empty()
    })
}

fn might_have_following_content(node: &Node<'_>) -> bool {
    let mut sibling = node.next_sibling();
    while let Some(next) = sibling {
        if next.tag_name().is_some()
            || next
                .text()
                .is_some_and(|text| !text.trim_ascii_start().is_empty())
        {
            return true;
        }
        sibling = next.next_sibling();
    }
    false
}

struct ListChildContent {
    text: String,
    is_li: bool,
}

fn get_ol_content(handlers: &dyn Handlers, element: &Element) -> (String, bool) {
    let mut buffer: Vec<ListChildContent> = Vec::new();
    let mut li_count = 0;
    let mut all_translated = true;

    let start_idx = element
        .attrs
        .iter()
        .find(|attr| &attr.name.local == "start")
        .map(|attr| attr.value.to_string().parse::<i32>().unwrap_or(1))
        // CommonMark has no negative list numbers.
        .and_then(|start| usize::try_from(start).ok())
        .unwrap_or(1);

    for child in element.node.children().iter() {
        let Some(res) = handlers.handle(&child, element.context) else {
            continue;
        };
        if !res.markdown_translated {
            all_translated = false;
        }

        if child.tag_name() == Some("li") {
            buffer.push(ListChildContent {
                text: res.content,
                is_li: true,
            });
            li_count += 1;
        } else {
            buffer.push(ListChildContent {
                text: res.content,
                is_li: false,
            });
        }
    }

    let highest_index = (start_idx + li_count).saturating_sub(1);
    let mut next_li_idx = start_idx;

    let capacity = buffer.iter().map(|content| content.text.len()).sum();
    let mut contents = String::with_capacity(capacity);
    for content in buffer {
        let rendered = if content.is_li {
            let li_idx = next_li_idx;
            next_li_idx += 1;
            add_ol_li_marker(handlers.options(), &content.text, li_idx, highest_index)
        } else {
            content.text
        };
        append_block(&mut contents, &rendered);
    }

    (contents, all_translated)
}

fn digits(num: usize) -> usize {
    if num == 0 {
        1
    } else {
        num.ilog10() as usize + 1
    }
}

fn add_ol_li_marker(
    options: &Options,
    content: &str,
    index: usize,
    highest_index: usize,
) -> String {
    let index_str = index.to_string();
    // Pad the narrower numbers so that every item's content starts in the same
    // column; where that would exceed the spacing CommonMark allows, the limit
    // wins and the alignment is lost.
    let spacing = list_marker_spacing(
        options.ol_number_spacing as usize + digits(highest_index) - index_str.len(),
    );
    let content = content.trim_start_matches('\n');
    let content = indent_text_except_first_line(content, index_str.len() + 1 + spacing.len(), true);
    concat_strings!("\n", index_str, ".", spacing, content)
}

#[cfg(test)]
mod tests {
    use crate::element_handler::list::digits;

    #[test]
    fn test_count_digits() {
        assert_eq!(1, digits(1));
        assert_eq!(1, digits(0));
        assert_eq!(2, digits(45));
        assert_eq!(3, digits(450));
    }
}
