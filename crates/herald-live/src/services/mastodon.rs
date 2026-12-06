//! Mastodon: a test status by `herald doctor --online --post`, and an
//! announcement replied to, edited and withdrawn, each read back through
//! the server's API as the account.

use serde_json::Value;

use crate::check::{Check, Failure, cleaned, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, Action, Stamp, announce, marker, notes};
use crate::herald::{Given, Herald, Place};
use crate::http::Api;
use crate::wait::{SETTLE, eventually};

/// The server's base URL, such as `https://mastodon.social`.
pub(crate) const SERVER: &str = "HERALD_LIVE_MASTODON_SERVER";
/// The account's access token, granted `write:statuses`, `read:statuses`
/// and `read:accounts`.
pub(crate) const TOKEN: &str = "HERALD_LIVE_MASTODON_TOKEN";

/// How many paragraphs the notes hold: more than one status takes, so the
/// rest are replies, and few enough to stay inside the server's limit on
/// deleting statuses.
const PARAGRAPHS: usize = 3;
/// How many of the account's newest statuses are read back.
const READ: &str = "40";

pub(crate) const CHECKS: &[Check] = &[
    Check {
        name: "mastodon::doctor_posts_a_test_status",
        needs: &[SERVER, TOKEN],
        run: doctor_posts,
    },
    Check {
        name: "mastodon::an_announcement_is_replied_to_edited_and_withdrawn",
        needs: &[SERVER, TOKEN],
        run: announcement,
    },
];

/// The server's API, as the account.
struct Account {
    api: Api,
    id: String,
}

impl Account {
    fn of(env: &Env) -> Result<(Self, Secret), Failure> {
        let token = env.secret(TOKEN)?;
        let api = Api::new(&format!(
            "{}/api/v1",
            env.var(SERVER)?.trim_end_matches('/')
        ))?
        .bearer(token.expose())?;
        let me = api.get("/accounts/verify_credentials", &[])?.ok()?.json()?;
        let id = text(&me, "/id").to_owned();
        ensure(!id.is_empty(), || {
            "the server named the account no id".to_owned()
        })?;
        Ok((Self { api, id }, token))
    }

    /// The newest status holding `word`, once it is posted.
    fn posted(&self, word: &str) -> Result<Value, Failure> {
        eventually(SETTLE, &format!("a status holding {word}"), || {
            let statuses = self
                .api
                .get(
                    &format!("/accounts/{}/statuses", self.id),
                    &[("limit", READ)],
                )?
                .ok()?
                .json()?;
            Ok(statuses.as_array().and_then(|statuses| {
                statuses
                    .iter()
                    .find(|status| {
                        text(status, "/content").contains(word)
                            && status
                                .pointer("/in_reply_to_id")
                                .is_some_and(Value::is_null)
                    })
                    .cloned()
            }))
        })
    }

    /// The status `id`, or `None` where the server answers 404.
    fn status(&self, id: &str) -> Result<Option<Value>, Failure> {
        let answer = self.api.get(&format!("/statuses/{id}"), &[])?;
        if answer.status == 404 {
            return Ok(None);
        }
        answer.ok()?.json().map(Some)
    }

    /// The replies below the status `id`.
    fn replies(&self, id: &str) -> Result<Vec<Value>, Failure> {
        let context = self
            .api
            .get(&format!("/statuses/{id}/context"), &[])?
            .ok()?
            .json()?;
        Ok(context
            .pointer("/descendants")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// The account's status `id` deleted; one already gone is no failure.
    fn delete(&self, id: &str) -> Result<(), Failure> {
        let answer = self.api.delete(&format!("/statuses/{id}"))?;
        if answer.status == 404 {
            return Ok(());
        }
        answer.ok().map(|_| ())
    }
}

fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn config(env: &Env, route: &str, extra: &str) -> Result<String, Failure> {
    Ok(events::config(
        &events::records(),
        &format!(
            "kind = \"mastodon\"\nserver = \"{}\"\ntoken = {{ secret = \"{TOKEN}\" }}\n",
            env.var(SERVER)?
        ),
        route,
        &format!("visibility = \"private\"\n{extra}"),
    ))
}

fn doctor_posts(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (account, token) = Account::of(env)?;
    let stamp = Stamp::new();
    let route = stamp.word();
    let place = Place::new(&config(env, &route, "")?)?;
    let marker = marker(&stamp);
    herald
        .run(
            &place,
            &["doctor", "--online", "--post"],
            &[Given::secret(&token), Given::secret(&marker)],
        )?
        .succeeded("doctor --online --post")?;
    let posted = account.posted(&route)?;
    account.delete(text(&posted, "/id"))
}

fn announcement(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let (account, token) = Account::of(env)?;
    let stamp = Stamp::new();
    let word = stamp.word();
    let extra =
        "thread = { name = \"{{ event.title }}\" }\nedits = \"release\"\nwithdraw = \"delete\"\n";
    let place = Place::new(&config(env, &word, extra)?)?;
    let marker = marker(&stamp);
    let given = [Given::secret(&token), Given::secret(&marker)];
    announce(
        &herald,
        &place,
        (&stamp, Action::Published, &notes("First", PARAGRAPHS)),
        &given,
    )?;
    let post = text(&account.posted(&word)?, "/id").to_owned();
    let checked = (|| {
        let last = format!("First {} word", PARAGRAPHS - 1);
        eventually(SETTLE, "the notes' last paragraph in a reply", || {
            Ok(account
                .replies(&post)?
                .iter()
                .any(|reply| text(reply, "/content").contains(&last))
                .then_some(()))
        })?;
        announce(
            &herald,
            &place,
            (&stamp, Action::Edited, &notes("Edited", 1)),
            &given,
        )?;
        eventually(SETTLE, "the edited notes in the status", || {
            Ok(account
                .status(&post)?
                .filter(|status| text(status, "/content").contains("Edited 0 word"))
                .map(|_| ()))
        })?;
        announce(&herald, &place, (&stamp, Action::Deleted, ""), &given)?;
        ensure(account.status(&post)?.is_none(), || {
            format!("the status {post} is still there after the release was deleted")
        })
    })();
    cleaned(checked, || {
        if account.status(&post)?.is_some() {
            for reply in account.replies(&post)? {
                account.delete(text(&reply, "/id"))?;
            }
        }
        account.delete(&post)
    })
}
