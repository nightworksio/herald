//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Name, Says, Whole};

/// A member is now subscribed to project.
pub(crate) fn subscribed(project: &str) -> Message<'_> {
    let english = format!("You will be mentioned when {project} announces a release.");
    Message::new("chat.subscribed", english)
        .public("project", project)
}

/// A member was subscribed to project already.
pub(crate) fn already_subscribed(project: &str) -> Message<'_> {
    let english = format!("You are already mentioned when {project} announces a release.");
    Message::new("chat.already_subscribed", english)
        .public("project", project)
}

/// A member is no longer subscribed to project.
pub(crate) fn unsubscribed(project: &str) -> Message<'_> {
    let english = format!("You will no longer be mentioned when {project} announces a release.");
    Message::new("chat.unsubscribed", english)
        .public("project", project)
}

/// A member was not subscribed to project.
pub(crate) fn not_subscribed(project: &str) -> Message<'_> {
    let english = format!("You are not mentioned when {project} announces a release.");
    Message::new("chat.not_subscribed", english)
        .public("project", project)
}

/// Subscribing to project is not offered where it was asked.
pub(crate) fn unoffered(project: &str) -> Message<'_> {
    let english = format!("Subscribing to {project} is not offered here.");
    Message::new("chat.unoffered", english)
        .public("project", project)
}

/// Nothing has been announced where a command was given.
pub(crate) const fn nothing() -> Message<'static> {
    Message::plain("chat.nothing", "Nothing has been announced here yet.")
}

/// More than one of projects is announced there.
pub(crate) fn many(projects: &str) -> Message<'_> {
    let english = format!("More than one project is announced here; name one of {projects}.");
    Message::new("chat.many", english)
        .public("projects", projects)
}

/// named is not announced there; projects are.
pub(crate) fn unknown<'m>(named: &'m str, projects: &'m str) -> Message<'m> {
    let english = format!("{named} is not announced here; name one of {projects}.");
    Message::new("chat.unknown", english)
        .public("named", named)
        .public("projects", projects)
}

/// command is not answered there.
pub(crate) fn disabled(command: Name) -> Message<'static> {
    let english = format!("The command {command} is not answered here.");
    Message::new("chat.disabled", english)
        .public("command", command)
}

/// herald could not answer.
pub(crate) const fn unavailable() -> Message<'static> {
    Message::plain("chat.unavailable", "herald could not answer just now; try again later.")
}

/// changelog found no notes.
pub(crate) const fn no_notes() -> Message<'static> {
    Message::plain("chat.no_notes", "No notes were announced.")
}

/// The link to the release, after changelog's notes. At most 75 characters.
pub(crate) const fn release_link() -> Message<'static> {
    Message::plain("chat.release_link", "Release")
}

/// The link to the changelog, after changelog's notes. At most 75 characters.
pub(crate) const fn changelog_link() -> Message<'static> {
    Message::plain("chat.changelog_link", "Changelog")
}

/// The button to a feed's entry. At most 75 characters.
pub(crate) const fn entry_link() -> Message<'static> {
    Message::plain("chat.entry_link", "Read")
}

/// What subscribe does, as a destination lists it. At most 100 characters.
pub(crate) const fn describe_subscribe() -> Message<'static> {
    Message::plain("chat.describe_subscribe", "Be mentioned when a project announces a release")
}

/// What unsubscribe does. At most 100 characters.
pub(crate) const fn describe_unsubscribe() -> Message<'static> {
    Message::plain("chat.describe_unsubscribe", "Stop being mentioned when a project announces a release")
}

/// What latest does. At most 100 characters.
pub(crate) const fn describe_latest() -> Message<'static> {
    Message::plain("chat.describe_latest", "Show what a project announced last")
}

/// What changelog does. At most 100 characters.
pub(crate) const fn describe_changelog() -> Message<'static> {
    Message::plain("chat.describe_changelog", "Show the notes of what a project announced last")
}

/// What the group of commands does, where they are grouped. At most 100 characters.
pub(crate) const fn describe_group() -> Message<'static> {
    Message::plain("chat.describe_group", "Ask herald about the projects it announces")
}

/// What a command's project option names. At most 100 characters.
pub(crate) const fn describe_project() -> Message<'static> {
    Message::plain("chat.describe_project", "The project, where more than one is announced here")
}

/// What a command's share option does. At most 100 characters.
pub(crate) const fn describe_share() -> Message<'static> {
    Message::plain("chat.describe_share", "Show the answer to the channel")
}

/// The label of a post's subscribe button. At most 75 characters.
pub(crate) const fn subscribe_button() -> Message<'static> {
    Message::plain("chat.subscribe_button", "Subscribe")
}

/// What a press of the subscribe button is answered with at once, where the destination shows it to the member and herald's answer follows.
pub(crate) const fn pressed() -> Message<'static> {
    Message::plain("chat.pressed", "herald is on it; its answer follows in this conversation.")
}

/// The label each mention of a subscriber shows, where the destination writes one: Microsoft Teams. At most 32 characters: letters, digits, spaces, . and - alone.
pub(crate) const fn mentioned() -> Message<'static> {
    Message::plain("chat.mentioned", "subscriber")
}

/// Why a member was given a project's role, as an audit log records it.
pub(crate) const fn audit_subscribed() -> Message<'static> {
    Message::plain("chat.audit_subscribed", "Subscribed through herald")
}

/// Why a member's role was taken away, as an audit log records it.
pub(crate) const fn audit_unsubscribed() -> Message<'static> {
    Message::plain("chat.audit_unsubscribed", "Unsubscribed through herald")
}

/// The title of the test message herald doctor --post sends.
pub(crate) const fn test_title() -> Message<'static> {
    Message::plain("chat.test_title", "herald test message")
}

/// The text of the test message herald doctor --post sends to route.
pub(crate) fn test_body(route: &str) -> Message<'_> {
    let english = format!("herald doctor --post sent this to check that the route {route} reaches here. It announces nothing.");
    Message::new("chat.test_body", english)
        .public("route", route)
}

/// The label of a post's button that opens its pull request's review page. At most 75 characters.
pub(crate) const fn review_button() -> Message<'static> {
    Message::plain("chat.review_button", "Review")
}

/// What a press of the review button is answered with: the pull request repository#number and its review page.
pub(crate) fn review<'m>(repository: &'m str, number: impl Into<Whole>, page: &'m str) -> Message<'m> {
    let number: Whole = number.into();
    let english = format!("Review [{repository}#{number}]({page}) on its forge.");
    Message::new("chat.review", english)
        .public("repository", repository)
        .public("number", number)
        .public("page", page)
}

/// Why a presser herald does not know on the forge forge is refused.
pub(crate) fn unpeopled(forge: &str) -> Message<'_> {
    let english = format!("herald does not know who you are on {forge}; ask the operator to add you.");
    Message::new("chat.unpeopled", english)
        .public("forge", forge)
}

/// Why a press that does not reach its offer is refused, its reason said.
pub(crate) fn unpressed(reason: &dyn Says) -> Message<'_> {
    let english = format!("This button does nothing now: {reason}.");
    Message::new("chat.unpressed", english)
        .public("reason", reason.said())
}

/// The label of a post's button that re-runs a re-run plan's job. At most 75 characters.
pub(crate) const fn rerun_button() -> Message<'static> {
    Message::plain("chat.rerun_button", "Re-run")
}

/// The label of a post's button that snoozes its pull request's nudges for lasts, in words. At most 75 characters.
pub(crate) fn snooze_button(lasts: &dyn Says) -> Message<'_> {
    let english = format!("Snooze {lasts}");
    Message::new("chat.snooze_button", english)
        .public("lasts", lasts.said())
}

/// The label of a post's button that adds its pull request to a merge queue. At most 75 characters.
pub(crate) const fn queue_button() -> Message<'static> {
    Message::plain("chat.queue_button", "Queue")
}

/// The label of a post's button that takes its pull request out of a merge queue. At most 75 characters.
pub(crate) const fn dequeue_button() -> Message<'static> {
    Message::plain("chat.dequeue_button", "Dequeue")
}

/// The label of the button that confirms a press. At most 75 characters.
pub(crate) const fn confirm_button() -> Message<'static> {
    Message::plain("chat.confirm_button", "Confirm")
}

/// The label of the button of a confirm dialog that does nothing. At most 75 characters.
pub(crate) const fn cancel_button() -> Message<'static> {
    Message::plain("chat.cancel_button", "Cancel")
}

/// The label of the button a presser presses once signed in. At most 75 characters.
pub(crate) const fn done_button() -> Message<'static> {
    Message::plain("chat.done_button", "Done")
}

/// The title of a platform's confirm dialog. At most 75 characters.
pub(crate) const fn confirm_title() -> Message<'static> {
    Message::plain("chat.confirm_title", "Act on the forge?")
}

/// What a press of Re-run will do: re-run the job job.
pub(crate) fn rerun_will(job: &str) -> Message<'_> {
    let english = format!("re-run its failed job {job} once");
    Message::new("chat.rerun_will", english)
        .public("job", job)
}

/// What a press of Snooze will do: snooze its nudges for lasts.
pub(crate) fn snooze_will(lasts: &dyn Says) -> Message<'_> {
    let english = format!("snooze its nudges for {lasts}");
    Message::new("chat.snooze_will", english)
        .public("lasts", lasts.said())
}

/// What a press of Queue will do.
pub(crate) const fn queue_will() -> Message<'static> {
    Message::plain("chat.queue_will", "add it to the merge queue")
}

/// What a press of Dequeue will do.
pub(crate) const fn dequeue_will() -> Message<'static> {
    Message::plain("chat.dequeue_will", "take it out of the merge queue")
}

/// What a press of Review will do where its source approves as the person.
pub(crate) const fn approve_will() -> Message<'static> {
    Message::plain("chat.approve_will", "approve it in your name")
}

/// What a press will do to the pull request repository#number at the head head: will.
pub(crate) fn acting<'m>(repository: &'m str, number: impl Into<Whole>, head: &'m str, will: &'m dyn Says) -> Message<'m> {
    let number: Whole = number.into();
    let english = if head.is_empty() {
        format!("{repository}#{number}: herald will {will}.")
    } else {
        format!("{repository}#{number} at {head}: herald will {will}.")
    };
    Message::new("chat.acting", english)
        .public("repository", repository)
        .public("number", number)
        .public("head", head)
        .public("will", will.said())
}

/// How a presser signs in: at page with code, within lasts.
pub(crate) fn sign_in<'m>(page: &'m str, code: &'m str, lasts: &'m dyn Says) -> Message<'m> {
    let english = format!("Sign in at {page} with the code {code} within {lasts}, then press Done.");
    Message::new("chat.sign_in", english)
        .public("page", page)
        .public("code", code)
        .public("lasts", lasts.said())
}

/// Why a Done press is refused where the presser has not finished signing in.
pub(crate) const fn unfinished() -> Message<'static> {
    Message::plain("chat.unfinished", "You have not finished signing in yet; finish, then press Done again.")
}

/// Why a Done press is refused where no sign-in of the presser is kept.
pub(crate) const fn unsigned() -> Message<'static> {
    Message::plain("chat.unsigned", "No sign-in of yours is in hand; press the post's button again.")
}

/// Why a press is refused where the presser signed in as login, not as the person the operator names.
pub(crate) fn differs(login: &str) -> Message<'_> {
    let english = format!("You signed in as {login}, not as the person herald knows you as; nothing was done.");
    Message::new("chat.differs", english)
        .public("login", login)
}

/// Why a press is refused where its offer was taken in hand already.
pub(crate) const fn in_hand() -> Message<'static> {
    Message::plain("chat.in_hand", "This was pressed already, and its work is in hand.")
}

/// Why a press did nothing: reason.
pub(crate) fn refused(reason: &str) -> Message<'_> {
    let english = format!("Nothing was done: {reason}.");
    Message::new("chat.refused", english)
        .public("reason", reason)
}

/// How a presser with no stored Approve token for the source source hands one over at page until until, the token also reading its user where whose and its end where expiry. Merge Request: Approve, User: Read and Personal Access Token: Read are what GitLab calls the permissions. whose and expiry are yes or no.
pub(crate) fn hand_over_page<'m>(source: &'m str, whose: Name, expiry: Name, page: &'m str, until: &'m str) -> Message<'m> {
    let english = if whose.as_str() == "yes" && expiry.as_str() == "yes" {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, User: Read, Personal Access Token: Read, and give it at {page}, which takes one token until {until}; never send it in chat. Then press Review again.")
    } else if whose.as_str() == "yes" {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, User: Read, and give it at {page}, which takes one token until {until}; never send it in chat. Then press Review again.")
    } else if expiry.as_str() == "yes" {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, Personal Access Token: Read, and give it at {page}, which takes one token until {until}; never send it in chat. Then press Review again.")
    } else {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, and give it at {page}, which takes one token until {until}; never send it in chat. Then press Review again.")
    };
    Message::new("chat.hand_over_page", english)
        .public("source", source)
        .public("whose", whose)
        .public("expiry", expiry)
        .public("page", page)
        .public("until", until)
}

/// How a presser with no stored Approve token for the source source has the operator store one for the person person, the token also reading its user where whose and its end where expiry. Merge Request: Approve, User: Read and Personal Access Token: Read are what GitLab calls the permissions. whose and expiry are yes or no.
pub(crate) fn hand_over_operator<'m>(source: &'m str, whose: Name, expiry: Name, person: &'m str) -> Message<'m> {
    let english = if whose.as_str() == "yes" && expiry.as_str() == "yes" {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, User: Read, Personal Access Token: Read, and ask the operator to store it with herald approve-token store --source {source} --person {person}; never send it in chat.")
    } else if whose.as_str() == "yes" {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, User: Read, and ask the operator to store it with herald approve-token store --source {source} --person {person}; never send it in chat.")
    } else if expiry.as_str() == "yes" {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, Personal Access Token: Read, and ask the operator to store it with herald approve-token store --source {source} --person {person}; never send it in chat.")
    } else {
        format!("herald holds no Approve token of yours for {source}. Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose, and ask the operator to store it with herald approve-token store --source {source} --person {person}; never send it in chat.")
    };
    Message::new("chat.hand_over_operator", english)
        .public("source", source)
        .public("whose", whose)
        .public("expiry", expiry)
        .public("person", person)
}

/// Why a stored Approve token was deleted: GitLab named approvers, not the presser, as having approved with it.
pub(crate) fn unowned(approvers: &str) -> Message<'_> {
    let english = format!("GitLab named {approvers} as approving with your stored token, not you, so herald deleted it; revoke it at GitLab and hand over one of your own.");
    Message::new("chat.unowned", english)
        .public("approvers", approvers)
}

/// That the presser's stored Approve token ends at ends.
pub(crate) fn token_ends(ends: &str) -> Message<'_> {
    let english = format!("Your stored Approve token ends at {ends}; hand over a new one before then.");
    Message::new("chat.token_ends", english)
        .public("ends", ends)
}

/// What a press of Re-run did to repository#number.
pub(crate) fn reran<'m>(job: &'m str, repository: &'m str, number: impl Into<Whole>) -> Message<'m> {
    let number: Whole = number.into();
    let english = format!("The job {job} of {repository}#{number} is re-run.");
    Message::new("chat.reran", english)
        .public("job", job)
        .public("repository", repository)
        .public("number", number)
}

/// What a press of Snooze did to repository#number: snoozed until until.
pub(crate) fn snoozed<'m>(repository: &'m str, number: impl Into<Whole>, until: &'m str) -> Message<'m> {
    let number: Whole = number.into();
    let english = format!("The nudges of {repository}#{number} are snoozed until {until}.");
    Message::new("chat.snoozed", english)
        .public("repository", repository)
        .public("number", number)
        .public("until", until)
}

/// What a press of Queue did to repository#number.
pub(crate) fn queued(repository: &str, number: impl Into<Whole>) -> Message<'_> {
    let number: Whole = number.into();
    let english = format!("{repository}#{number} is queued: the merge queue takes it in at its next read.");
    Message::new("chat.queued", english)
        .public("repository", repository)
        .public("number", number)
}

/// What a press of Dequeue did to repository#number.
pub(crate) fn dequeued(repository: &str, number: impl Into<Whole>) -> Message<'_> {
    let number: Whole = number.into();
    let english = format!("{repository}#{number} is dequeued: the merge queue takes it out at its next read.");
    Message::new("chat.dequeued", english)
        .public("repository", repository)
        .public("number", number)
}

/// What a press of Review did to repository#number where its source approves as the person.
pub(crate) fn approved(repository: &str, number: impl Into<Whole>) -> Message<'_> {
    let number: Whole = number.into();
    let english = format!("{repository}#{number} is approved in your name.");
    Message::new("chat.approved", english)
        .public("repository", repository)
        .public("number", number)
}

/// How a post's buttons are pressed where its platform carries none: by a reply to the post giving one of commands.
pub(crate) fn act_commands(commands: &str) -> Message<'_> {
    let english = format!("To act on it, reply to this post with {commands}.");
    Message::new("chat.act_commands", english)
        .public("commands", commands)
}

/// How an answer's button label is pressed where its platform carries none: by a reply to the answer giving command.
pub(crate) fn reply_button<'m>(label: &'m str, command: &'m str) -> Message<'m> {
    let english = format!("To press {label}, reply to this message with {command}.");
    Message::new("chat.reply_button", english)
        .public("label", label)
        .public("command", command)
}

/// The line a press's step is told in: what it did, pressed by.
pub(crate) fn told<'m>(did: &'m dyn Says, by: &'m dyn Says) -> Message<'m> {
    let english = format!("{did} Pressed by {by}.");
    Message::new("chat.told", english)
        .public("did", did.said())
        .public("by", by.said())
}

/// Who pressed, in that line, where it names no login.
pub(crate) const fn someone() -> Message<'static> {
    Message::plain("chat.someone", "a maintainer")
}

/// How long something lasts, within a sentence or on a button, such as 'Snooze 3 days'.
pub(crate) fn lasts_weeks(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.is_one() {
        String::from("a week")
    } else {
        format!("{count} weeks")
    };
    Message::new("chat.lasts.weeks", english)
        .public("count", count)
}

/// How long something lasts, within a sentence or on a button, such as 'Snooze 3 days'.
pub(crate) fn lasts_days(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.is_one() {
        String::from("a day")
    } else {
        format!("{count} days")
    };
    Message::new("chat.lasts.days", english)
        .public("count", count)
}

/// How long something lasts, within a sentence or on a button, such as 'Snooze 3 days'.
pub(crate) fn lasts_hours(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.is_one() {
        String::from("an hour")
    } else {
        format!("{count} hours")
    };
    Message::new("chat.lasts.hours", english)
        .public("count", count)
}

/// How long something lasts, within a sentence or on a button, such as 'Snooze 3 days'.
pub(crate) fn lasts_minutes(count: impl Into<Whole>) -> Message<'static> {
    let count: Whole = count.into();
    let english = if count.is_one() {
        String::from("a minute")
    } else {
        format!("{count} minutes")
    };
    Message::new("chat.lasts.minutes", english)
        .public("count", count)
}

/// Why a pressed button does nothing now, after a colon.
pub(crate) const fn unbound_unknown() -> Message<'static> {
    Message::plain("chat.unbound.unknown", "herald keeps no offer for this button")
}

/// Why a pressed button does nothing now, after a colon.
pub(crate) const fn unbound_destination() -> Message<'static> {
    Message::plain("chat.unbound.destination", "the button was pressed on another destination than its post's")
}

/// Why a pressed button does nothing now, after a colon.
pub(crate) const fn unbound_workspace() -> Message<'static> {
    Message::plain("chat.unbound.workspace", "the button was pressed in another workspace than its post's")
}

/// Why a pressed button does nothing now, after a colon.
pub(crate) const fn unbound_post() -> Message<'static> {
    Message::plain("chat.unbound.post", "the button was pressed on another post than the one it was offered on")
}

/// Why a pressed button does nothing now, after a colon.
pub(crate) const fn unbound_expired() -> Message<'static> {
    Message::plain("chat.unbound.expired", "the offer has ended")
}
