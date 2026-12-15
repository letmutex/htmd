# Options

## `Options` Reference

| Field | Type / Variants | Default | Notes |
| --- | --- | --- | --- |
| `heading_style` | `HeadingStyle`: `Atx`, `Setex` | `Atx` | `Setex` applies to `h1`/`h2` when representable; `h3`–`h6`, empty headings, and HTML-block-starting content fall back to ATX. |
| `hr_style` | `HrStyle`: `Asterisks` (`* * *`), `Dashes` (`- - -`), `Underscores` (`_ _ _`) | `Asterisks` | Thematic break (`<hr>`) syntax. |
| `br_style` | `BrStyle`: `TwoSpaces`, `Backslash` | `TwoSpaces` | Line break (`<br>`) encoding. Ignored in `Faithful` mode (always `<br>`). |
| `link_style` | `LinkStyle`: `Inlined`, `InlinedPreferAutolinks`, `Referenced` | `Inlined` | `InlinedPreferAutolinks` uses `<url>` when link text equals the URL and there is no title. |
| `link_reference_style` | `LinkReferenceStyle`: `Full` (`[t][1]`), `Collapsed` (`[t][]`), `Shortcut` (`[t]`) | `Full` | Used only when `link_style` is `Referenced`. |
| `code_block_style` | `CodeBlockStyle`: `Fenced`, `Indented` | `Fenced` | Code block format. |
| `code_block_fence` | `CodeBlockFence`: `Backticks` (```` ``` ````), `Tildes` (`~~~`) | `Backticks` | Used only when `code_block_style` is `Fenced`. |
| `bullet_list_marker` | `BulletListMarker`: `Asterisk` (`*`), `Dash` (`-`) | `Asterisk` | Unordered list item marker. |
| `ul_bullet_spacing` | `u8` | `3` | Spaces between bullet marker and content. Clamped to `1..=4`. |
| `ol_number_spacing` | `u8` | `2` | Spaces after `.` on the widest-numbered item. Clamped to `1..=4`. |
| `preformatted_code` | `bool` | `false` | Preserve whitespace inside inline `<code>`. |
| `pad_table_cells` | `bool` | `true` | Pad Markdown table cells to align columns. |
| `bare_pre_as_code_block` | `bool` | `false` | Convert block-level `<pre>` without `<code>` to a code block. Ignored in `Faithful` mode. |
| `nesting_depth_limit` | `NestingDepthLimit`: `Unlimited`, `Error(usize)`, or `Omit(usize)` | `Unlimited` | Reject excessive nesting or omit deeper subtrees during conversion. |
| `translation_mode` | `TranslationMode`: `Pure`, `Faithful` | `Pure` | `Pure` always translates to Markdown; `Faithful` preserves raw HTML when attributes or structure cannot be represented in Markdown. |

## Parser Option

Set directly on `HtmlToMarkdownBuilder`:

- `scripting_enabled(bool)` (default: `true`): When `true`, `<noscript>` content is parsed as raw text; when `false`, it is parsed as normal HTML DOM.
