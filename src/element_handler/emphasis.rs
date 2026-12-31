use crate::{
    element_handler::{
        Context, ContextKind, Element, HandlerResult, Handlers,
        element_util::{
            serialize_element, serialize_element_when_faithful, serialize_if_extra_attrs,
        },
    },
    options::TranslationMode,
    util::{
        node::is_inside_code,
        text::{StripWhitespace, concat_strings},
        unicode::is_unicode_punctuation,
    },
};

pub(super) fn emphasis_handler(
    handlers: &dyn Handlers,
    element: &Element,
    marker: &str,
) -> Option<HandlerResult> {
    serialize_if_extra_attrs!(handlers, element, 0);
    // Emphasis is an inline: its children begin an inline context, though text
    // inside a `<pre>` stays literal.
    let content = handlers.walk_children_content(
        element.node,
        Context {
            kind: ContextKind::Inline,
            ..element.context
        },
    );
    // Code spans and code blocks hold literal text, so markers would show there.
    if handlers.options().translation_mode == TranslationMode::Pure
        && element.context.literal
        && is_inside_code(element.node)
    {
        return Some(content.into());
    }
    // Note: this is whitespace, NOT document whitespace, per the
    // [Commonmark spec](https://spec.commonmark.org/0.31.2/#emphasis-and-strong-emphasis).
    let (content, leading_whitespace) = content.strip_leading_whitespace();
    let (content, trailing_whitespace) = content.strip_trailing_whitespace();
    // Content which is whitespace, or nothing at all, leaves nothing to
    // emphasize, and CommonMark cannot spell an emphasis empty. See the
    // "Emphasis and strong emphasis" section of `translation_approach.md`.
    serialize_element_when_faithful!(handlers, element, content.is_empty());
    // The element goes, but the whitespace it held still separates the text
    // around it. The trailing run is empty, the leading one having taken all of
    // the content.
    if content.is_empty() {
        return Some(leading_whitespace.unwrap_or("").into());
    }
    // See the "Emphasis and strong emphasis" section of
    // `translation_approach.md`.
    if handlers.options().translation_mode == TranslationMode::Faithful
        && (content.starts_with(is_unicode_punctuation)
            || content.ends_with(is_unicode_punctuation))
    {
        return Some(HandlerResult::html(serialize_element(handlers, element)));
    }

    let content = concat_strings!(
        leading_whitespace.unwrap_or(""),
        marker,
        content,
        marker,
        trailing_whitespace.unwrap_or("")
    );
    Some(content.into())
}
