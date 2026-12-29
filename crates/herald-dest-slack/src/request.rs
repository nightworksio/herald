use herald_core::Declined;

use crate::slack::{SLACK, Slack};

/// Why Slack cannot take a step.
pub(crate) const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: SLACK,
        what,
    }
}

/// Why an incoming webhook cannot take a step.
pub(crate) const fn webhook_cannot(what: &'static str) -> Declined {
    Declined::WebhookCannot {
        platform: SLACK,
        what,
    }
}

/// Whether `user` is written as a Slack user id, so it can be mentioned.
pub(crate) fn user_id(user: &str) -> bool {
    user.strip_prefix(['U', 'W']).is_some_and(|rest| {
        rest.len() >= 2
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
    })
}

/// The route's channel, which a bot needs.
pub(crate) fn channel(slack: &Slack) -> Result<&str, Declined> {
    slack
        .route
        .channel
        .as_deref()
        .filter(|channel| !channel.is_empty())
        .ok_or(Declined::NoChannel { platform: SLACK })
}
