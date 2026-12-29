use crate::element_handler::element_util::serialize_element_result;
use crate::element_handler::element_util::serialize_if_extra_attrs_or_inline;
use crate::element_handler::{Context, Element, HandlerResult, Handlers};
use crate::node::Node;
use crate::options::{BrStyle, TranslationMode};
use crate::util::{
    node::get_node_tag_name,
    text::{TrimDocumentWhitespace, frame_as_block},
};

/// A column whose every cell is empty measures zero, but a delimiter cell
/// holding no `-` stops the row being a delimiter row, so every column is at
/// least one wide. Padding the cells to the same floor keeps the delimiter row
/// aligned with the rows around it.
const MIN_COLUMN_WIDTH: usize = 1;

/// Handler for table elements.
///
/// Converts HTML tables to Markdown tables using the pipe syntax:
/// ```text
/// | Header1 | Header2 |
/// | ------- | ------- |
/// | Cell1   | Cell2   |
/// ```
pub(crate) fn table_handler(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    // A GFM table is a CommonMark block, so the extraction below always runs in
    // a block context.
    serialize_if_extra_attrs_or_inline!(handlers, element, 0);
    if handlers.options().translation_mode == TranslationMode::Pure
        && (!has_explicit_headers(element.node) || is_inside_table_cell(element.node))
    {
        return handlers.fallback(element);
    }

    let ExtractedTable {
        captions,
        mut headers,
        rows,
        all_children_translated,
    } = extract_table_content(handlers, element.node);

    if handlers.options().translation_mode == TranslationMode::Faithful && !all_children_translated
    {
        return Some(serialize_element_result(handlers, element));
    }

    if rows.is_empty() && headers.is_empty() {
        // Even an empty caption contributes a blank line. Check before trimming
        // so nested captions are never converted twice.
        let content = if captions.is_empty() {
            handlers.walk_children_content(element.node, element.context)
        } else {
            captions
        };
        let content = content.trim_matches('\n');
        if content.is_empty() {
            return None;
        }
        return Some(frame_as_block(content).into());
    }

    let num_columns = headers
        .len()
        .max(rows.iter().map(|row| row.len()).max().unwrap_or(0));

    // A [GFM table](https://github.github.com/gfm/#tables-extension-) has no
    // headerless form: the delimiter row which makes the block a table has to
    // follow a header row. Only pure mode reaches here without one, the row
    // widths below having sent faithful mode to HTML, and it has no fallback to
    // write in place of the header row it invents.
    if headers.is_empty() {
        headers = vec![String::new(); num_columns];
    }

    let col_widths = if handlers.options().pad_table_cells {
        compute_column_widths(&headers, &rows, num_columns)
    } else {
        vec![MIN_COLUMN_WIDTH; num_columns]
    };

    let row_width: usize = col_widths.iter().sum::<usize>() + num_columns * 3 + 2;
    let estimated_capacity = 3 + captions.len() + (rows.len() + 2) * row_width;
    let mut table_md = String::with_capacity(estimated_capacity);
    table_md.push_str("\n\n");
    table_md.push_str(&captions);

    push_row_padded(&mut table_md, &headers, num_columns, &col_widths);
    push_separator_padded(&mut table_md, num_columns, &col_widths);
    for row in &rows {
        push_row_padded(&mut table_md, row, num_columns, &col_widths);
    }

    table_md.push('\n');
    Some(table_md.into())
}

struct ExtractedTable {
    /// The caption blocks, each already terminated by a blank line.
    captions: String,
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
    all_children_translated: bool,
}

fn extract_table_content(handlers: &dyn Handlers, table_node: &Node<'_>) -> ExtractedTable {
    let mut table = ExtractedTable {
        captions: String::new(),
        headers: Vec::new(),
        rows: Vec::new(),
        all_children_translated: true,
    };
    let mut has_thead = false;
    let mut has_tbody = false;

    for child in table_node.children().iter() {
        let Some(tag) = child.tag_name() else {
            // A comment, or other text in a tree built elsewhere, has nowhere
            // to go in a Markdown table.
            table.all_children_translated &= is_whitespace_between_table_elements(&child);
            continue;
        };

        // A table only builds CommonMark in a block context, so its caption,
        // sections, rows and cells all sit in one.
        match tag {
            "caption" => {
                if let Some(result) = handlers.handle(&child, Context::BLOCK) {
                    // A caption which only HTML can express takes the whole
                    // table with it: written as an HTML block of its own it
                    // would land outside any table, where the "in body"
                    // insertion mode drops the start tag as a parse error.
                    table.all_children_translated &= result.markdown_translated;
                    table
                        .captions
                        .push_str(result.content.trim_document_whitespace());
                    // The blank line is what keeps the table a block of its
                    // own. A caption written as a list or a blockquote would
                    // otherwise take the rows below it as lazy continuation
                    // lines, dissolving the table into that block's text.
                    table.captions.push_str("\n\n");
                }
            }
            // A GFM table has one header row, and it comes first. So a second
            // `<thead>`'s rows can only join the body, and a `<thead>` following
            // a body section can only become that header by moving ahead of it --
            // a `<tbody>` holding no row included, since the header it gains
            // would precede a body the Markdown has no spelling for.
            "thead" => {
                table.all_children_translated &=
                    has_no_attributes(&child) && !has_thead && !has_tbody && table.rows.is_empty();
                has_thead = true;
                extract_thead(handlers, &child, &mut table);
            }
            // A GFM table has one body, so a second `<tbody>`'s rows can only
            // join the first, which loses the split between them.
            "tbody" => {
                table.all_children_translated &= has_no_attributes(&child) && !has_tbody;
                has_tbody = true;
                extract_section_rows(handlers, &child, &mut table, &mut has_thead);
            }
            // A GFM table has one body, so a `<tfoot>`'s rows can only join it,
            // which loses the footer. Faithful mode writes the table as HTML
            // rather than lose it; pure mode has no fallback and takes the join.
            "tfoot" => {
                table.all_children_translated = false;
                extract_section_rows(handlers, &child, &mut table, &mut has_thead);
            }
            // The parser wraps a stray `<tr>` in a `<tbody>`, so a row reaches
            // a table as a direct child of one only in a tree built elsewhere
            // and handed to `HtmlToMarkdown::convert`. Read it as a row
            // of the `<tbody>` the parser would have wrapped it in.
            "tr" => extract_row(handlers, &child, &mut table, &mut has_thead),
            // A `<colgroup>`, its `<col>`s, and anything else a table may hold
            // have no Markdown spelling at all.
            _ => table.all_children_translated = false,
        }
    }

    // A GFM table is a header row and the rows under it, so a table holding no
    // header row -- one holding nothing at all included -- has no shape a GFM
    // table can take.
    table.all_children_translated &= !table.headers.is_empty();

    // Every row of a GFM table holds the columns its header declares: a shorter
    // row would be written with empty cells the HTML never held, a longer one
    // with a header column the HTML never declared.
    table.all_children_translated &= table
        .rows
        .iter()
        .all(|row| row.len() == table.headers.len());

    table
}

fn extract_thead(handlers: &dyn Handlers, thead_node: &Node<'_>, table: &mut ExtractedTable) {
    let mut num_rows = 0;
    for row_node in thead_node.children().iter() {
        if get_node_tag_name(&row_node) == Some("tr") {
            extract_header_row(handlers, &row_node, table);
            num_rows += 1;
        }
    }
    if num_rows == 0 {
        extract_header_row(handlers, thead_node, table);
    }

    // A GFM table has exactly one header row, so a second `<tr>` here can only
    // join the body.
    table.all_children_translated &= num_rows <= 1 && holds_only(thead_node, "tr");
}

/// Makes `row_node`, a row of a `<thead>`, the header row of `table`, or a body
/// row where `table` has a header row already.
fn extract_header_row(handlers: &dyn Handlers, row_node: &Node<'_>, table: &mut ExtractedTable) {
    let row = extract_row_cells(handlers, row_node);
    if table.headers.is_empty() {
        set_header_row(row_node, row, table);
    } else if !row.cells.is_empty() {
        table.rows.push(row.cells);
    }
}

/// Makes `row`, the cells of `row_node`, the header row of `table`.
fn set_header_row(row_node: &Node<'_>, row: ExtractedRow, table: &mut ExtractedTable) {
    // The cells of a GFM header row are all header cells, so a `<td>` here is
    // promoted to something the HTML did not say it was.
    table.all_children_translated &= row.all_cells_translated && holds_only(row_node, "th");
    table.headers = row.cells;
}

fn extract_section_rows(
    handlers: &dyn Handlers,
    section_node: &Node<'_>,
    table: &mut ExtractedTable,
    has_thead: &mut bool,
) {
    table.all_children_translated &= holds_only(section_node, "tr");

    for row_node in section_node.children().iter() {
        if get_node_tag_name(&row_node) == Some("tr") {
            extract_row(handlers, &row_node, table, has_thead);
        }
    }
}

/// Appends `row_node` to `table`, as its header row where it heads the columns
/// and no header row has been found yet, and as a body row otherwise.
fn extract_row(
    handlers: &dyn Handlers,
    row_node: &Node<'_>,
    table: &mut ExtractedTable,
    has_thead: &mut bool,
) {
    let row = extract_row_cells(handlers, row_node);

    // A GFM table's header row comes first, so a `<th>` row following a body
    // row cannot become one without reordering the table.
    if !*has_thead
        && table.headers.is_empty()
        && table.rows.is_empty()
        && row.has_header
        && !row.has_data
    {
        set_header_row(row_node, row, table);
        *has_thead = true;
        return;
    }

    // The cells of a GFM body row are all data cells, so a `<th>` here loses
    // being a header. A row which yields no cells is dropped rather than
    // written as the empty Markdown row it has no content for.
    table.all_children_translated &=
        row.all_cells_translated && holds_only(row_node, "td") && !row.cells.is_empty();
    if !row.cells.is_empty() {
        table.rows.push(row.cells);
    }
}

/// Whether every child of `node` is a `tag` element, ignoring whitespace.
fn holds_only(node: &Node<'_>, tag: &str) -> bool {
    node.children()
        .iter()
        .all(|child| is_whitespace_between_table_elements(&child) || child.tag_name() == Some(tag))
}

/// Whether `node` is the whitespace text which the [in table text](https://html.spec.whatwg.org/multipage/parsing.html#parsing-main-intabletext) mode keeps in a table.
fn is_whitespace_between_table_elements(node: &Node<'_>) -> bool {
    node.text()
        .is_some_and(|contents| contents.chars().all(|c| c.is_ascii_whitespace()))
}

/// Whether `node`'s subtree holds a comment whose text has a `|`, which splits
/// the Markdown row the comment is written into. Neither escape for a `|`
/// reaches inside a comment: a backslash escape is read only in CommonMark
/// text, and a character reference stays the literal characters composing it.
/// Only faithful mode can keep such a comment, by writing the table as HTML.
/// See the "Tables" section of `translation_approach.md`.
fn holds_a_comment_with_a_pipe(node: &Node<'_>) -> bool {
    node.children().iter().any(|child| {
        child
            .comment()
            .is_some_and(|contents| contents.contains('|'))
            || holds_a_comment_with_a_pipe(&child)
    })
}

/// Whether `node` carries no attributes, which a Markdown table has nowhere to
/// write: a section or row carrying one can only be written as HTML. This is
/// the `num_attrs_allowed` of 0 which `tr_handler` and `table_section_handler`
/// pass to `handle_or_serialize_by_parent`, repeated here because a translated
/// table walks its own sections and rows rather than routing them through those
/// handlers.
fn has_no_attributes(node: &Node<'_>) -> bool {
    node.attrs().is_empty()
}

fn has_explicit_headers(node: &Node<'_>) -> bool {
    fn visit(node: &Node<'_>, is_root: bool) -> bool {
        for child in node.children().iter() {
            if let Some(tag_name) = get_node_tag_name(&child) {
                if !is_root && tag_name == "table" {
                    continue;
                }
                if matches!(tag_name, "th" | "thead") {
                    return true;
                }
            }

            if visit(&child, false) {
                return true;
            }
        }

        false
    }

    visit(node, true)
}

fn is_inside_table_cell(node: &Node<'_>) -> bool {
    let mut current = node.parent();

    while let Some(parent) = current {
        if get_node_tag_name(&parent).is_some_and(|tag| matches!(tag, "td" | "th")) {
            return true;
        }
        current = parent.parent();
    }

    false
}

struct ExtractedRow {
    /// The `th` and `td` cells in the order the row holds them, so that each one
    /// stays in its column.
    cells: Vec<String>,
    all_cells_translated: bool,
    /// Whether the row holds a `th`.
    has_header: bool,
    /// Whether the row holds a `td` which is not empty. Next to one, a `th` is
    /// the header of its row and not of a column.
    has_data: bool,
}

/// Extract cells from a row node
fn extract_row_cells(handlers: &dyn Handlers, row_node: &Node<'_>) -> ExtractedRow {
    let mut row = ExtractedRow {
        cells: Vec::new(),
        // A Markdown table row has nowhere to write an attribute either, so a
        // `<tr>` carrying one takes the whole table to HTML. Neither can it hold
        // a cell of the other kind -- a GFM row is all header or all body -- nor
        // any of the other elements a `<tr>` may hold, such as a `<script>`,
        // which the callers check once they know which kind of row this is.
        all_cells_translated: has_no_attributes(row_node),
        has_header: false,
        has_data: false,
    };

    for cell_node in row_node.children().iter() {
        let tag = get_node_tag_name(&cell_node);
        if matches!(tag, Some("th" | "td")) {
            // See `extract_table_content`: a cell of a translated table is
            // always in a block context.
            let Some(res) = handlers.handle(&cell_node, Context::BLOCK) else {
                continue;
            };
            // A comment holding a `|` is looked for here rather than over the
            // whole table because a comment anywhere else in one -- between
            // cells, rows or sections -- is already ruled out by `holds_only`,
            // and a `<caption>` takes the table to HTML whatever it holds.
            if !res.markdown_translated || holds_a_comment_with_a_pipe(&cell_node) {
                row.all_cells_translated = false;
            }
            let cell_content = normalize_cell_content(res.content, handlers.options().br_style);
            if tag == Some("th") {
                row.has_header = true;
            } else if !cell_content
                .trim_matches(|ch: char| ch == '\\' || ch.is_whitespace())
                .is_empty()
            {
                // The backslash is the one `BrStyle::Backslash` leaves of a `<br>`.
                row.has_data = true;
            }
            row.cells.push(cell_content);
        }
    }

    row
}

fn trim_document_whitespace_in_place(text: &mut String) {
    let end = text.trim_end_document_whitespace().len();
    text.truncate(end);
    let start = text.len() - text.trim_start_document_whitespace().len();
    if start > 0 {
        text.drain(..start);
    }
}

/// Normalize cell content for Markdown table representation, with a space for
/// each `<br>`.
fn normalize_cell_content(mut content: String, br_style: BrStyle) -> String {
    if !content.contains(['\n', '\r', '|']) {
        trim_document_whitespace_in_place(&mut content);
        return content;
    }

    let content = content.trim_start_document_whitespace();
    let mut out = String::with_capacity(content.len());
    for ch in content.chars() {
        match ch {
            '\n' => {
                if br_style == BrStyle::Backslash && ends_with_unescaped_backslash(&out) {
                    out.pop();
                }
                out.push(' ');
            }
            '\r' => {}
            '|' => out.push_str("\\|"),
            _ => out.push(ch),
        }
    }
    trim_document_whitespace_in_place(&mut out);
    out
}

fn ends_with_unescaped_backslash(text: &str) -> bool {
    let backslashes = text.len() - text.trim_end_matches('\\').len();
    backslashes % 2 == 1
}

fn push_row_padded(out: &mut String, row: &[String], num_columns: usize, col_widths: &[usize]) {
    out.push('|');
    for (i, col_width) in col_widths.iter().enumerate().take(num_columns) {
        let cell = row.get(i).map(String::as_str).unwrap_or_default();
        let pad = col_width.saturating_sub(cell.chars().count());
        out.push(' ');
        out.push_str(cell);
        out.extend(std::iter::repeat_n(' ', pad));
        out.push_str(" |");
    }
    out.push('\n');
}

fn push_separator_padded(out: &mut String, num_columns: usize, col_widths: &[usize]) {
    out.push('|');
    for &col_width in col_widths.iter().take(num_columns) {
        out.push(' ');
        out.extend(std::iter::repeat_n('-', col_width));
        out.push_str(" |");
    }
    out.push('\n');
}

fn compute_column_widths(
    headers: &[String],
    rows: &[Vec<String>],
    num_columns: usize,
) -> Vec<usize> {
    let mut widths = vec![MIN_COLUMN_WIDTH; num_columns];
    for (i, header) in headers.iter().enumerate() {
        widths[i] = widths[i].max(header.chars().count());
    }
    for row in rows {
        for (i, cell) in row.iter().enumerate().take(num_columns) {
            let len = cell.chars().count();
            if len > widths[i] {
                widths[i] = len;
            }
        }
    }
    widths
}
