use std::borrow::Cow;

macro_rules! concat_strings {
    ($($x:expr),*) => {{
        let mut len = 0;
        $(
            len += &$x.len();
        )*
        let mut result = String::with_capacity(len);
        $(
            result.push_str(&$x);
        )*
        result
    }};
}

pub(crate) use concat_strings;

// Per [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/Guides/Text/Whitespace),
// document white space characters only include spaces, tabs, line
// feeds, and newlines. Remove only these from the end of a line.
#[inline]
fn is_document_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' ')
}

pub(crate) trait TrimDocumentWhitespace {
    fn trim_document_whitespace(&self) -> &str;

    fn trim_start_document_whitespace(&self) -> &str;

    fn trim_end_document_whitespace(&self) -> &str;
}

impl<S> TrimDocumentWhitespace for S
where
    S: AsRef<str>,
{
    #[inline]
    fn trim_document_whitespace(&self) -> &str {
        self.as_ref().trim_matches(is_document_whitespace)
    }

    #[inline]
    fn trim_start_document_whitespace(&self) -> &str {
        self.as_ref().trim_start_matches(is_document_whitespace)
    }

    #[inline]
    fn trim_end_document_whitespace(&self) -> &str {
        self.as_ref().trim_end_matches(is_document_whitespace)
    }
}

pub(crate) trait StripWhitespace {
    /// Strip leading whitespace.
    ///
    /// A tuple of (striped_text, Option<leading_whitespace>) will be returned.
    fn strip_leading_whitespace(&self) -> (&str, Option<&str>);

    /// Strip trailing whitespace.
    ///
    /// A tuple of (striped_text, Option<trailing_whitespace>) will be returned.
    fn strip_trailing_whitespace(&self) -> (&str, Option<&str>);
}

impl<S> StripWhitespace for S
where
    S: AsRef<str>,
{
    fn strip_leading_whitespace(&self) -> (&str, Option<&str>) {
        let text = self.as_ref();
        let trimmed_text = text.trim_start();
        let stripped_len = text.len() - trimmed_text.len();
        if stripped_len == 0 {
            (text, None)
        } else {
            let start_index = stripped_len;
            (&text[start_index..], Some(&text[..start_index]))
        }
    }

    fn strip_trailing_whitespace(&self) -> (&str, Option<&str>) {
        let text = self.as_ref();
        let trimmed_text = text.trim_end();
        let stripped_len = text.len() - trimmed_text.len();
        if stripped_len == 0 {
            (text, None)
        } else {
            let end_index = trimmed_text.len();
            (&text[..end_index], Some(&text[end_index..]))
        }
    }
}

pub(crate) trait JoinOnStringIterator {
    fn join<S: AsRef<str>>(&mut self, separator: S) -> String;
}

impl<T, S> JoinOnStringIterator for T
where
    S: AsRef<str>,
    T: Iterator<Item = S>,
{
    fn join<SE: AsRef<str>>(&mut self, separator: SE) -> String {
        let Some(first) = self.next() else {
            return String::new();
        };
        let separator = separator.as_ref();
        let mut result = String::from(first.as_ref());
        for next in self {
            result.push_str(separator);
            result.push_str(next.as_ref());
        }
        result
    }
}

pub(crate) fn append_block(output: &mut String, content: &str) {
    if content.is_empty() {
        return;
    }

    let output_without_newlines = output.trim_end_matches('\n').len();
    let content_without_newlines = content.trim_start_matches('\n');
    let boundary_newlines = (output.len() - output_without_newlines)
        .max(content.len() - content_without_newlines.len())
        .min(2);

    output.truncate(output_without_newlines);
    for _ in 0..boundary_newlines {
        output.push('\n');
    }
    output.push_str(content_without_newlines);
}

/// Frames `content` as a CommonMark block: any newlines already around it are
/// dropped and a blank line is written on either side. The walk collapses a run
/// of newlines at a boundary to two, so blocks framed this way end up separated
/// by exactly one blank line however they are combined.
pub(crate) fn frame_as_block(content: &str) -> String {
    concat_strings!("\n\n", content.trim_matches('\n'), "\n\n")
}

/// Owned counterpart to [`frame_as_block`] that avoids reallocating when
/// `content` is already framed or already opens with a blank line.
pub(crate) fn frame_as_block_owned(mut content: String) -> String {
    let already_starts = content.starts_with("\n\n") && !content.starts_with("\n\n\n");
    let already_ends = content.ends_with("\n\n") && !content.ends_with("\n\n\n");
    if already_starts && already_ends && content.len() >= 4 {
        return content;
    }
    if already_starts && content.len() > 2 {
        let trimmed_end = content.trim_end_matches('\n').len();
        content.truncate(trimmed_end);
        content.push_str("\n\n");
        return content;
    }
    frame_as_block(&content)
}

/// Ends the last line of `output`, unless it is empty or already ended.
pub(crate) fn end_line(output: &mut String) {
    if !output.is_empty() && !output.ends_with('\n') {
        output.push('\n');
    }
}

pub(crate) fn compress_whitespace(input: &str) -> Cow<'_, str> {
    if input.is_empty() {
        return Cow::Borrowed(input);
    }

    let bytes = input.as_bytes();
    let mut in_whitespace = false;
    let mut needs_compression = false;

    for &b in bytes {
        if b.is_ascii_whitespace() {
            if in_whitespace || b != b' ' {
                needs_compression = true;
                break;
            }
            in_whitespace = true;
        } else {
            in_whitespace = false;
        }
    }

    if !needs_compression {
        return Cow::Borrowed(input);
    }

    let mut result = String::with_capacity(input.len());
    let mut in_whitespace = false;
    let mut non_ws_start = 0;

    for (idx, &b) in bytes.iter().enumerate() {
        if b.is_ascii_whitespace() {
            if !in_whitespace {
                if idx > non_ws_start {
                    result.push_str(&input[non_ws_start..idx]);
                }
                result.push(' ');
                in_whitespace = true;
            }
        } else if in_whitespace {
            non_ws_start = idx;
            in_whitespace = false;
        }
    }

    if !in_whitespace && non_ws_start < input.len() {
        result.push_str(&input[non_ws_start..]);
    }

    Cow::Owned(result)
}

/// Trim trailing whitespace, but keep a CommonMark
/// [hard line break](https://spec.commonmark.org/0.31.2/#hard-line-breaks):
/// two or more spaces after text, when another non-blank line follows.
fn trim_line_end_keeping_hard_break(line: &str, next_is_blank: bool) -> &str {
    let trimmed = line.trim_end_matches(is_document_whitespace);
    let trailing = &line[trimmed.len()..];
    if !next_is_blank
        && !trimmed.is_empty()
        && !is_bare_list_marker(trimmed)
        && trailing.len() >= 2
        && trailing.bytes().all(|b| b == b' ')
    {
        line
    } else {
        trimmed
    }
}

/// An empty list item's line: markers only, after any block quote prefix.
fn is_bare_list_marker(line: &str) -> bool {
    line.split_whitespace().all(|token| {
        let digits = token.trim_end_matches(['.', ')']);
        matches!(token, "*" | "-" | "+")
            || token.bytes().all(|b| b == b'>')
            || (digits.len() < token.len()
                && !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

pub(crate) fn indent_text_except_first_line(
    text: &str,
    indent: usize,
    trim_line_end: bool,
) -> String {
    if indent == 0 {
        return text.to_string();
    }
    let newline_count = text.bytes().filter(|&b| b == b'\n').count();
    let estimated_capacity = text.len() + newline_count * indent;
    let mut result = String::with_capacity(estimated_capacity);
    let mut lines = text.lines().enumerate().peekable();
    while let Some((idx, line)) = lines.next() {
        let line = if trim_line_end {
            let next_is_blank = lines
                .peek()
                .is_none_or(|(_, next)| next.trim_end_matches(is_document_whitespace).is_empty());
            trim_line_end_keeping_hard_break(line, next_is_blank)
        } else {
            line
        };
        if idx > 0 {
            result.push('\n');
        }
        if idx == 0 || line.is_empty() {
            result.push_str(line);
        } else {
            result.extend(std::iter::repeat_n(' ', indent));
            result.push_str(line);
        }
    }
    result
}

/// Trims leading and trailing newlines from a string in place.
pub(crate) fn trim_newlines(content: &mut String) {
    let end = content.trim_end_matches('\n').len();
    content.truncate(end);
    let start = content.len() - content.trim_start_matches('\n').len();
    if start > 0 {
        content.drain(..start);
    }
}
