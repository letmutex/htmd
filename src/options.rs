/// The HTML to Markdown converting options.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub heading_style: HeadingStyle,
    pub hr_style: HrStyle,
    pub br_style: BrStyle,
    pub link_style: LinkStyle,
    pub link_reference_style: LinkReferenceStyle,
    pub code_block_style: CodeBlockStyle,
    pub code_block_fence: CodeBlockFence,
    pub bullet_list_marker: BulletListMarker,
    /// The number of spaces between the bullet character and the content.
    /// Values outside 1 through 4 are clamped to that range, per CommonMark
    /// requirements.
    pub ul_bullet_spacing: u8,
    /// The number of spaces between the period character and the content of
    /// the list's widest-numbered item. Values outside 1 through 4 are clamped
    /// to that range, per CommonMark requirements.
    pub ol_number_spacing: u8,
    /// If true, the whitespace in inline `<code>` tags will be preserved.
    pub preformatted_code: bool,
    /// If true, table cells are padded to the width of their column, so the
    /// columns line up in the Markdown source.
    pub pad_table_cells: bool,
    /// If true, bare `<pre>` elements in a block context (not wrapping a
    /// `<code>` code block or nested inside `<pre>`/`<code>`) are converted to
    /// code blocks.
    ///
    /// When in `TranslationMode::Faithful`, this is ignored.
    pub bare_pre_as_code_block: bool,
    /// Limit element nesting during conversion of the parsed DOM.
    ///
    /// For `<p>a<strong>b</strong>c</p>`, converting the string or parsed tree
    /// counts the implicit `<html>` and `<body>`, so `<p>` and `<strong>` are at
    /// depths 3 and 4. Converting the `<p>` node puts them at depths 1 and 2.
    /// Text does not count toward depth.
    ///
    /// Outputs for the string or tree and the `<p>` node, respectively:
    ///
    /// - `Omit(1)` produces empty string and `ac`.
    /// - `Omit(3)` produces `ac` and `a**b**c`.
    /// - `Error(2)` produces InvalidData error and `a**b**c`.
    /// - `Unlimited` produces `a**b**c` for both.
    pub nesting_depth_limit: NestingDepthLimit,
    pub translation_mode: TranslationMode,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            heading_style: HeadingStyle::Atx,
            hr_style: HrStyle::Asterisks,
            br_style: BrStyle::TwoSpaces,
            link_style: LinkStyle::Inlined,
            link_reference_style: LinkReferenceStyle::Full,
            code_block_style: CodeBlockStyle::Fenced,
            code_block_fence: CodeBlockFence::Backticks,
            bullet_list_marker: BulletListMarker::Asterisk,
            ul_bullet_spacing: 3,
            ol_number_spacing: 2,
            preformatted_code: false,
            pad_table_cells: true,
            bare_pre_as_code_block: false,
            nesting_depth_limit: NestingDepthLimit::Unlimited,
            translation_mode: TranslationMode::Pure,
        }
    }
}

/// How to write headings. `HeadingStyle::Setex` is a preference, not a
/// guarantee: some HTML can only be encoded using ATX.
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum HeadingStyle {
    Atx,
    Setex,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum HrStyle {
    /// `- - -`
    Dashes,
    /// `* * *`
    Asterisks,
    /// `_ _ _`
    Underscores,
}

/// The Markdown encoding of a line break.
///
/// When in `TranslationMode::Faithful`, this is ignored; in this mode,
/// `<br>` is always translated as `<br>`.
#[derive(PartialEq, Debug, Clone, Copy)]
pub enum BrStyle {
    TwoSpaces,
    Backslash,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum CodeBlockStyle {
    Indented,
    Fenced,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum CodeBlockFence {
    /// Wrap code with `~~~`
    Tildes,
    /// Wrap code with ` ``` `
    Backticks,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum BulletListMarker {
    /// List items will start with `*`
    Asterisk,
    /// List items will start with `-`
    Dash,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum LinkStyle {
    Inlined,
    /// Will convert links whose text is the URL to
    /// [Autolinks](https://spec.commonmark.org/0.31.2/#autolink) where one can
    /// hold that URL and the link has no title; see the links section of
    /// `translation_approach.md`.
    InlinedPreferAutolinks,
    Referenced,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum LinkReferenceStyle {
    Full,
    Collapsed,
    Shortcut,
}

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum TranslationMode {
    /// In pure translation mode, always translate HTML to Markdown, even when
    /// that translation drops attributes in the HTML.
    Pure,
    /// In faithful translation mode, preserve the original HTML by embedding
    /// HTML tags as necessary to ensure that translation back to HTML produces
    /// an (almost) identical result.
    Faithful,
}

/// Limit element nesting relative to the conversion root.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum NestingDepthLimit {
    /// Impose no additional limit during conversion.
    #[default]
    Unlimited,
    /// Return [`std::io::ErrorKind::InvalidData`] before running handlers if any element exceeds the limit.
    Error(usize),
    /// Skip each element beyond the limit and its entire subtree.
    Omit(usize),
}
