use herald_core::{Markup, Profile, Symbols};
use lunarlight_chat::{Error, Limits, Post, Target, Thread, Vendor};
use lunarlight_markdown::chat::Fault;

/// `profile`'s limits as Lunarlight holds a post to them: its title and
/// its texts, however many messages and mentions it takes, and its text
/// written as itself where its Markdown cannot be read, so a post is cut
/// and never refused for its length.
#[must_use]
pub fn limits(profile: &Profile) -> Limits {
    Limits::new()
        .title(profile.limits.title)
        .first(profile.limits.text)
        .rest(profile.limits.followup)
        .parts(usize::MAX)
        .mentions(usize::MAX)
        .lenient()
}

/// `post` cut into the messages `target` sends, written in `profile`'s
/// markup with its symbols.
///
/// # Errors
///
/// Where a piece that is never cut, such as its title and buttons, is
/// longer than a message, or the markup is not one [`held`].
pub fn cut(target: &Target, post: &Post, profile: &Profile) -> Result<Thread, Error> {
    target.cut_with(post, &profile.markup.spelled(profile.symbols).profile())
}

/// Whether a post to `vendor` may be written in `markup` with `symbols`.
///
/// # Errors
///
/// Which of them it may not, and what may stand in its place.
pub fn held(vendor: Vendor, markup: Markup, symbols: Symbols) -> Result<(), String> {
    markup
        .spelled(symbols)
        .profile()
        .held_to(&vendor.profile())
        .map_err(|fault| match fault {
            Fault::Tasks => unheld("done or todo", vendor, Symbols::DEFAULT.done),
            Fault::Rule => unheld("rule", vendor, Symbols::DEFAULT.rule),
            Fault::Bullet => unheld("bullet", vendor, '•'),
            fault => fault.to_string(),
        })
}

fn unheld(key: &str, vendor: Vendor, instead: char) -> String {
    format!(
        "{key} holds a character that could be read as markup or a word in a {vendor} post; give a symbol, such as \"{instead}\", or \"-\", \"*\", \"+\" or \"_\""
    )
}

#[cfg(test)]
mod tests;
