use indoc::indoc;
use pretty_assertions::assert_eq;

fn longest_space_run(text: &str) -> usize {
    let mut longest = 0;
    let mut current = 0;

    for ch in text.chars() {
        if ch == ' ' {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }

    longest
}

#[test]
fn test_hacker_news_layout_table_does_not_turn_into_giant_padded_rows() {
    let html = include_str!("../../examples/page-to-markdown/html/Hacker News.html");

    let markdown = htmd::HtmlToMarkdown::new().convert(html).unwrap();

    assert!(
        markdown.contains("Apollo 8 astronaut William Anders ID'd in WA plane crash"),
        "expected converted output to retain visible story text"
    );
    assert!(
        markdown.lines().count() > 20,
        "expected Hacker News content to span many lines, got {} lines",
        markdown.lines().count()
    );
    assert!(
        longest_space_run(&markdown) < 200,
        "expected no pathological whitespace padding, got a run of {} spaces",
        longest_space_run(&markdown)
    );
}

#[test]
fn nested_captions_are_converted_once_per_table() {
    use htmd::{Element, HtmlToMarkdown, element_handler::Handlers};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    let depth = 6;
    let prefix = "<table><caption><math><th></th></math>".repeat(depth);
    for text in ["", "visible"] {
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let converter = HtmlToMarkdown::builder()
            .add_handler(
                vec!["caption"],
                move |handlers: &dyn Handlers, element: &Element| {
                    count.fetch_add(1, Ordering::Relaxed);
                    handlers.fallback(element)
                },
            )
            .build();

        assert_eq!(text, converter.convert(&format!("{prefix}{text}")).unwrap());
        assert_eq!(depth, calls.load(Ordering::Relaxed));
    }
}

#[test]
fn caption_with_an_empty_thead_registers_one_link_reference() {
    use htmd::{
        HtmlToMarkdown,
        options::{LinkStyle, Options},
    };

    let converter = HtmlToMarkdown::builder()
        .options(Options {
            link_style: LinkStyle::Referenced,
            ..Default::default()
        })
        .build();
    let html = "<table><caption><a href='/c'>cap</a></caption><thead></thead></table>";
    assert_eq!("[cap][1]\n\n[1]: /c", converter.convert(html).unwrap());
}

#[test]
fn rowless_table_without_captions_keeps_other_content() {
    let html = "<table><thead></thead><script>data</script></table>";
    assert_eq!("data", htmd::convert(html).unwrap());
}

#[test]
fn test_headerless_table() {
    let html = r#"
    <table>
        <tr>
            <td>Alpha</td>
            <td>Beta</td>
        </tr>
        <tr>
            <td>Gamma</td>
            <td>Delta</td>
        </tr>
    </table>
    "#;

    let expected = "Alpha\n\nBeta\n\nGamma\n\nDelta";
    let markdown = htmd::HtmlToMarkdown::new().convert(html).unwrap();

    assert_eq!(expected, markdown);
}

#[test]
fn test_headered_with_inner_headerless() {
    let html = r#"
    <table>
        <thead>
            <tr>
                <th>Section</th>
                <th>Details</th>
            </tr>
        </thead>
        <tbody>
            <tr>
                <td>Alpha</td>
                <td>
                    <table>
                        <tr>
                            <td>One</td>
                            <td>Two</td>
                        </tr>
                    </table>
                </td>
            </tr>
        </tbody>
    </table>
    "#;

    let expected = indoc!(
        r#"
        | Section | Details  |
        | ------- | -------- |
        | Alpha   | One  Two |
        "#
    )
    .trim();
    let markdown = htmd::HtmlToMarkdown::new().convert(html).unwrap();

    assert_eq!(expected, markdown);
}

#[test]
fn test_headerless_with_inner_headered() {
    let html = r#"
    <table>
        <tr>
            <td>Outer</td>
            <td>
                <table>
                    <thead>
                        <tr>
                            <th>Inner H</th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr>
                            <td>Inner V</td>
                        </tr>
                    </tbody>
                </table>
            </td>
        </tr>
    </table>
    "#;

    let expected = indoc!(
        r#"
        Outer

        Inner H

        Inner V
        "#
    )
    .trim();
    let markdown = htmd::HtmlToMarkdown::new().convert(html).unwrap();

    assert_eq!(expected, markdown);
}

#[test]
fn test_headered_with_inner_headered() {
    let html = r#"
    <table>
        <thead>
            <tr>
                <th>Outer H1</th>
                <th>Outer H2</th>
            </tr>
        </thead>
        <tbody>
            <tr>
                <td>Outer V1</td>
                <td>
                    <table>
                        <thead>
                            <tr>
                                <th>Inner H</th>
                            </tr>
                        </thead>
                        <tbody>
                            <tr>
                                <td>Inner V</td>
                            </tr>
                        </tbody>
                    </table>
                </td>
            </tr>
        </tbody>
    </table>
    "#;

    let expected = indoc!(
        r#"
        | Outer H1 | Outer H2         |
        | -------- | ---------------- |
        | Outer V1 | Inner H  Inner V |
        "#
    )
    .trim();
    let markdown = htmd::HtmlToMarkdown::new().convert(html).unwrap();

    assert_eq!(expected, markdown);
}
