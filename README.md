# htmd

[![crates.io version](https://img.shields.io/crates/v/htmd)](https://crates.io/crates/htmd)

An HTML to Markdown converter for Rust, inspired by [turndown.js](https://github.com/mixmark-io/turndown).

### Features

- Rich options, same as turndown.js
- Reliable, it passes [all test cases](https://github.com/mixmark-io/turndown/blob/master/test/index.html) of turndown.js
- HTML table to Markdown table conversion
- Minimum dependencies, it uses only [html5ever](https://github.com/servo/html5ever) and [ego-tree](https://github.com/rust-scraper/ego-tree)
- Fast, it takes ~16ms to convert a 1.37MB Wikipedia page on Apple M4 (See [Bench README](benches/README.md))
- Faithful mode, which can preserve HTML output for tags not supported by Markdown. (See [#54](https://github.com/letmutex/htmd/pull/54))

*Looking for the cli tool? Try [htmd-cli](https://github.com/letmutex/htmd-cli) now!*

### Comparison with Pandoc

htmd is a Rust library for HTML-to-Markdown conversion. [Pandoc](https://pandoc.org/)
is a command-line converter for many document formats. To compare HTML-to-Markdown
output, select Pandoc's [CommonMark writer](https://pandoc.org/MANUAL.html#option--to):

```sh
printf '%s' '<ul><li>One</li><li>Two</li></ul>' | pandoc -f html -t commonmark
```

These examples use `htmd::convert(html)` with its defaults and Pandoc 3.1.11.1
with the same flags. The comparison ignores only the final newline.

- `<h2>Overview</h2><p><strong>Bold</strong> and <em>emphasis</em>.</p>` produces
  `## Overview`, a blank line, and `**Bold** and *emphasis*.` in both.
- `<ul><li>One</li><li>Two</li></ul>` produces `*` bullets with three spaces in
  htmd and `-` bullets with one space in Pandoc. For this list, setting htmd's
  `bullet_list_marker` to `BulletListMarker::Dash` and `ul_bullet_spacing` to `1`
  matches the Pandoc output. See [conversion options](docs/options.md).

These examples don't imply identical output for other HTML.

# Usages

Add the dependency

```toml
htmd = "0.8"
```

### Basic

```rust
fn main() {
    assert_eq!("# Heading", htmd::convert("<h1>Heading</h1>").unwrap());
}
```

### Skip tags

```rust
use htmd::HtmlToMarkdown;

let converter = HtmlToMarkdown::builder()
    .skip_tags(vec!["script", "style"])
    .build();
assert_eq!("", converter.convert("<script>let x = 0;</script>").unwrap());
```

### Options

```rust
use htmd::HtmlToMarkdown;
use htmd::options::{HeadingStyle, NestingDepthLimit, Options};

let converter = HtmlToMarkdown::builder()
    .options(Options {
        heading_style: HeadingStyle::Setex,
         pad_table_cells: false, // Pad by default
         bare_pre_as_code_block: true, // Disabled by default
         nesting_depth_limit: NestingDepthLimit::Omit(256), // Drop deep nodes
        ..Default::default()
    })
    .build();
assert_eq!("Heading\n=======", converter.convert("<h1>Heading</h1>").unwrap());
```

See [options.md](docs/options.md) for all available options.

### Custom tag handlers

```rust
use htmd::{HtmlToMarkdown, element_handler::{Element, Handlers}};

let converter = HtmlToMarkdown::builder()
    .add_handler(vec!["svg"], |_handlers: &dyn Handlers, _: &Element| Some("[Svg Image]".into()))
    .build();
assert_eq!("[Svg Image]", converter.convert("<svg></svg>").unwrap());
```

### Tables

```rust
use htmd::convert;

let html = r#"
<table>
    <thead>
        <tr>
            <th>Language</th>
            <th>Type</th>
            <th>Year</th>
        </tr>
    </thead>
    <tbody>
        <tr>
            <td>Rust</td>
            <td>Systems</td>
            <td>2010</td>
        </tr>
        <tr>
            <td>Python</td>
            <td>Interpreted</td>
            <td>1991</td>
        </tr>
    </tbody>
</table>
"#;

println!("{}", convert(html).unwrap());
// Output:
// | Language | Type        | Year |
// | -------- | ----------- | ---- |
// | Rust     | Systems     | 2010 |
// | Python   | Interpreted | 1991 |
```

### Partial conversions

```rust
use htmd::HtmlToMarkdown;

let html = "<html><head><title>Page Title</title></head><body><h1>Hello</h1></body></html>";
let converter = HtmlToMarkdown::new();
let tree = converter.html_to_tree(html).unwrap();
let body = tree.root().find(|n| n.tag_name() == Some("body")).unwrap();

assert_eq!("# Hello", converter.convert(&body).unwrap());
```

### Multithreading

You can safely share `HtmlToMarkdown` between multiple threads when only using built-in tag handlers.

```rust
let converter = Arc::new(HtmlToMarkdown::new());

for _ in 0..10 {
    let converter_clone = converter.clone();
    let handle = std::thread::spawn(move || {
        let md = converter_clone.convert("<h1>Hello</h1>").unwrap();
    });
}
```

If you have custom tag handlers that are not stateless, you likely need a thread-safe mechanism. See [AnchorElementHandler](./src/element_handler/anchor.rs) for example.

### Tree storage

[ego-tree](https://github.com/rust-scraper/ego-tree) and [markup5ever_rcdom](https://crates.io/crates/markup5ever_rcdom) are used to build nodes and trees for traversal. The default backend is `ego-tree`, which is faster than `rcdom` and uses less memory. 

To use the `rcdom` backend, explicitly disable the default features and include the `rcdom` feature.

```toml
htmd = { version = "0.6", default-features = false, features = ["rcdom"] }
```

# Documentation

- [options.md](docs/options.md) for conversion options and defaults
- [handlers.md](docs/handlers.md) for instructions on customized conversions
- [migration.md](docs/migration.md) for information on how to migrate from an older version.

# Bindings

- Python: [htmd](https://github.com/lmmx/htmd) by [@lmmx](https://github.com/lmmx)
- Elixir: [htmd](https://github.com/kasvith/htmd) by [@kasvith](https://github.com/kasvith)

# Credits

- [turndown.js](https://github.com/mixmark-io/turndown)
- [html5ever](https://github.com/servo/html5ever)

# License

```
Copyright 2024 letmutex

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

    http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
```
