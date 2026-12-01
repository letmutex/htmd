# Handlers

Customize how HTML elements and comments are converted using `HtmlToMarkdownBuilder`:

- `skip_tags(vec!["script", "style"])` — drop matching elements.
- `add_handler(vec!["div"], handler)` — handle matching tags with a closure or `ElementHandler`.
- `comment_handler(handler)` — handle HTML comment nodes with a closure or `CommentHandler`.

## Element Handlers

Any closure matching `Fn(&dyn Handlers, &Element) -> Option<HandlerResult> + Send + Sync` implements `ElementHandler`. Return `None` to omit the element, or `Some(result)` to emit content.

Handlers for the same tag run in **LIFO order** (last registered runs first). Call `handlers.fallback(element)` to delegate to the previous or built-in handler.

```rust
use htmd::{
    HtmlToMarkdown,
    element_handler::{Element, Handlers},
};

let converter = HtmlToMarkdown::builder()
    .add_handler(vec!["svg"], |handlers: &dyn Handlers, element: &Element| {
        Some("[SVG]".into())
        // Equal to Some(HandlerResult { 
        //     content: "[SVG]".into(), 
        //     markdown_translated: true 
        // })
    })
    .add_handler(vec!["div"], |handlers: &dyn Handlers, element: &Element| {
        if element.node.attr("data-keep").is_some() {
            return handlers.fallback(element);
        }
        Some(handlers.walk_children(element.node, element.context))
    })
    .build();
```

## Core Types

| Type | Key Fields / Methods |
| --- | --- |
| `Element` | `node: &Node` <br>`tag: &str` <br>`context: Context` |
| `Context` | `kind: ContextKind` (`Block` \| `Inline`) <br>`literal: bool` <br>constants `Context::BLOCK`, `Context::INLINE` <br>helpers `is_block()`, `is_inline()` |
| `Handlers` | `fallback(element)` <br>`handle(node, context)` <br>`walk_children(node, context)` <br>`walk_children_content(node, context)` <br>`options()` |
| `HandlerResult` | `content: String` <br>`markdown_translated: bool` (in `Faithful` mode, `false` marks raw HTML so enclosing containers can fall back to HTML) |
| `Node` | `tag_name()`, `attr(name)`, `attrs()`, `text()`, `comment()`, `children()`, `parent()`, `prev_sibling()`, `next_sibling()`, `find(pred)`, `html()`, `opening_tag()`, `closing_tag()` |

## Stateful Handlers & Lifecycle Events

Implement the `ElementHandler` trait directly when you need trailing output or conversion lifecycle hooks:

- `append(&self) -> Option<String>` — appends content to the end of the document (e.g., reference link definitions).
- `event_subscription(&self, options: &Options) -> EventSubscription` — opt into passive lifecycle callbacks (`EventSubscription::NONE` by default, zero overhead).
  - `events: EventTypes` (combinable with `|` and `-`): 
    - `NONE`
    - `DOC_ENTER`
    - `DOC_LEAVE`
    - `ELEMENT_ENTER`
    - `ELEMENT_LEAVE`
    - `DOC_EVENTS`
    - `ELEMENT_EVENTS`
    - `ALL`
  - `tags: &'static [&'static str]`: tag names for element events.
- Callbacks: 
  - `on_doc_enter(&self)` 
  - `on_doc_leave(&self)`
  - `on_element_enter(&self, element)`
  - `on_element_leave(&self, element, result)`

Because `ElementHandler: Send + Sync`, use thread-local or synchronized state when storing per-conversion data (see `src/element_handler/anchor.rs` for an example).

## Comment Handlers

Without a comment handler, comments are omitted in `Pure` mode and preserved as `<!-- ... -->` in `Faithful` mode. Register a `CommentHandler` or a closure to override this:

```rust
use htmd::{
    HtmlToMarkdown,
    element_handler::{Context, Handlers},
    node::Node,
};

let converter = HtmlToMarkdown::builder()
    .comment_handler(|_handlers: &dyn Handlers, node: &Node<'_>, _ctx: Context| {
        node.comment().map(|c| format!("<!--{}-->", c.trim()).into())
    })
    .build();
```
