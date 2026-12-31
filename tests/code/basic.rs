use htmd::{
    HtmlToMarkdown,
    element_handler::{Element, Handlers},
    options::{BrStyle, CodeBlockFence, CodeBlockStyle, Options},
};
#[cfg(feature = "rcdom")]
use markup5ever_rcdom::{Node as RcDomNode, NodeData};
use pretty_assertions::assert_eq;

// See https://github.com/letmutex/htmd/issues/14 for background on this test --
// the `class` attribute is deliberately misplaced to support Markdown renderers
// which don't follow the CommonMark spec.
#[test]
fn code_blocks_with_lang_class_on_pre_tag() {
    let html = r#"
        <pre class="language-rust"><code>println!("Hello");</code></pre>
        "#;
    assert_eq!(
        "```rust\nprintln!(\"Hello\");\n```",
        htmd::convert(html).unwrap()
    );
}

#[test]
fn span_subtree_conversion_preserves_ancestor_preformatted_context() {
    let converter = HtmlToMarkdown::new();
    let tree = converter
        .html_to_tree("<pre><span>  *literal*  \nsecond</span></pre>")
        .unwrap();
    let span = tree
        .root()
        .find(|node| node.tag_name() == Some("span"))
        .unwrap();

    assert_eq!("  *literal*  \nsecond", converter.convert(&span).unwrap());
}

#[test]
fn delegated_unhandled_subtree_preserves_ancestor_preformatted_context() {
    let converter = HtmlToMarkdown::builder()
        .add_handler(
            vec!["delegate"],
            |handlers: &dyn Handlers, element: &Element| {
                let child = element.node.first_child()?;
                handlers.handle(&child, element.context)
            },
        )
        .build();

    assert_eq!(
        "  *literal*  \nsecond",
        converter
            .convert("<pre><delegate><mark>  *literal*  \nsecond</mark></delegate></pre>")
            .unwrap()
    );
}

#[test]
fn inline_code_made_only_of_backticks_uses_a_non_colliding_delimiter() {
    let markdown = htmd::convert("<code>``</code>").unwrap();

    assert_eq!("``` `` ```", markdown);
}

#[test]
fn inline_code_ending_in_a_backtick_keeps_the_backtick_inside_the_span() {
    let markdown = htmd::convert("<code>code`</code>").unwrap();

    assert_eq!("`` code` ``", markdown);
}

#[test]
fn preformatted_inline_code_preserves_boundary_spaces() {
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            preformatted_code: true,
            ..Default::default()
        })
        .build();

    let markdown = converter.convert("<code> foo </code>").unwrap();

    assert_eq!("`  foo  `", markdown);
}

#[test]
fn inline_code_keeps_the_space_around_it() {
    assert_eq!(
        "run `npm` install",
        htmd::convert("<p>run <code>npm </code>install</p>").unwrap()
    );
    assert_eq!(
        "a `b` c",
        htmd::convert("<p>a<code> b </code>c</p>").unwrap()
    );
    assert_eq!("x y", htmd::convert("<p>x<code> </code>y</p>").unwrap());
}

/// Pure mode has no HTML fallback for a code span holding a line ending, which
/// `translation_approach::inline_faithful::code_span_holding_a_line_ending` covers for
/// faithful mode. CommonMark reads such a line ending as a space, so writing
/// the space keeps the rendered span and leaves the heading whole; the bare
/// newline would end the heading and strand the rest of it in a paragraph.
#[test]
fn pure_mode_writes_a_code_span_line_ending_as_the_space_commonmark_reads() {
    assert_eq!(
        "# a `x y` b",
        htmd::convert("<h1>a <code>x\ny</code> b</h1>").unwrap()
    );
    assert_eq!(
        "a `x y` b",
        htmd::convert("<p>a <code>x\ny</code> b</p>").unwrap()
    );
}

#[test]
fn fenced_code_uses_a_fence_longer_than_any_run_in_its_content() {
    let markdown =
        htmd::convert("<pre><code>`````\nlet parsed = true;\n`````</code></pre>").unwrap();

    assert_eq!("``````\n`````\nlet parsed = true;\n`````\n``````", markdown);
}

#[test]
fn tilde_fenced_code_uses_a_fence_longer_than_any_run_in_its_content() {
    let converter = HtmlToMarkdown::builder()
        .options(Options {
            code_block_fence: CodeBlockFence::Tildes,
            ..Default::default()
        })
        .build();

    let markdown = converter
        .convert("<pre><code>~~~~~\nlet parsed = true;\n~~~~~</code></pre>")
        .unwrap();

    assert_eq!("~~~~~~\n~~~~~\nlet parsed = true;\n~~~~~\n~~~~~~", markdown);
}

#[cfg(feature = "rcdom")]
#[test]
fn processing_instruction_nodes_are_ignored() {
    let node = RcDomNode::new(NodeData::ProcessingInstruction {
        target: "xml".into(),
        contents: "version=\"1.0\"".into(),
    });

    assert_eq!("", htmd::convert(&node).unwrap());
}

// See https://github.com/letmutex/htmd/issues/138
#[test]
fn code_block_with_spans_ending_in_newline() {
    let html = "<pre><code>\
        <span class=\"line\"><span class=\"cl\">sudo apt update\n</span></span>\
        <span class=\"line\"><span class=\"cl\">sudo apt install curl\n</span></span>\
        </code></pre>";
    assert_eq!(
        "```\nsudo apt update\nsudo apt install curl\n```",
        htmd::convert(html).unwrap()
    );
}

#[test]
fn code_block_with_blank_lines_and_indentation_in_spans() {
    let html = r#"<pre><code class="language-python"><span class="line"><span class="cl"><span class="k">def</span> <span class="nf">foo</span><span class="p">():</span>
</span></span><span class="line"><span class="cl">
</span></span><span class="line"><span class="cl">
</span></span><span class="line"><span class="cl">    <span class="k">return</span> <span class="mi">42</span>
</span></span></code></pre>"#;
    assert_eq!(
        "```python\ndef foo():\n\n\n    return 42\n```",
        htmd::convert(html).unwrap()
    );
}

#[test]
fn span_fallback_in_pre_preserves_newlines() {
    let converter = HtmlToMarkdown::builder()
        .add_handler(
            vec!["span"],
            |handlers: &dyn Handlers, element: &Element| handlers.fallback(element),
        )
        .build();

    let html = "<pre><code><span>sudo apt update\n</span><span>sudo apt install curl\n</span></code></pre>";
    assert_eq!(
        "```\nsudo apt update\nsudo apt install curl\n```",
        converter.convert(html).unwrap()
    );
}

/// Text on the line of a closing fence keeps it from closing the block, so the
/// rest of the document would become code.
#[test]
fn code_block_and_copy_button_in_one_pre_are_on_separate_lines() {
    assert_eq!(
        "```\nls\n```\n\nCopy\n\nafter",
        htmd::convert("<pre><code>ls</code><button>Copy</button></pre><p>after</p>").unwrap()
    );
    assert_eq!(
        "```\nls\n```\n\nCopy",
        htmd::convert("<pre><code>ls</code><!-- c --><button>Copy</button></pre>").unwrap()
    );
    assert_eq!(
        "Copy\n\n```\nls\n```",
        htmd::convert("<pre><button>Copy</button><code>ls</code></pre>").unwrap()
    );
    assert_eq!(
        "*   ```\n    ls\n    ```\n\n    Copy",
        htmd::convert("<ul><li><pre><code>ls</code><button>Copy</button></pre></li></ul>").unwrap()
    );
    // The `<code>`s without a class are written as one.
    assert_eq!(
        "```sh\ncd\n```\n\n```\nls\n```\n\nCopy",
        htmd::convert(
            "<pre><code class=\"language-sh\">cd</code>\
             <code>l</code><code>s</code><button>Copy</button></pre>"
        )
        .unwrap()
    );
}

#[test]
fn text_around_a_code_block_in_one_pre_is_on_separate_lines() {
    assert_eq!(
        "$ \n\n```\nls\n```\n\n # list",
        htmd::convert("<pre>$ <code>ls</code> # list</pre>").unwrap()
    );
    assert_eq!(
        "```\nls\n```\n\n\u{a0}\n\nafter",
        htmd::convert("<pre><code>ls</code>&nbsp;</pre><p>after</p>").unwrap()
    );
    // Four spaces would turn the opening fence into indented code.
    assert_eq!(
        "where\n    \n\n```\nls\n```\n\nafter",
        htmd::convert("<pre>where\n    <code>ls</code></pre><p>after</p>").unwrap()
    );
    assert_eq!(
        "where\n    \n\n```\nls\n```\n\nafter",
        htmd::convert("<pre>where\n  <!-- c -->  <code>ls</code></pre><p>after</p>").unwrap()
    );
    let backslash = HtmlToMarkdown::builder()
        .options(Options {
            br_style: BrStyle::Backslash,
            ..Default::default()
        })
        .build();
    assert_eq!(
        "```\na\n```\n\n\\\n\n\n```\nb\n```",
        backslash
            .convert("<pre><code>a</code><br><code>b</code></pre>")
            .unwrap()
    );
}

/// Indented code has no fence to close, and splitting it would break it.
#[test]
fn indented_code_block_stays_on_the_line_of_other_content() {
    let indented = HtmlToMarkdown::builder()
        .options(Options {
            code_block_style: CodeBlockStyle::Indented,
            ..Default::default()
        })
        .build();
    assert_eq!(
        "    ls # list",
        indented
            .convert("<pre><code>ls</code> # list</pre>")
            .unwrap()
    );
}

#[test]
fn code_blocks_in_one_pre_are_separate() {
    assert_eq!(
        "```mjs\nimport fs from 'fs';\n```\n\n```cjs\nconst fs = require('fs');\n```",
        htmd::convert(
            "<pre><input type=\"checkbox\">\
             <code class=\"language-mjs\">import fs from 'fs';</code>\
             <code class=\"language-cjs\">const fs = require('fs');</code></pre>"
        )
        .unwrap()
    );
}

/// Nothing shares a line with the fences here, so no line is added.
#[test]
fn code_block_on_lines_of_its_own_in_a_pre_is_unchanged() {
    assert_eq!(
        "```\na\n```\n```\nb\n```",
        htmd::convert("<pre>\n<code>a</code>\n<code>b</code>\n</pre>").unwrap()
    );
    assert_eq!(
        "```\na\n```  \n```\nb\n```",
        htmd::convert("<pre><code>a</code><br><code>b</code></pre>").unwrap()
    );
    assert_eq!(
        "Copy\n\n```\na\n```\n\nCopy",
        htmd::convert("<pre><div>Copy</div><code>a</code><div>Copy</div></pre>").unwrap()
    );
}
