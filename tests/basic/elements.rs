use pretty_assertions::assert_eq;

use htmd::{
    HtmlToMarkdown,
    options::{BrStyle, BulletListMarker, HeadingStyle, HrStyle, Options},
};
use pulldown_cmark::Options as CommonMarkOptions;

use crate::common::{convert_pure, render_markdown};

#[test]
fn image_title_stays_outside_an_angle_bracket_destination() {
    let markdown = htmd::convert(
        r#"<img src="https://example.com/image name.png" alt="diagram" title="A title">"#,
    )
    .unwrap();

    assert_eq!(
        r#"![diagram](<https://example.com/image name.png> "A title")"#,
        markdown
    );
}

/// Step 1 of the headings approach in `translation_approach.md`: an inline
/// context holds no block, so pure mode writes only a heading's content there.
/// Faithful mode writes a raw HTML inline instead; see `tests/context/`.
#[test]
fn pure_heading_in_an_inline_context() {
    assert_eq!("*b*", convert_pure("<em><h2>b</h2></em>").unwrap());
    assert_eq!(
        "[b](u)",
        convert_pure(r#"<a href="u"><h2>b</h2></a>"#).unwrap()
    );
    assert_eq!(
        "| b |\n| - |",
        convert_pure("<table><thead><tr><th><h2>b</h2></th></tr></thead></table>").unwrap()
    );
    // The content is trimmed as it is in a block context. Its `#` run is
    // escaped by the enclosing heading, the only one spelled as ATX.
    assert_eq!(
        r"# a \#",
        convert_pure("<h1><div><h2> a # </h2></div></h1>").unwrap()
    );
}

/// An ATX heading ends with its line, so what follows a `<br>` would land in a
/// paragraph of its own.
#[test]
fn atx_heading_joins_its_lines() {
    for br_style in [BrStyle::TwoSpaces, BrStyle::Backslash] {
        let converter = HtmlToMarkdown::builder()
            .options(Options {
                br_style,
                ..Default::default()
            })
            .build();
        for (html, expected) in [
            ("<h1>a<br>b</h1>", "# a b"),
            ("<h2>a <br> b<br><br>c</h2>", "## a b c"),
            ("<h3><em>a<br>b</em></h3>", "### *a b*"),
            // The backslash is text here, whatever the style of the break.
            (r"<h1>a\<br>b</h1>", r"# a\\ b"),
            // A block keeps the lines which make it one.
            ("<h1>a<hr>b</h1>", "# a\n\n* * *\n\nb"),
            ("<h1><pre><code>a\nb</code></pre></h1>", "# ```\na\nb\n```"),
            ("<h1><ul><li>a</li><li>b</li></ul></h1>", "# *   a\n*   b"),
        ] {
            assert_eq!(expected, converter.convert(html).unwrap(), "{html}");
        }
    }
}

#[test]
fn setext_heading_keeps_its_lines() {
    for (br_style, html, expected) in [
        (BrStyle::TwoSpaces, "<h1>a<br>b</h1>", "a  \nb\n====="),
        // A line of two spaces is blank, and would end the heading.
        (
            BrStyle::TwoSpaces,
            "<h1>a<br><br>b</h1>",
            "a  \n\\\nb\n=======",
        ),
        (
            BrStyle::TwoSpaces,
            "<h2>a<br> <br><br>b</h2>",
            "a  \n\\\n\\\nb\n---------",
        ),
        (
            BrStyle::Backslash,
            "<h1>a<br><br>b</h1>",
            "a\\\n\\\nb\n======",
        ),
        // The blank lines around a block still end it.
        (BrStyle::TwoSpaces, "<h1>a<hr>b</h1>", "# a\n\n* * *\n\nb"),
    ] {
        let converter = HtmlToMarkdown::builder()
            .options(Options {
                heading_style: HeadingStyle::Setex,
                br_style,
                ..Default::default()
            })
            .build();
        let markdown = converter.convert(html).unwrap();
        assert_eq!(expected, markdown, "{html}");
    }
}

#[test]
fn nested_divs() {
    let html = r#"
    <div>
        <div>
            <div>Hi</div>
        </div>
        <div></div>
        <div>there</div>
    </div>
    "#;
    assert_eq!("Hi\n\nthere", htmd::convert(html).unwrap());
}

#[test]
fn misnested_formatting_does_not_duplicate_or_lose_text() {
    let markdown = htmd::convert("<p><b>one<i>two</b>three</i>four").unwrap();

    assert_eq!("**one*two****three*four", markdown);
}

/// Pretty-printed HTML indents the text after a `<br>`. That text starts a
/// line, so a marker in it must be escaped just as at the start of a block.
#[test]
fn pure_marker_after_br_stays_text() {
    let html = "<p>Steps:<br>\n    1. Open<br>\n    - Close<br>\n    # Done</p>";
    let markdown = convert_pure(html).unwrap();

    assert_eq!("Steps:  \n1\\. Open  \n\\- Close  \n\\# Done", markdown);
    assert_eq!(
        "<p>Steps:<br />\n1. Open<br />\n- Close<br />\n# Done</p>\n",
        render_markdown(&markdown, CommonMarkOptions::empty())
    );
}

/// The space opening a `<span>` may end up opening the line, and a marker may be
/// [indented](https://spec.commonmark.org/0.31.2/#atx-headings).
#[test]
fn pure_marker_behind_the_leading_space_of_a_span_stays_text() {
    for (text, expected) in [
        ("# Notes", r" \# Notes"),
        ("1. Open", r" 1\. Open"),
        ("- Close", r" \- Close"),
        ("> Quote", r" \> Quote"),
    ] {
        let markdown = convert_pure(&format!("<p><span> {text}</span></p>")).unwrap();

        assert_eq!(expected, markdown);
        assert_eq!(
            format!("<p>{}</p>\n", text.replace('>', "&gt;")),
            render_markdown(&markdown, CommonMarkOptions::empty())
        );
    }
}

/// Indenting a nested block trimmed the trailing spaces of every line, which
/// turned the two-space hard break written for a `<br>` into a soft break.
#[test]
fn pure_br_in_list_item_stays_a_hard_break() {
    let markdown = convert_pure("<ul><li>a<br>b</li></ul>").unwrap();

    assert_eq!("*   a  \n    b", markdown);
    assert_eq!(
        "<ul>\n<li>a<br />\nb</li>\n</ul>\n",
        render_markdown(&markdown, CommonMarkOptions::empty())
    );

    let markdown =
        convert_pure("<ol><li><ul><li>a<br>b<br>c</li><li>d</li></ul></li></ol>").unwrap();

    assert_eq!("1.  *   a  \n        b  \n        c\n    *   d", markdown);
}

/// An empty item nested in a list item is a marker alone on its line; the
/// spaces after it are padding, not a hard break.
#[test]
fn pure_empty_nested_list_item_keeps_trimmed_marker() {
    let markdown = convert_pure("<ul><li><ol><li></li><li>b</li></ol></li></ul>").unwrap();

    assert_eq!("*   1.\n    2.  b", markdown);
}

/// `* * * *` is a thematic break, which ends the list, rather than an item
/// holding one.
#[test]
fn pure_hr_at_the_start_of_a_list_item() {
    let html = "<ul><li><hr><p>a</p></li><li>b</li></ul>";
    for (bullet_list_marker, hr_style, expected) in [
        (
            BulletListMarker::Asterisk,
            HrStyle::Asterisks,
            "*   - - -\n\n    a\n\n*   b",
        ),
        (
            BulletListMarker::Dash,
            HrStyle::Dashes,
            "-   * * *\n\n    a\n\n-   b",
        ),
        (
            BulletListMarker::Dash,
            HrStyle::Asterisks,
            "-   * * *\n\n    a\n\n-   b",
        ),
        (
            BulletListMarker::Asterisk,
            HrStyle::Underscores,
            "*   _ _ _\n\n    a\n\n*   b",
        ),
    ] {
        let markdown = HtmlToMarkdown::builder()
            .options(Options {
                bullet_list_marker,
                hr_style,
                ..Default::default()
            })
            .build()
            .convert(html)
            .unwrap();
        assert_eq!(expected, markdown);
        assert_eq!(
            "<ul>\n<li>\n<hr />\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n",
            render_markdown(&markdown, CommonMarkOptions::empty())
        );
    }

    assert_eq!(
        "*   *   - - -",
        convert_pure("<ul><li><ul><li><hr></li></ul></li></ul>").unwrap()
    );
}
