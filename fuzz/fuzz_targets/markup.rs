//! Whatever text arrives, no markup's conversion of it mentions anyone or
//! links anywhere it does not show, and its literal form is only its letters.

#![no_main]

use herald_core::{Markup, Symbols, Text, convert, literal};
use libfuzzer_sys::fuzz_target;
use lunarlight_markdown::chat::inert;

const MARKUPS: [Markup; 5] = [
    herald_dest_discord::MARKUP,
    herald_dest_slack::MARKUP,
    herald_dest_matrix::MARKUP,
    herald_dest_fediverse::MASTODON_MARKUP,
    herald_dest_teams::MARKUP,
];

fuzz_target!(|text: &str| {
    for markup in MARKUPS {
        let spelled = markup.spelled(Symbols::DEFAULT);
        let converted: Text = convert(text, markup);
        if let Err(problem) = inert::check(&converted, &spelled.profile()) {
            panic!("{markup:?}: {problem}");
        }
        if let Err(problem) = inert::check_literal(&literal(text, markup), &spelled.profile()) {
            panic!("{markup:?} literal: {problem}");
        }
    }
});
