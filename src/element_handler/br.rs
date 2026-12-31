use crate::{
    element_handler::{Element, HandlerResult, Handlers, element_util::serialize_if_extra_attrs},
    options::{BrStyle, TranslationMode},
    util::node::is_inside_code,
};

pub(super) fn br_handler(handlers: &dyn Handlers, element: &Element) -> Option<HandlerResult> {
    serialize_if_extra_attrs!(
        handlers,
        element,
        // In faithful mode, only emit `<br>`, not one of the problematic CommonMark encodings.
        if handlers.options().translation_mode == TranslationMode::Faithful {
            -1
        } else {
            0
        }
    );

    // Code holds literal text, so the marker of a hard line break would show there.
    if element.context.literal && is_inside_code(element.node) {
        return Some("\n".into());
    }

    match handlers.options().br_style {
        BrStyle::TwoSpaces => Some("  \n".into()),
        BrStyle::Backslash => Some("\\\n".into()),
    }
}
