use htmd::{
    HtmlToMarkdown,
    options::{BrStyle, Options},
};
use indoc::indoc;
use pretty_assertions::assert_eq;

#[test]
fn table_rows_do_not_drop_cells_beyond_the_header_width() {
    let markdown = htmd::convert(
        r#"
        <table>
            <thead>
                <tr><th>First</th><th>Second</th></tr>
            </thead>
            <tbody>
                <tr><td>Alpha</td><td>Beta</td><td>Must survive</td></tr>
            </tbody>
        </table>
        "#,
    )
    .unwrap();

    assert_eq!(
        indoc!(
            r#"
            | First | Second |              |
            | ----- | ------ | ------------ |
            | Alpha | Beta   | Must survive |
            "#
        )
        .trim(),
        markdown
    );
}

#[test]
fn row_headers_keep_their_column() {
    let markdown = htmd::convert(
        r#"
        <table>
            <thead>
                <tr><td></td><th>2024</th><th>2025</th></tr>
            </thead>
            <tbody>
                <tr><th scope="row">Revenue</th><td>10</td><td>12</td></tr>
                <tr><th colspan="3">Costs</th></tr>
                <tr><th scope="row">Rent</th><td>3</td><td>4</td></tr>
            </tbody>
        </table>
        "#,
    )
    .unwrap();

    assert_eq!(
        indoc!(
            r#"
            |         | 2024 | 2025 |
            | ------- | ---- | ---- |
            | Revenue | 10   | 12   |
            | Costs   |      |      |
            | Rent    | 3    | 4    |
            "#
        )
        .trim(),
        markdown
    );
}

#[test]
fn a_second_header_row_is_the_first_body_row() {
    let markdown = htmd::convert(
        r#"
        <table>
            <thead>
                <tr><th></th><th colspan="2">Error rate</th></tr>
                <tr><th>Model</th><th>Dev</th><th>Test</th></tr>
            </thead>
            <tbody>
                <tr><th>Small</th><td>9.1</td><td>9.8</td></tr>
                <tr><th>Large</th><td>6.4</td><td>7.0</td></tr>
            </tbody>
        </table>
        "#,
    )
    .unwrap();

    assert_eq!(
        indoc!(
            r#"
            |       | Error rate |      |
            | ----- | ---------- | ---- |
            | Model | Dev        | Test |
            | Small | 9.1        | 9.8  |
            | Large | 6.4        | 7.0  |
            "#
        )
        .trim(),
        markdown
    );
}

/// A `<th>` next to a `<td>` with content is the header of its row, so the row
/// is not the table's header row, even when it comes first.
#[test]
fn a_first_row_with_a_row_header_is_a_body_row() {
    let markdown = htmd::convert(
        r#"
        <table>
            <tr><th>Name</th><td>Ada</td></tr>
            <tr><th>Born</th><td>1815</td></tr>
        </table>
        "#,
    )
    .unwrap();

    assert_eq!(
        indoc!(
            r#"
            |      |      |
            | ---- | ---- |
            | Name | Ada  |
            | Born | 1815 |
            "#
        )
        .trim(),
        markdown
    );
}

#[test]
fn an_empty_corner_cell_leaves_the_first_row_the_header_row() {
    for corner in ["", " ", "&nbsp;", "<!-- corner -->", "<br>"] {
        let markdown = htmd::convert(format!(
            "<table><tr><td>{corner}</td><th>A</th></tr><tr><th>b</th><td>1</td></tr></table>"
        ))
        .unwrap()
        .replace('\u{a0}', " ");

        assert_eq!("|   | A |\n| - | - |\n| b | 1 |", markdown, "{corner:?}");
    }
}

#[test]
fn a_line_break_with_a_backslash_leaves_the_corner_cell_empty() {
    let markdown = HtmlToMarkdown::builder()
        .options(Options {
            br_style: BrStyle::Backslash,
            ..Default::default()
        })
        .build()
        .convert("<table><tr><td><br></td><th>A</th></tr><tr><th>b</th><td>1</td></tr></table>")
        .unwrap();

    assert_eq!("|   | A |\n| - | - |\n| b | 1 |", markdown);
}

#[test]
fn a_line_break_in_a_cell_becomes_a_space() {
    for br_style in [BrStyle::TwoSpaces, BrStyle::Backslash] {
        let converter = HtmlToMarkdown::builder()
            .options(Options {
                br_style,
                pad_table_cells: false,
                ..Default::default()
            })
            .build();
        let markdown = converter
            .convert(r"<table><tr><th>H</th></tr><tr><td>a<br>b</td></tr></table>")
            .unwrap();
        let row = markdown.lines().last().unwrap();
        assert_eq!(
            vec!["|", "a", "b", "|"],
            row.split_whitespace().collect::<Vec<_>>()
        );

        // A backslash of the text itself stays.
        let markdown = converter
            .convert(r"<table><tr><th>H</th></tr><tr><td>C:\<br>b</td></tr></table>")
            .unwrap();
        let row = markdown.lines().last().unwrap();
        assert_eq!(
            vec!["|", r"C:\\", "b", "|"],
            row.split_whitespace().collect::<Vec<_>>()
        );
    }
}

#[test]
fn malformed_table_foster_parenting_does_not_lose_visible_text() {
    let markdown = htmd::convert("<table>before<tr><th>heading</th></tr>after</table>").unwrap();

    assert_eq!(
        indoc!(
            r#"
            beforeafter

            | heading |
            | ------- |
            "#
        )
        .trim(),
        markdown
    );
}

#[test]
fn test_table_with_thead_td_headers() {
    let html = r#"
    <table>
        <thead>
            <tr>
                <td>Name</td>
                <td>Age</td>
            </tr>
        </thead>
        <tbody>
            <tr>
                <td>John</td>
                <td>35</td>
            </tr>
            <tr>
                <td>Jane</td>
                <td>28</td>
            </tr>
        </tbody>
    </table>
    "#;

    let expected = r#"
| Name | Age |
| ---- | --- |
| John | 35  |
| Jane | 28  |
"#
    .trim();

    let markdown = htmd::HtmlToMarkdown::new().convert(html).unwrap();
    let result = markdown.trim();
    assert_eq!(expected, result);
}

#[test]
fn table_cells_are_not_padded_when_padding_is_off() {
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            pad_table_cells: false,
            ..Default::default()
        })
        .build();
    let markdown = converter
        .convert(
            r#"
            <table>
                <tr><th>Name</th><th>Note</th></tr>
                <tr><td>A much longer cell</td><td></td></tr>
                <tr><td>B</td><td>x | y</td></tr>
            </table>
            "#,
        )
        .unwrap();

    assert_eq!(
        indoc!(
            r#"
            | Name | Note |
            | - | - |
            | A much longer cell |   |
            | B | x \| y |
            "#
        )
        .trim(),
        markdown
    );
}
