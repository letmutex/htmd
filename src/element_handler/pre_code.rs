use html5ever::Attribute;

use crate::{
    element_handler::{
        Context, Element, HandlerResult, Handlers,
        element_util::{
            serialize_element, serialize_element_result, serialize_element_when_faithful,
            serialize_if_extra_attrs, serialize_if_extra_attrs_or_inline, serialize_when_faithful,
        },
    },
    node::{Node, NodeType},
    options::{CodeBlockFence, CodeBlockStyle, Options, TranslationMode},
    util::{
        escape::has_line_ending,
        node::{get_node_tag_name, is_inside_pre, parent_tag_name_equals},
        text::{JoinOnStringIterator, TrimDocumentWhitespace, concat_strings, frame_as_block},
    },
};

pub(super) fn pre_code_handler(
    handlers: &dyn Handlers,
    element: &Element,
) -> Option<HandlerResult> {
    if element.tag == "pre" {
        handle_pre(handlers, element)
    } else {
        handle_code(handlers, element)
    }
}

fn handle_pre(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    // A code block is a CommonMark block, so it needs a block context. In an
    // inline context this `<pre>` is a raw HTML inline instead, its content
    // walked like that of any other one.
    serialize_if_extra_attrs_or_inline!(handlers, element, 0);

    let options = handlers.options();
    let is_pure = options.translation_mode == TranslationMode::Pure;
    let child_context = Context {
        literal: true,
        ..element.context
    };

    if is_pure
        && options.bare_pre_as_code_block
        && element.context.is_block()
        && !element.context.literal
        && !is_inside_pre(element.node)
        && !has_code_block_descendant(element.node)
    {
        // Walk direct children here rather than via `walk_children` so direct
        // text nodes skip `dom_walker`'s bare-`<pre>` fence escaping while
        // unwrapped `<pre>` paths keep it intact.
        let mut content = String::new();
        for child in element.node.children().iter() {
            if let Some(text) = child.text() {
                content.push_str(&text);
            } else if let Some(result) = handlers.handle(&child, child_context) {
                content.push_str(&result.content);
            }
        }
        let language = (options.code_block_style == CodeBlockStyle::Fenced)
            .then(|| find_language_from_attrs(element.attrs))
            .flatten();
        let code_block = format_code_block(&content, language, options);
        return Some(frame_as_block(&code_block).into());
    }

    let children = element.node.children();
    let mut iter = children.iter();
    let first_code = iter.position(|child| child.tag_name() == Some("code"));
    let is_simple_code_block = first_code == Some(0) && iter.next().is_none();
    if !is_pure && !is_simple_code_block {
        return Some(serialize_element_result(handlers, element));
    }

    let content = if first_code.is_some() && !is_simple_code_block {
        render_mixed_pre(handlers, element.node, child_context)
    } else {
        let result = handlers.walk_children(element.node, child_context);
        serialize_when_faithful!(
            handlers,
            !result.markdown_translated,
            serialize_element(handlers, element)
        );
        result.content
    };

    let skip_framing = is_pure
        && options.bare_pre_as_code_block
        && element.context.literal
        && parent_tag_name_equals(element.node, &["pre"])
        && element.node.prev_sibling().is_none()
        && element.node.next_sibling().is_none();
    let content = if skip_framing {
        content
    } else {
        frame_as_block(&content)
    };
    Some(content.into())
}

/// Render direct children separately so adjacent `<code>` blocks stay distinct.
fn render_mixed_pre(handlers: &dyn Handlers, pre: &Node<'_>, context: Context) -> String {
    let fenced = handlers.options().code_block_style == CodeBlockStyle::Fenced;
    let mut output = String::new();
    let mut code_end = None;

    for child in pre.children().iter() {
        let Some(result) = handlers.handle(&child, context) else {
            continue;
        };
        let content = result.content;
        if content.is_empty() {
            continue;
        }

        // A custom code handler may have emitted ordinary text.
        let is_block = child.tag_name() == Some("code")
            && if fenced {
                content.starts_with("```") || content.starts_with("~~~")
            } else {
                content.starts_with("    ")
            };
        if is_block {
            if code_end.is_some() || fenced && needs_fence_separator(&output) {
                output.push_str("\n\n");
            }
            output.push_str(&content);
            code_end = Some(output.len());
        } else {
            // Spaces and tabs may follow a closing fence until the first line ending.
            if let Some(end) = code_end
                && let Some(next) = content.trim_start_matches([' ', '\t']).chars().next()
            {
                code_end = None;
                if fenced && !matches!(next, '\r' | '\n') {
                    output.insert_str(end, "\n\n");
                }
            }
            output.push_str(&content);
        }
    }
    output
}

/// Allow up to three spaces before a fence and keep a backslash break on its own.
fn needs_fence_separator(output: &str) -> bool {
    let line = output.rsplit('\n').next().unwrap_or_default();
    line.len() > 3 || !line.trim_matches(' ').is_empty() || output.ends_with("\\\n")
}

fn has_code_block_descendant(node: &Node<'_>) -> bool {
    let is_pre = get_node_tag_name(node) == Some("pre");
    node.children().iter().any(|child| {
        (is_pre && get_node_tag_name(&child) == Some("code")) || has_code_block_descendant(&child)
    })
}

fn handle_code(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    // In faithful mode, all children of a code tag must be text to translate
    // as markdown.
    if handlers.options().translation_mode == TranslationMode::Faithful
        && !element
            .node
            .children()
            .iter()
            .all(|node| node.node_type() == NodeType::Text)
    {
        return Some(serialize_element_result(handlers, element));
    }

    // Determine the type: inline code or a code block.
    let parent_node = element.node.parent();
    let is_code_block = parent_node
        .as_ref()
        .is_some_and(|parent| get_node_tag_name(parent) == Some("pre"));
    if is_code_block {
        handle_code_block(handlers, element, &parent_node.unwrap())
    } else {
        handle_inline_code(handlers, element)
    }
}

fn handle_code_block(
    handlers: &dyn Handlers,
    element: &Element,
    parent: &Node<'_>,
) -> Option<HandlerResult> {
    // A code block is a CommonMark block, so it needs a block context.
    serialize_element_when_faithful!(handlers, element, element.context.is_inline());
    let content = handlers.walk_children_content(
        element.node,
        Context {
            literal: true,
            ..element.context
        },
    );
    let options = handlers.options();
    let parent_class;
    let language = if options.code_block_style == CodeBlockStyle::Fenced {
        let language = match find_language_from_attrs(element.attrs) {
            Some(lang) => Some(lang),
            None => {
                parent_class = parent.attr("class");
                parent_class.as_deref().and_then(find_language_from_class)
            }
        };
        serialize_if_extra_attrs!(handlers, element, if language.is_none() { 0 } else { 1 });
        language
    } else {
        serialize_if_extra_attrs!(handlers, element, 0);
        None
    };
    Some(format_code_block(&content, language, options).into())
}

fn format_code_block(content: &str, language: Option<&str>, options: &Options) -> String {
    let content = content.strip_suffix('\n').unwrap_or(content);
    if options.code_block_style == CodeBlockStyle::Fenced {
        let fence = if options.code_block_fence == CodeBlockFence::Tildes {
            get_code_fence_marker("~", content)
        } else {
            get_code_fence_marker("`", content)
        };
        let mut result = String::from(&fence);
        if let Some(lang) = language {
            result.push_str(lang);
        }
        result.push('\n');
        result.push_str(content);
        result.push('\n');
        result.push_str(&fence);
        result
    } else {
        content
            .lines()
            .map(|line| concat_strings!("    ", line))
            .join("\n")
    }
}

fn get_code_fence_marker(symbol: &str, content: &str) -> String {
    let symbol = symbol
        .chars()
        .next()
        .expect("code fence symbol cannot be empty");
    let mut longest_run = 0;
    let mut current_run = 0;

    for ch in content.chars() {
        if ch == symbol {
            current_run += 1;
            longest_run = longest_run.max(current_run);
        } else {
            current_run = 0;
        }
    }

    symbol.to_string().repeat(3.max(longest_run + 1))
}

fn find_language_from_attrs(attrs: &[Attribute]) -> Option<&str> {
    attrs
        .iter()
        .find(|attr| &attr.name.local == "class")
        .and_then(|attr| find_language_from_class(&attr.value))
}

fn find_language_from_class(class_attr: &str) -> Option<&str> {
    class_attr.split_ascii_whitespace().find_map(|class| {
        class
            .strip_prefix("language-")
            .filter(|language| !language.is_empty())
    })
}

fn handle_inline_code(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    serialize_if_extra_attrs!(handlers, element, 0);
    // A code span holds literal text — every child is a text node here, as
    // `handle_code` checked — so the context it is read in doesn't matter.
    let content = handlers.walk_children_content(
        element.node,
        Context {
            literal: true,
            ..element.context
        },
    );
    let preserve_boundary_spaces = handlers.options().preformatted_code
        && content.starts_with(' ')
        && content.ends_with(' ')
        && !content.trim_matches(' ').is_empty();
    // Whitespace at either end of the code separates it from the text beside
    // it, so it moves outside the span, as it does for emphasis.
    let (mut leading_space, mut trailing_space) = ("", "");
    let content = if handlers.options().preformatted_code {
        handle_preformatted_code(&content)
    } else {
        if content.trim_start_document_whitespace().len() < content.len() {
            leading_space = " ";
        }
        if content.trim_end_document_whitespace().len() < content.len() {
            trailing_space = " ";
        }
        content.trim_document_whitespace().to_string()
    };
    // A code span's content is literal text, so a line ending written in one
    // stays a line ending and ends the leaf block the span sits in; no encoding
    // of it survives there. Neither has CommonMark an empty code span: the
    // backticks meant to open one close it instead, leaving them literal text
    // and the element gone. Either way it goes out as a raw HTML inline, whose
    // contents the walk collapses. See the "Code blocks and code spans" section
    // of `translation_approach.md`. The trim above can empty the content, so
    // this runs after it.
    serialize_element_when_faithful!(
        handlers,
        element,
        has_line_ending(&content) || content.is_empty()
    );
    // Pure mode has no fallback, and drops the span rather than write the bare
    // backticks CommonMark reads as literal text.
    // Whatever space it held still separates the text around it.
    if content.is_empty() {
        return (!leading_space.is_empty()).then(|| leading_space.into());
    }
    // Only pure mode reaches a line ending here, the fallback above having
    // taken faithful mode's. CommonMark reads a line ending in a code span as a
    // space, so writing that space is what the span meant anyway, and it keeps
    // the bare newline out of the heading it would truncate.
    let content = if has_line_ending(&content) {
        content.replace(['\r', '\n'], " ")
    } else {
        content
    };

    let delimiter = get_inline_code_delimiter(&content);
    let needs_padding =
        content.starts_with('`') || content.ends_with('`') || preserve_boundary_spaces;
    let padding = if needs_padding { " " } else { "" };
    Some(
        concat_strings!(
            leading_space,
            delimiter,
            padding,
            content,
            padding,
            delimiter,
            trailing_space
        )
        .into(),
    )
}

fn get_inline_code_delimiter(content: &str) -> String {
    let mut observed_run_lengths = vec![false; 2];
    let mut current_run = 0;
    let mut longest_run = 0;

    for byte in content.bytes() {
        if byte == b'`' {
            current_run += 1;
            longest_run = longest_run.max(current_run);
        } else if current_run > 0 {
            observed_run_lengths.resize(observed_run_lengths.len().max(current_run + 2), false);
            observed_run_lengths[current_run] = true;
            current_run = 0;
        }
    }
    if current_run > 0 {
        observed_run_lengths.resize(observed_run_lengths.len().max(current_run + 2), false);
        observed_run_lengths[current_run] = true;
    }

    let delimiter_len = if content.starts_with('`') || content.ends_with('`') {
        longest_run + 1
    } else {
        observed_run_lengths
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(length, observed)| (!observed).then_some(length))
            .unwrap_or(longest_run + 1)
    };

    "`".repeat(delimiter_len)
}

/// Newlines become spaces (+ an extra space if not in the middle of the code)
fn handle_preformatted_code(code: &str) -> String {
    let mut result = String::with_capacity(code.len());
    let mut is_prev_ch_new_line = false;
    let mut in_middle = false;
    for ch in code.chars() {
        if ch == '\n' {
            result.push(' ');
            is_prev_ch_new_line = true;
        } else {
            if is_prev_ch_new_line && !in_middle {
                result.push(' ');
            }
            result.push(ch);
            is_prev_ch_new_line = false;
            in_middle = true;
        }
    }
    if is_prev_ch_new_line {
        result.push(' ');
    }
    result
}
