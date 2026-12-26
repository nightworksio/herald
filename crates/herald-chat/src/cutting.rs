use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use herald_core::{Markup, Profile, Symbols};
use lunarlight_chat::{Error, Limits, Post, Target, Thread, Vendor};
use lunarlight_markdown::chat::Fault;

/// The address a webhook's requests are written to before the webhook's own
/// takes its place: a request shows the webhook's whole URL as its secret's
/// name, and a cut and a preview hold no URL.
pub const UNADDRESSED: &str = "https://webhook.invalid/webhook";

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

/// The last post a destination cut, and its cut. Each message of a post,
/// and how many it has, is asked of the whole cut, so the steps of one post
/// share it. A clone shares what it remembers, which changes no cut, so any
/// two are equal.
#[derive(Clone, Default)]
pub struct Cuts(Arc<Mutex<Option<Last>>>);

struct Last {
    target: Target,
    post: Post,
    profile: Profile,
    thread: Arc<Thread>,
}

impl PartialEq for Cuts {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Cuts {}

impl fmt::Debug for Cuts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cuts").finish_non_exhaustive()
    }
}

impl Cuts {
    /// `post` as [`cut`] cuts it, cut anew only where it, `target` or
    /// `profile` is not the last one's.
    ///
    /// # Errors
    ///
    /// As [`cut`].
    pub fn cut(
        &self,
        target: &Target,
        post: Post,
        profile: &Profile,
    ) -> Result<Arc<Thread>, Error> {
        let mut last = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = last.as_ref()
            && (&last.target, &last.post, &last.profile) == (target, &post, profile)
        {
            return Ok(Arc::clone(&last.thread));
        }
        let thread = Arc::new(cut(target, &post, profile)?);
        *last = Some(Last {
            target: target.clone(),
            post,
            profile: *profile,
            thread: Arc::clone(&thread),
        });
        Ok(thread)
    }
}

/// `post` cut into the messages `target` sends, written in `profile`'s
/// markup with its symbols.
///
/// # Errors
///
/// Where a piece that is never cut, such as its title and buttons, is
/// longer than a message, or the markup is not one [`held`].
fn cut(target: &Target, post: &Post, profile: &Profile) -> Result<Thread, Error> {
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
