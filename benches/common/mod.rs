use std::fmt::Write as _;

const HEAD: &str = "<!DOCTYPE html><html><head><title>Synthetic Benchmark</title>";
const BODY: &str = "</head><body><main>";
const TAIL: &str = "</main></body></html>";

const TOPICS: [&str; 7] = [
    "Radio astronomy",
    "Stellar evolution",
    "Earth's orbit",
    "Space exploration",
    "Optical telescope",
    "Solar System",
    "Milky Way",
];

fn article_link(html: &mut String, index: usize) {
    let topic = TOPICS[index % TOPICS.len()];
    let slug = topic.replace(' ', "_");
    write!(
        html,
        r#"<a href="https://en.example.org/wiki/{slug}" title="{topic}">{topic}</a>"#
    )
    .unwrap();
}

fn paragraph(html: &mut String, first: usize, count: usize) {
    html.push_str("<p>");
    for id in first..first + count {
        html.push_str(match id % 3 {
            0 => " The team collected measurements over several years, accounting for seasonal changes in the conditions at each site.",
            1 => " Researchers compared the images with earlier surveys to determine how the instruments affected their results.",
            _ => " Although the first survey covered only a small region of the sky, it provided a basis for further studies.",
        });
        html.push_str(match id % 4 {
            0 => " The observatory published its first detailed account of ",
            1 => " Later studies compared the results with those reported in <i>Science &amp; Nature</i> on ",
            2 => " The findings appeared in a new edition of ",
            _ => " In 2019, researchers in Zürich revisited the original measurements for ",
        });
        article_link(html, id);
        if id.is_multiple_of(2) {
            html.push_str(" and ");
            article_link(html, id + 1);
        }
        write!(
            html,
            r#".<sup id="cite_ref-{id}" class="reference"><a href="https://en.example.org/wiki/Astronomy#cite_note-{id}">[{id}]</a></sup>"#
        )
        .unwrap();
    }
    html.push_str("</p>\n");
}

fn reference(html: &mut String, id: usize) {
    let topic = TOPICS[id % TOPICS.len()];
    let slug = topic.replace(' ', "-");
    write!(
        html,
        r#"<li id="cite_note-{id}"><span class="mw-cite-backlink"><b><a href="https://en.example.org/wiki/Astronomy#cite_ref-{id}">^</a></b></span> <span class="reference-text">"#
    )
    .unwrap();
    if id.is_multiple_of(11) {
        write!(html, "See <i>{topic}</i>, pp. {id}–{}.", id + 2).unwrap();
    } else {
        write!(
            html,
            r#"<link rel="mw-deduplicated-inline-style" href="mw-data:TemplateStyles:r1129693374">
<cite id="CITEREFSmith{id}" class="citation journal cs1">Smith, Jane (March 10, 2022).
<a rel="nofollow" class="external text"
href="https://journal.example.org/articles/2022/03/{slug}/observations-{id}">"New observations and historical measurements of {topic}"</a>. <i>Journal of Astronomy</i>. "#
        )
        .unwrap();
        if !id.is_multiple_of(5) {
            write!(
                html,
                r#"<a rel="nofollow" class="external text"
href="https://archive.example.org/web/20220521235459/https://journal.example.org/articles/2022/03/{slug}/observations-{id}">Archived</a> from the original on May 21, 2022. "#
            )
            .unwrap();
        }
        html.push_str(
            r#"<span class="reference-accessdate">Retrieved <span class="nowrap">March 10,</span> 2023</span>.</cite>
"#,
        );
        write!(
            html,
            "<span title=\"ctx_ver=Z39.88-2004&amp;rft_val_fmt=info%3Aofi%2Ffmt%3Akev%3Amtx%3Ajournal\
             &amp;rft.genre=article\
             &amp;rft.jtitle=International+Journal+of+Astronomy+and+Astrophysics\
             &amp;rft.volume=45\
             &amp;rft.issue=3\
             &amp;rft.pages=213-225\
             &amp;rft.atitle=New+observations+and+historical+measurements+of+{slug}\
             &amp;rft.date=2022-03-10\
             &amp;rft.aulast=Smith\
             &amp;rft.aufirst=Jane\
             &amp;rft_id=https%3A%2F%2Fjournal.example.org%2Farticles%2F2022%2F03%2F{slug}%2Fobservations-{id}&amp;rfr_id=info%3Asid%2Fen.example.org%3AAstronomy\" class=\"Z3988\"></span>"
        )
        .unwrap();
    }
    html.push_str("</span></li>\n");
}

fn navigation_row(html: &mut String, row: usize) {
    write!(
        html,
        r#"<tr><th scope="row" class="navbox-group">Related topics {row}</th><td class="navbox-list"><div class="hlist"><ul>"#
    )
    .unwrap();
    for index in row..row + 7 + row % 6 {
        html.push_str("<li>");
        article_link(html, index);
        html.push_str("</li>\n");
    }
    html.push_str("</ul></div></td></tr>\n");
}

/// Builds a synthetic article with the Wikipedia fixture's approximate byte distribution.
pub fn generate_synthetic_html(target_bytes: usize) -> String {
    let mut html = String::with_capacity(target_bytes + 2048);
    html.push_str(HEAD);
    // Styles and scripts occupy about a tenth of the fixture, mostly in large blocks.
    html.push_str("<style>");
    for index in 0..target_bytes / 1000 {
        writeln!(
            html,
            ".mw-parser-output .navbox-{index} .navbox-list {{ margin: 0 auto; padding: 0.2em; text-align: left; }}"
        )
        .unwrap();
    }
    html.push_str("</style>");
    html.push_str(BODY);
    let mut references = String::new();
    let mut first = 1;
    let mut paragraphs = 0usize;
    // The fixture has 630 inline references in 1.44 MB. Budget by citation so
    // the last paragraph still leaves room for navigation on small pages.
    let citations = target_bytes / 2300;
    while first <= citations {
        let count = (3 + paragraphs % 5).min(citations - first + 1);
        if paragraphs.is_multiple_of(4) {
            write!(
                html,
                r#"<h2>Observations {first}</h2>
<figure class="mw-default-size" typeof="mw:File/Thumb">
<a href="https://en.example.org/wiki/File:Sky_{first}.jpg" class="mw-file-description">
<img src="https://images.example.org/thumb/Sky_{first}.jpg/220px-Sky_{first}.jpg"
class="mw-file-element" width="220" height="160" loading="lazy" alt="Night sky"
srcset="https://images.example.org/thumb/Sky_{first}.jpg/330px-Sky_{first}.jpg 1.5x, https://images.example.org/thumb/Sky_{first}.jpg/440px-Sky_{first}.jpg 2x">
</a><figcaption>The night sky at the observatory</figcaption></figure>"#
            )
            .unwrap();
        }
        paragraph(&mut html, first, count);
        for id in first..first + count {
            reference(&mut references, id);
        }
        first += count;
        paragraphs += 1;
    }
    html.push_str(r#"<h2>References</h2><ol class="references">"#);
    html.push_str(&references);
    html.push_str("</ol>\n");

    let mut row = 0;
    while html.len() + TAIL.len() < target_bytes {
        html.push_str(r#"<div role="navigation"><table class="navbox"><tbody>"#);
        for _ in 0..5 {
            navigation_row(&mut html, row);
            row += 1;
            if html.len() + TAIL.len() >= target_bytes {
                break;
            }
        }
        html.push_str("</tbody></table></div>\n");
    }
    html.push_str(TAIL);
    html
}

/// Exercises deep block traversal with linked article prose at each level.
pub fn generate_deep_nested_html(depth: usize) -> String {
    const TAGS: [&str; 3] = ["div", "section", "article"];
    let mut html = String::with_capacity(depth * 1024);
    html.push_str(HEAD);
    html.push_str(BODY);
    for level in 0..depth {
        let tag = TAGS[level % TAGS.len()];
        write!(html, r#"<{tag} class="layer" data-depth="{level}">"#).unwrap();
        paragraph(&mut html, level * 3 + 1, 3);
    }
    for level in (0..depth).rev() {
        let tag = TAGS[level % TAGS.len()];
        write!(html, "</{tag}>").unwrap();
    }
    html.push_str(TAIL);
    html
}
