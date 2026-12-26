//! Lunarlight's chat oracle over herald's markups: whether a converted text
//! could mention anyone or link anywhere it does not show.

use lunarlight_markdown::chat::inert::{check, check_literal};

use crate::{Markup, Symbols, Text};

/// Why `text`, converted to `markup`, is not inert.
pub(crate) fn inert(text: &Text, markup: Markup) -> Result<(), String> {
    check(text, &markup.spelled(Symbols::DEFAULT).profile())
}

/// Why `text`, shown literally in `markup`, could be read as anything but
/// its letters.
pub(crate) fn literal_inert(text: &Text, markup: Markup) -> Result<(), String> {
    check_literal(text, &markup.spelled(Symbols::DEFAULT).profile())
}
