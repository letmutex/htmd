use htmd::{
    ConvertInput, HtmlToMarkdown,
    element_handler::{
        Element, ElementHandler, EventSubscription, EventTypes, HandlerResult, Handlers,
    },
    options::{
        NestingDepthLimit::{self, Error, Omit, Unlimited},
        Options,
        TranslationMode::{self, Faithful, Pure},
    },
};
use std::{
    io::ErrorKind,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

fn converter(limit: NestingDepthLimit, mode: TranslationMode) -> HtmlToMarkdown {
    HtmlToMarkdown::builder()
        .options(Options {
            nesting_depth_limit: limit,
            translation_mode: mode,
            ..Default::default()
        })
        .build()
}

#[test]
fn depth_is_relative_to_conversion_root() {
    assert_eq!(Options::default().nesting_depth_limit, Unlimited);
    let html = "<p>a<strong>b</strong>c</p>";
    let tree = converter(Error(0), Pure).html_to_tree(html).unwrap();
    let root = tree.root();
    let paragraph = root.find(|node| node.tag_name() == Some("p")).unwrap();
    let original = root.html();
    for mode in [Pure, Faithful] {
        assert_eq!(converter(Error(4), mode).convert(html).unwrap(), "a**b**c");
        assert_eq!(converter(Omit(3), mode).convert(&tree).unwrap(), "ac");
        assert_eq!(converter(Omit(1), mode).convert(&paragraph).unwrap(), "ac");
        assert_eq!(
            converter(Error(2), mode).convert(&paragraph).unwrap(),
            "a**b**c"
        );
        assert_eq!(converter(Omit(0), mode).convert(&paragraph).unwrap(), "");
        assert_eq!(converter(Omit(0), mode).convert(&tree).unwrap(), "");
        assert_eq!(
            converter(Error(0), mode)
                .convert(paragraph.first_child().unwrap())
                .unwrap(),
            "a"
        );
        assert_eq!(
            converter(Error(0), mode)
                .convert(&paragraph)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidData
        );
    }
    assert_eq!(root.html(), original);
    assert_eq!(converter(Unlimited, Pure).convert(tree).unwrap(), "a**b**c");
}

#[test]
fn omit_zero_skips_input_and_document_handlers() {
    struct Unreachable;
    impl ConvertInput for Unreachable {
        fn convert_with(self, _: &HtmlToMarkdown) -> std::io::Result<String> {
            panic!("input processed")
        }
    }
    impl ElementHandler for Unreachable {
        fn event_subscription(&self, _: &Options) -> EventSubscription {
            EventSubscription {
                events: EventTypes::DOC_EVENTS,
                tags: &[],
            }
        }
        fn on_doc_enter(&self) {
            panic!("document entered")
        }
        fn append(&self) -> Option<String> {
            panic!("content appended")
        }
        fn on_doc_leave(&self) {
            panic!("document left")
        }
        fn handle(&self, _: &dyn Handlers, _: &Element) -> Option<HandlerResult> {
            panic!("element handled")
        }
    }
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            nesting_depth_limit: Omit(0),
            ..Default::default()
        })
        .add_handler(vec!["p"], Unreachable)
        .build();
    let tree = converter.html_to_tree("<p>text</p>").unwrap();
    let paragraph = tree
        .root()
        .find(|node| node.tag_name() == Some("p"))
        .unwrap();
    let text = paragraph.first_child().unwrap();
    assert_eq!(converter.convert(Unreachable).unwrap(), "");
    assert_eq!(converter.convert(&text).unwrap(), "");
    assert_eq!(text.convert_with(&converter).unwrap(), "");
    assert_eq!((&tree).convert_with(&converter).unwrap(), "");
}

#[test]
fn validation_precedes_document_events() {
    struct Listener(Arc<AtomicUsize>);
    impl ElementHandler for Listener {
        fn event_subscription(&self, _: &Options) -> EventSubscription {
            EventSubscription {
                events: EventTypes::DOC_EVENTS,
                tags: &[],
            }
        }
        fn on_doc_enter(&self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
        fn handle(&self, _: &dyn Handlers, _: &Element) -> Option<HandlerResult> {
            None
        }
    }
    let count = Arc::new(AtomicUsize::new(0));
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            nesting_depth_limit: Error(3),
            ..Default::default()
        })
        .add_handler(vec!["watcher"], Listener(count.clone()))
        .build();
    let error = converter.convert("<p>ok<span>deep</span></p>").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidData);
    assert!(error.to_string().contains("3"));
    assert_eq!(count.load(Ordering::Relaxed), 0);
    assert_eq!(converter.convert("<p>ok</p>").unwrap(), "ok");
    assert_eq!(count.load(Ordering::Relaxed), 1);
}

#[test]
fn omitted_children_are_hidden_from_handlers() {
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            nesting_depth_limit: Omit(3),
            ..Default::default()
        })
        .add_handler(vec!["div"], |_: &dyn Handlers, element: &Element| {
            let node = element.node;
            let children = node.children();
            assert_eq!(children.len(), 2);
            assert_eq!(children.iter().count(), 2);
            assert_eq!(children.get(1), node.last_child());
            assert_eq!(children.iter().nth_back(1), node.first_child());
            assert_eq!(children.first().unwrap().next_sibling(), children.last());
            assert_eq!(children.last().unwrap().prev_sibling(), children.first());
            assert!(node.find(|n| n.tag_name() == Some("b")).is_none());
            assert_eq!(
                node.first_child().unwrap().parent().unwrap().html(),
                "<div>ab</div>"
            );
            Some(node.html().into())
        })
        .add_handler(vec!["b"], |_: &dyn Handlers, _: &Element| {
            panic!("omitted handler")
        })
        .build();
    assert_eq!(
        converter
            .convert("<div><b>x</b>a<b>x</b>b<b>x</b></div><p>ok<b>x</b></p>")
            .unwrap(),
        "<div>ab</div>\n\nok"
    );
}

#[test]
fn raw_html_preserves_allowed_content_and_balanced_tags() {
    let html = r#"<div id="x">a&amp;<span title="&quot;">b<i>hidden</i><!--keep--></span><br>c</div><p>d</p>"#;
    let expected = html.replace("<i>hidden</i>", "");
    let unlimited = converter(Unlimited, Faithful);
    assert_eq!(
        converter(Omit(4), Faithful).convert(html).unwrap(),
        unlimited.convert(expected).unwrap()
    );
    assert_eq!(
        converter(Omit(5), Faithful).convert(html).unwrap(),
        unlimited.convert(html).unwrap()
    );
}

#[test]
fn omission_matches_removing_subtrees() {
    for (limit, html) in [
        (4, "<p><b>a<i>hidden</i>b</b><b>c</b></p>"),
        (4, "<p>a<span id=x>b<i>hidden</i>c</span>d</p>"),
        (4, "<pre><code> a<i>hidden</i> b</code></pre>"),
        (4, "<ul><li>one<i>hidden</i></li><li>two</li></ul>"),
        (
            6,
            "<table><tr><td>a<i>hidden</i></td><td>b</td></tr></table>",
        ),
        (3, "<p>before<i>hidden</i>after</p><p>end</p>"),
    ] {
        for mode in [Pure, Faithful] {
            let expected = html.replace("<i>hidden</i>", "");
            assert_eq!(
                converter(Omit(limit), mode).convert(html).unwrap(),
                converter(Unlimited, mode).convert(expected).unwrap(),
                "{html} {mode:?}"
            );
        }
    }
}

#[test]
fn wide_and_deep_documents() {
    let wide = "<p>x</p>".repeat(1024);
    assert_eq!(
        converter(Error(3), Pure).convert(&wide).unwrap(),
        converter(Omit(3), Pure).convert(wide).unwrap()
    );
    let deep = format!("<div id=x>keep{}hidden", "<div>".repeat(2000));
    assert!(converter(Error(8), Pure).convert(&deep).is_err());
    assert_eq!(converter(Omit(3), Pure).convert(&deep).unwrap(), "keep");
    assert_eq!(
        converter(Omit(3), Faithful).convert(deep).unwrap(),
        r#"<div id="x">keep</div>"#
    );
}

#[cfg(feature = "rcdom")]
#[test]
fn external_rcdom() {
    use html5ever::{parse_document, tendril::TendrilSink};
    let dom = parse_document(markup5ever_rcdom::RcDom::default(), Default::default())
        .one("<div id=x>a<b>b</b></div>");
    assert!(converter(Error(3), Pure).convert(&dom.document).is_err());
    assert_eq!(
        converter(Omit(3), Faithful).convert(dom.document).unwrap(),
        r#"<div id="x">a</div>"#
    );
}

#[test]
fn max_limit_and_nested_converter_reset() {
    assert_eq!(
        converter(Error(usize::MAX), Pure)
            .convert("<p><b>ok</b></p>")
            .unwrap(),
        "**ok**"
    );
    assert_eq!(
        converter(Omit(usize::MAX), Pure)
            .convert("<p><b>ok</b></p>")
            .unwrap(),
        "**ok**"
    );
    assert_eq!(
        converter(Omit(usize::MAX - 1), Pure)
            .convert("<p><b>ok</b></p>")
            .unwrap(),
        "**ok**"
    );

    let outer = HtmlToMarkdown::builder()
        .options(Options {
            nesting_depth_limit: Omit(3),
            ..Default::default()
        })
        .add_handler(vec!["div"], |_: &dyn Handlers, element: &Element| {
            let children = element.node.children();
            assert!(children.is_empty());
            assert_eq!(children.len(), 0);
            assert!(element.node.first_child().is_none());
            assert!(element.node.last_child().is_none());
            let inner = converter(Unlimited, Pure);
            Some(inner.convert(element.node).unwrap().into())
        })
        .build();
    assert_eq!(
        outer.convert("<div><b>nested</b></div>").unwrap(),
        "**nested**"
    );
}
