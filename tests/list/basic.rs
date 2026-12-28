use htmd::{
    HtmlToMarkdown,
    options::{BrStyle, Options},
};
use pretty_assertions::assert_eq;
use pulldown_cmark::Options as CommonMarkOptions;

use crate::common::{convert_pure, render_markdown};

/// An ordered list must start at 1 to interrupt a paragraph.
#[test]
fn nested_ordered_list_with_another_start_follows_a_blank_line() {
    let md =
        convert_pure(r#"<ol><li>a<ol start="4"><li>b</li><li>c</li></ol></li><li>d</li></ol>"#)
            .unwrap();
    assert_eq!("1.  a\n\n    4.  b\n    5.  c\n2.  d", md);
    assert_eq!(
        r#"<ol><li><p>a</p><ol start="4"><li>b</li><li>c</li></ol></li><li><p>d</p></li></ol>"#,
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );

    let md = convert_pure("<ul><li>a<ol><li>b</li></ol></li></ul>").unwrap();
    assert_eq!("*   a\n    1.  b", md);
    assert_eq!(
        "<ul><li>a<ol><li>b</li></ol></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );
}

/// Only a list whose first item has content can interrupt a paragraph.
#[test]
fn nested_list_with_an_empty_first_item_follows_a_blank_line() {
    let md = convert_pure("<ul><li>a<ul><li></li><li>b</li></ul></li></ul>").unwrap();
    assert_eq!("*   a\n\n    *\n    *   b", md);
    assert_eq!(
        "<ul><li><p>a</p><ul><li></li><li>b</li></ul></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );
}

/// Without the blank line, the text continues the paragraph of the last item.
#[test]
fn text_after_a_nested_list_follows_a_blank_line() {
    let md = convert_pure("<ul><li>a<ul><li>b</li></ul>c <em>d</em></li><li>e</li></ul>").unwrap();
    assert_eq!("*   a\n    *   b\n\n    c *d*\n*   e", md);
    assert_eq!(
        "<ul><li><p>a</p><ul><li>b</li></ul><p>c <em>d</em></p></li><li><p>e</p></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );

    let md = convert_pure("<ul><li>a<ul><li>b</li></ul><br>c</li></ul>").unwrap();
    assert_eq!("*   a\n    *   b\n\n\n    c", md);
    assert_eq!(
        "<ul><li><p>a</p><ul><li>b</li></ul><p>c</p></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );
}

#[test]
fn comments_and_whitespace_after_a_nested_list() {
    let md =
        convert_pure("<ul><li>a<ul><li>b</li></ul> \n<!-- skip -->\t</li><li>e</li></ul>").unwrap();
    assert_eq!("*   a\n    *   b\n*   e", md);

    let md = convert_pure("<ul><li>a<ul><li>b</li></ul> \n<!-- skip -->\t c</li></ul>").unwrap();
    assert_eq!("*   a\n    *   b\n\n    c", md);
}

#[test]
fn empty_elements_after_a_nested_list() {
    let md = convert_pure("<ul><li>a<ul><li>b</li></ul><span></span></li><li>e</li></ul>").unwrap();
    assert_eq!("*   a\n    *   b\n\n*   e", md);
    assert_eq!(
        "<ul><li><p>a</p><ul><li>b</li></ul></li><li><p>e</p></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
    );

    let md = convert_pure("<ul><li>a<ul><li>b</li></ul><ol></ol>c</li></ul>").unwrap();
    assert_eq!("*   a\n    *   b\n\n    c", md);
    assert_eq!(
        "<ul><li><p>a</p><ul><li>b</li></ul><p>c</p></li></ul>",
        render_markdown(&md, CommonMarkOptions::empty()).replace('\n', "")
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
