use herald_core::{Announcement, Button, Wording, safe_url};
use lunarlight_chat::{Button as Pressed, Error, Post, Vendor};

/// `announcement` as Lunarlight posts it: its title, or its project where
/// its title is blank, and its Markdown uncut. A destination adds its link,
/// its buttons, its mentions and, where it reads its posts back, its marks.
///
/// # Errors
///
/// Where neither its title nor its project says anything.
pub fn post(announcement: &Announcement) -> Result<Post, Error> {
    let title = announcement.title.plain();
    let title = if title.trim().is_empty() {
        &announcement.project
    } else {
        title
    };
    Post::new(title, &announcement.markdown)
}

/// `url` as a post's link and its buttons take it: its scheme in lowercase
/// and every byte that could end a Markdown link or open markup
/// percent-encoded.
#[must_use]
pub fn web(url: &str) -> String {
    let safe = safe_url(url);
    match safe.split_once(':') {
        Some((scheme, rest)) => format!("{}:{rest}", scheme.to_ascii_lowercase()),
        None => safe,
    }
}

/// `post` leading to `url`: as it is written, or as [`web`] writes it where
/// a post's link may not hold it as it is.
///
/// # Errors
///
/// Where `url` is not a web address either way.
pub fn leading(post: Post, url: &str) -> Result<Post, Error> {
    post.clone().link(url).or_else(|_| post.link(&web(url)))
}

/// The button to `link`, where one of `vendor`'s may lead there: to its URL
/// as it is written, or as [`web`] writes it.
fn button(link: &Button, wording: &Wording, vendor: Vendor) -> Option<Pressed> {
    let label = link.label(wording);
    let most = vendor.most_button_url().unwrap_or(usize::MAX);
    Pressed::link(label, &link.url)
        .or_else(|_| Pressed::link(label, &web(&link.url)))
        .ok()
        .filter(|button| button.url().is_none_or(|url| url.chars().count() <= most))
}

/// `post` with a button to each of `links`, labelled as `wording` words
/// them, and each link past the `room` buttons it has, or that no button of
/// `vendor`'s may lead to, shown in its footer.
#[must_use]
pub fn linked(
    post: Post,
    links: &[Button],
    wording: &Wording,
    (vendor, room): (Vendor, usize),
) -> Post {
    let mut post = post;
    let mut shown = Vec::new();
    for link in links {
        match button(link, wording, vendor) {
            Some(button) if post.buttons().len() < room => post = post.button(button),
            _ => shown.push(format!("<{}>", web(&link.url))),
        }
    }
    if shown.is_empty() {
        post
    } else {
        post.footer(&shown.join("\n\n"))
    }
}

#[cfg(test)]
mod tests;
