//! The one-time page a person hands herald their GitLab Approve token on:
//! reached only by the address their Review press showed them, served with
//! no script and nothing cached, framed or referred, and spent by its first
//! post naming no origin but herald's, before the token it carries is read
//! (ADR-0110).

use herald_core::{Offer, OfferId, allowed, digest, media, same, status};
use herald_ports::{Actions, Clock, Http, Keyring, Signer, Store, Verifier, Version, Written};

use super::replies::{Answered, missing, refusal, replied, unmethodical};
use super::{Inbound, Serving};
use crate::approve_tokens::{Keeping, approver, login_of, shaped, store};

/// The headers every reply of the page carries.
const GUARDED: [(&str, &str); 4] = [
    ("cache-control", "no-store"),
    ("referrer-policy", "no-referrer"),
    ("x-content-type-options", "nosniff"),
    (
        "content-security-policy",
        "default-src 'none'; form-action 'self'; frame-ancestors 'none'",
    ),
];

/// The page that takes a token.
const FORM: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>Hand herald your GitLab Approve token</title></head>
<body><h1>Hand herald your GitLab Approve token</h1>
<p>This page takes the token of {person} for the source {source}.</p>
<p>Make a fine-grained personal access token at GitLab holding Merge Request: Approve on the projects you choose{whose}{also}, and give it here. herald keeps it sealed and uses it only when you press Review and confirm. This page takes one token.</p>
<form method="post"><label>Token <input type="password" name="token" autocomplete="off" required></label> <button type="submit">Hand it over</button></form>
</body></html>
"#;

/// What the page's form says a token holds beside Approve where its source
/// reads a token's user.
const WHOSE: &str = ", User: Read";

/// What the page's form says a token holds beside Approve where its source
/// reads a token's end.
const ALSO: &str = ", Personal Access Token: Read";

/// The page once the token is kept.
const KEPT: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>herald keeps your token</title></head>
<body><p>herald keeps your token sealed. Press Review on the post again to approve.</p></body></html>
"#;

/// The page where a token could not be kept, before the reason.
const UNKEPT: &str = r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><title>herald kept no token</title></head>
<body><p>herald kept no token: "#;

/// What [`UNKEPT`] ends with.
const UNKEPT_END: &str = "</p></body></html>\n";

/// What a request names that no hand-over waits at.
const NO_PAGE: &str = "such page";

/// `html` as the page answers with it, `status`.
fn page(status: u16, html: impl Into<Vec<u8>>) -> Answered {
    replied(status, media::HTML, html)
}

/// `answered` carrying the headers every reply of the page carries.
fn guarded(mut answered: Answered) -> Answered {
    answered.reply.headers.extend(
        GUARDED
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    answered
}

/// `text` with the characters HTML reads escaped.
fn escaped(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&#39;".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

/// A hand-over waiting at an address: its offer, as read at its version,
/// and the id of the presser it waits for.
struct Waiting {
    offer: Offer,
    version: Version,
    user: String,
}

/// The hand-over `rest`, the path after the page's prefix, names: an
/// unexpired offer keeping the digest of its capability for a presser.
async fn waiting<S: Store, C: Clock, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    rest: &str,
) -> Option<Waiting> {
    let (id, capability) = rest.split_once('/')?;
    let id = OfferId::parse(id)?;
    let kept = serving.ports.store.actions()?.offer(&id).await.ok()??;
    if kept.value.expires <= serving.ports.clock.now() {
        return None;
    }
    let sought = digest(capability);
    let user = kept
        .value
        .handing
        .iter()
        .find(|(_, kept)| same(kept.as_bytes(), sought.as_bytes()))
        .map(|(user, _)| user.clone())?;
    Some(Waiting {
        offer: kept.value,
        version: kept.version,
        user,
    })
}

/// The reply to `method` on `rest`, the path after the hand-over prefix,
/// every one carrying the page's guarded headers.
pub(super) async fn handed<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    method: &str,
    rest: &str,
    inbound: &Inbound<'_>,
) -> Answered
where
    S: Store,
    C: Clock,
    G: Signer,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    guarded(handing(serving, method, rest, inbound).await)
}

/// What the page answers `method` at `rest` with, before its headers.
async fn handing<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    method: &str,
    rest: &str,
    inbound: &Inbound<'_>,
) -> Answered
where
    S: Store,
    C: Clock,
    G: Signer,
    V: Verifier,
    H: Http,
    P: Http,
    K: Keyring,
{
    let Some(waiting) = waiting(serving, rest).await else {
        return missing(NO_PAGE);
    };
    match method {
        "GET" => {
            let source = waiting.offer.target.source.as_ref();
            let approving = source
                .and_then(|name| approver(serving.config, name, None).ok())
                .map(|approver| approver.approving().clone());
            let whose = approving.as_ref().is_some_and(|approving| approving.whose);
            let expiry = approving.as_ref().is_some_and(|approving| approving.expiry);
            let person = serving
                .config
                .people
                .on(&waiting.offer.destination, &waiting.user)
                .map_or("", |(name, _)| name);
            let form = FORM
                .replace("{person}", &escaped(person))
                .replace(
                    "{source}",
                    &escaped(source.map_or("", |name| name.as_str())),
                )
                .replace("{whose}", if whose { WHOSE } else { "" })
                .replace("{also}", if expiry { ALSO } else { "" });
            page(status::OK, form)
        }
        "POST" => posted(serving, waiting, inbound).await,
        _ => unmethodical(allowed::GET_POST),
    }
}

/// The scheme, host and port of `url`, as an `Origin` header names them.
fn origin_of(url: &str) -> Option<String> {
    herald_core::Address::parse(url).map(|address| address.origin())
}

/// The token a post to the page carries, stored for the person the
/// hand-over waits for, once the hand-over is spent.
async fn posted<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    mut waiting: Waiting,
    inbound: &Inbound<'_>,
) -> Answered
where
    S: Store,
    C: Clock,
    G: Signer,
    H: Http,
{
    let own = serving.config.server.url.as_deref().and_then(origin_of);
    if let Some(origin) = inbound.header("origin")
        && own.as_deref() != Some(origin)
    {
        return refusal(
            status::FORBIDDEN,
            "a hand-over was posted from another origin than herald's",
        );
    }
    let (Some(actions), Some(pressing)) = (serving.ports.store.actions(), serving.pressing) else {
        return missing(NO_PAGE);
    };
    let offer = &mut waiting.offer;
    offer.handing.remove(&waiting.user);
    match actions.put_offer(offer, Some(waiting.version)).await {
        Ok(Written::Written(_)) => {}
        Ok(Written::Conflict) => return missing(NO_PAGE),
        Err(error) => {
            return refusal(
                status::SERVER_ERROR,
                format!("a hand-over could not be spent: {error}"),
            );
        }
    }
    let given = herald_core::handed_token(inbound.body).unwrap_or_default();
    let token = match shaped(&given) {
        Ok(token) => token,
        Err(why) => return unkept(status::BAD_REQUEST, &why),
    };
    let person = serving
        .config
        .people
        .on(&offer.destination, &waiting.user)
        .map(|(name, _)| name.to_owned());
    let (Some(person), Some(name)) = (person, offer.target.source.as_ref()) else {
        return unkept(
            status::UNPROCESSABLE,
            "the operator no longer names you, or the post's source is gone",
        );
    };
    let read = crate::approve_tokens::read_of(serving.connected, name);
    let approver = match approver(serving.config, name, read) {
        Ok(approver) => approver,
        Err(why) => return unkept(status::UNPROCESSABLE, &why),
    };
    let Some(api) = serving
        .connected
        .sources
        .iter()
        .find(|(prepared, _)| prepared.name == *name)
        .map(|(_, http)| http)
    else {
        return unkept(status::UNPROCESSABLE, "the post's source is gone");
    };
    let key = herald_core::ApproveTokenKey {
        source: name.as_str().to_owned(),
        person,
    };
    let keeping = Keeping {
        actions,
        signer: serving.ports.signer,
        secrets: pressing.secrets,
        api,
    };
    let now = serving.ports.clock.now();
    let login = match login_of(serving.config, &key, &offer.target.host) {
        Ok(login) => login,
        Err(why) => return unkept(status::UNPROCESSABLE, &why),
    };
    match store(&keeping, approver.as_ref(), (&key, &token, &login), now).await {
        Ok(_) => page(status::OK, KEPT),
        Err(why) => unkept(status::UNPROCESSABLE, &why),
    }
}

/// The page saying no token was kept, for `why`, answered `status`.
fn unkept(status: u16, why: &str) -> Answered {
    page(status, format!("{UNKEPT}{}{UNKEPT_END}", escaped(why)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reason_shown_on_the_page_reads_as_text_alone() {
        assert_eq!(
            escaped("a & <b> \"c\" 'd'"),
            "a &amp; &lt;b&gt; &quot;c&quot; &#39;d&#39;"
        );
    }
}
