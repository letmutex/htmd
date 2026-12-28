use htmd::{
    HtmlToMarkdown,
    options::{BrStyle, Options},
};
use pretty_assertions::assert_eq;
use pulldown_cmark::Options as CommonMarkOptions;

use crate::common::{convert_pure, render_markdown};

fn assert_translation(html: &str, markdown: &str, rendered: &str) {
    let converted = convert_pure(html).unwrap();
    assert_eq!(markdown, converted);
    assert_eq!(
        rendered,
        render_markdown(&converted, CommonMarkOptions::empty()).replace('\n', "")
    );
}

/// An ordered list must start at 1 to interrupt a paragraph.
#[test]
fn nested_ordered_list_with_another_start_follows_a_blank_line() {
    assert_translation(
        r#"<ol><li>a<ol start="4"><li>b</li><li>c</li></ol></li><li>d</li></ol>"#,
        "1.  a\n\n    4.  b\n    5.  c\n2.  d",
        r#"<ol><li><p>a</p><ol start="4"><li>b</li><li>c</li></ol></li><li><p>d</p></li></ol>"#,
    );
    assert_translation(
        "<ul><li>a<ol><li>b</li></ol></li></ul>",
        "*   a\n    1.  b",
        "<ul><li>a<ol><li>b</li></ol></li></ul>",
    );
}

/// Only a list whose first item has content can interrupt a paragraph.
#[test]
fn nested_list_with_an_empty_first_item_follows_a_blank_line() {
    assert_translation(
        "<ul><li>a<ul><li></li><li>b</li></ul></li></ul>",
        "*   a\n\n    *\n    *   b",
        "<ul><li><p>a</p><ul><li></li><li>b</li></ul></li></ul>",
    );
}

/// Without the blank line, the text continues the paragraph of the last item.
#[test]
fn text_after_a_nested_list_follows_a_blank_line() {
    assert_translation(
        "<ul><li>a<ul><li>b</li></ul>c <em>d</em></li><li>e</li></ul>",
        "*   a\n    *   b\n\n    c *d*\n*   e",
        "<ul><li><p>a</p><ul><li>b</li></ul><p>c <em>d</em></p></li><li><p>e</p></li></ul>",
    );
    assert_translation(
        "<ul><li>a<ul><li>b</li></ul><br>c</li></ul>",
        "*   a\n    *   b\n\n    c",
        "<ul><li><p>a</p><ul><li>b</li></ul><p>c</p></li></ul>",
    );
}

#[test]
fn empty_elements_after_a_nested_list() {
    assert_translation(
        "<ul><li>a<ul><li>b</li></ul><span></span></li><li>e</li></ul>",
        "*   a\n    *   b\n*   e",
        "<ul><li>a<ul><li>b</li></ul></li><li>e</li></ul>",
    );
    assert_translation(
        "<ul><li>a<ul><li>b</li></ul><ol></ol>c</li></ul>",
        "*   a\n    *   b\n\n    c",
        "<ul><li><p>a</p><ul><li>b</li></ul><p>c</p></li></ul>",
    );
}

#[test]
fn backslash_break_after_a_nested_list() {
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            br_style: BrStyle::Backslash,
            ..Options::default()
        })
        .build();
    let md = converter
        .convert("<ul><li>a<ul><li>b</li></ul><br>c</li></ul>")
        .unwrap();
    assert_eq!(
        "<ul><li><p>a</p><ul><li>b</li></ul><p><br />c</p></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );
}
