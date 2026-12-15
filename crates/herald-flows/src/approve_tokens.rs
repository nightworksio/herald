//! Each person's GitLab Approve token, kept sealed under its source's
//! approve key and bound to the source and the person: stored from the
//! hand-over page or the operator's standard input, opened for that
//! person's confirmed press alone, and deleted (ADR-0110).

use herald_config::Config;
use herald_core::{ApproveToken, ApproveTokenKey, SourceName};
use herald_kinds::{TokenApprover, TokenApproving};
use herald_ports::{Actions, Written, opened_with, sealed_with};
use jiff::Timestamp;
use lunarlight_crypto::{Sealer, Sealing};
use lunarlight_http::DynHttp;
use lunarlight_secret::{DynSecrets, Secret};

/// What a stored Approve token is sealed for.
const PURPOSE: &str = "herald approve token";

/// The most characters a token handed over may hold.
const LONGEST: usize = 255;

/// What a stored Approve token is named as in herald's memory.
const NAMED: &str = "the person's Approve token";

/// Why a token handed over is refused where it is not one.
pub const UNSHAPED: &str = "that is not a token: give the one GitLab showed you once, a single word of at most 255 visible characters";

/// Why a source is refused where it takes no stored Approve token.
pub const UNTOKENED: &str =
    "the source approves with no stored token; give it approve = \"as-person\" and approve_token";

/// Why a token is refused where the run reaches no source it is for.
const UNREACHED: &str =
    "this run reaches no such source, so no token for it can be checked or stored";

/// Why a person is refused where `[people]` names nobody by that name.
pub const UNPEOPLED: &str = "[people] names nobody by that name";

/// A source of `config` that takes stored Approve tokens, and what approves
/// with them, reading with `read`.
///
/// # Errors
///
/// Where `config` has no source `name`, or it takes no stored token.
pub fn approver(
    config: &Config,
    name: &SourceName,
    read: Option<herald_kinds::Credential>,
) -> Result<std::sync::Arc<dyn TokenApprover>, String> {
    config
        .sources
        .get(name)
        .ok_or_else(|| format!("no source is named \"{}\"", name.as_str()))?
        .token_approver(read)
        .ok_or_else(|| UNTOKENED.to_owned())
}

/// The credential the source `name` of `connected` reads its forge with,
/// where the run prepared it and it names one.
pub(crate) fn read_of<H>(
    connected: &crate::Connected<H>,
    name: &SourceName,
) -> Option<herald_kinds::Credential> {
    connected
        .sources
        .iter()
        .find(|(prepared, _)| prepared.name == *name)
        .and_then(|(prepared, _)| prepared.read.clone())
}

/// The record key of `person`'s token on the source `name` of `config`.
///
/// # Errors
///
/// Where `[people]` names no `person`.
pub fn key_of(config: &Config, name: &SourceName, person: &str) -> Result<ApproveTokenKey, String> {
    if !config.people.0.contains_key(person) {
        return Err(UNPEOPLED.to_owned());
    }
    Ok(ApproveTokenKey {
        source: name.as_str().to_owned(),
        person: person.to_owned(),
    })
}

/// The secret `approving` seals every token under, read through `secrets`.
async fn sealing_key(
    secrets: &dyn DynSecrets,
    approving: &TokenApproving,
) -> Result<Secret<String>, String> {
    secrets
        .get_boxed(&approving.key.secret)
        .await
        .map_err(|error| format!("the source's approve key could not be read: {error}"))
}

/// `given` trimmed, where it is one word of visible characters no longer
/// than [`LONGEST`].
///
/// # Errors
///
/// Where it is not.
pub fn shaped(given: &str) -> Result<Secret<String>, String> {
    let token = given.trim();
    if token.is_empty()
        || token.len() > LONGEST
        || !token.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(UNSHAPED.to_owned());
    }
    Ok(Secret::named(NAMED, token))
}

/// What storing a token reaches: the store's actions, the signer, the
/// host's secrets, and the source's API.
pub(crate) struct Keeping<'a, A, G> {
    /// The store's actions.
    pub(crate) actions: &'a A,
    /// What seals the token.
    pub(crate) signer: &'a G,
    /// The host's secrets, holding the source's approve key.
    pub(crate) secrets: &'a dyn DynSecrets,
    /// A connection reaching the source's API alone.
    pub(crate) api: &'a dyn DynHttp,
}

/// When a token ends and whose it is, where its source reads them.
pub(crate) type Held = (Option<Timestamp>, Option<u64>);

/// What GitLab says of `token` where `approver`'s source reads it: when it
/// ends, where the source reads its end, and the id of the user it is of,
/// where the source reads its user or its end, held to the person known as
/// `login` at `now`.
///
/// # Errors
///
/// Where it could not be asked; or, spent, where GitLab says the token no
/// longer works, has ended, names no owner, or is of another user than
/// `login`.
pub(crate) async fn owned(
    approver: &dyn TokenApprover,
    (api, token): (&dyn DynHttp, &Secret<String>),
    login: &str,
    now: Timestamp,
) -> Result<Held, Unowned> {
    let approving = approver.approving();
    let unasked = |unpolled: herald_kinds::Unpolled| Unowned {
        why: unpolled.into_reason(),
        spent: false,
    };
    let spent = |why: String| Unowned { why, spent: true };
    let lifetime = if approving.expiry {
        Some(approver.lifetime(api, token).await.map_err(unasked)?)
    } else {
        None
    };
    if let Some(lifetime) = lifetime {
        if !lifetime.active {
            return Err(spent("GitLab says the token no longer works".to_owned()));
        }
        if let Some(ends) = lifetime.expires.filter(|ends| *ends <= now) {
            return Err(spent(format!("GitLab says the token ended at {ends}")));
        }
    }
    let user = if approving.whose {
        Some(approver.user(api, token).await.map_err(unasked)?)
    } else if let Some(lifetime) = lifetime {
        let owner = lifetime.owner.ok_or_else(|| {
            spent(
                "GitLab names no user the token is of, so herald cannot hold it to you".to_owned(),
            )
        })?;
        Some((owner, approver.username(api, owner).await.map_err(unasked)?))
    } else {
        None
    };
    if let Some((_, username)) = &user
        && !username.eq_ignore_ascii_case(login)
    {
        return Err(spent(format!(
            "GitLab says the token is {username}'s, not {login}'s, and herald keeps no one's token for another"
        )));
    }
    Ok((
        lifetime.and_then(|lifetime| lifetime.expires),
        user.map(|(id, _)| id),
    ))
}

/// Why a token is not held to its person, and whether that spends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unowned {
    /// Why, in plain words.
    pub(crate) why: String,
    /// Whether GitLab's word ends its use: it no longer works, has ended,
    /// or is not the person's.
    pub(crate) spent: bool,
}

/// The login `[people]` names `key`'s person by on `host`.
///
/// # Errors
///
/// Where it names none.
pub(crate) fn login_of(
    config: &Config,
    key: &ApproveTokenKey,
    host: &str,
) -> Result<String, String> {
    config
        .people
        .0
        .get(&key.person)
        .and_then(|person| person.forge.get(host))
        .cloned()
        .ok_or_else(|| format!("[people.{}] names no login on {host}", key.person))
}

/// `token` stored sealed as `key`'s, the person known as `login`, at `now`,
/// over any kept before; where `approver` reads a token's user or end,
/// first held to `login` by GitLab's word of whose it is, and its end and
/// owner kept with it: when it ends, where it does.
///
/// # Errors
///
/// Where GitLab says it no longer works, has ended or is another user's,
/// it could not be asked, the key could not be read, or the record could
/// not be written.
pub(crate) async fn store<A: Actions, G: Sealer>(
    keeping: &Keeping<'_, A, G>,
    approver: &dyn TokenApprover,
    (key, token, login): (&ApproveTokenKey, &Secret<String>, &str),
    now: Timestamp,
) -> Result<Option<Timestamp>, String> {
    let (expires, owner) = owned(approver, (keeping.api, token), login, now)
        .await
        .map_err(|unowned| unowned.why)?;
    let secret = sealing_key(keeping.secrets, approver.approving()).await?;
    let bound = ApproveToken::bound(key, owner);
    let sealing = Sealing::new(PURPOSE, bound.as_bytes());
    let sealed = sealed_with(keeping.signer, &secret, sealing, token.expose().as_bytes())
        .await
        .map_err(|error| format!("the token could not be sealed: {error}"))?;
    let record = ApproveToken::new(key.clone(), &sealed, now, (expires, owner));
    let kept = keeping
        .actions
        .approve_token(key)
        .await
        .map_err(|error| format!("the stored token could not be read: {error}"))?;
    match keeping
        .actions
        .put_approve_token(&record, kept.map(|kept| kept.version))
        .await
    {
        Ok(Written::Written(_)) => Ok(expires),
        Ok(Written::Conflict) => Err("another hand-over stored a token first".to_owned()),
        Err(error) => Err(format!("the token could not be stored: {error}")),
    }
}

/// The token `record` keeps, opened with the source's approve key.
///
/// # Errors
///
/// Where the key could not be read, or the record does not open under it
/// for its source and person.
pub async fn opened<G: Sealer>(
    (signer, secrets): (&G, &dyn DynSecrets),
    approving: &TokenApproving,
    record: &ApproveToken,
) -> Result<Secret<String>, String> {
    let secret = sealing_key(secrets, approving).await?;
    let bound = ApproveToken::bound(&record.key, record.owner);
    let sealing = Sealing::new(PURPOSE, bound.as_bytes());
    let sealed = record
        .sealed_bytes()
        .ok_or("the stored token is not sealed as herald seals")?;
    let opened = opened_with(signer, &secret, sealing, &sealed)
        .await
        .map_err(|error| format!("the stored token does not open: {error}"))?;
    let token = std::str::from_utf8(opened.expose())
        .map(str::to_owned)
        .map_err(|_| "the stored token opens to no text")?;
    Ok(Secret::named(NAMED, token))
}

/// What the operator's command did with a person's Approve token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handed {
    /// It was stored, ending when GitLab says, where the source reads that.
    Stored(Option<Timestamp>),
    /// Any it kept was deleted.
    Deleted,
}

/// What `herald approve-token` does for `person` on the source `name`
/// through `serving`: `token` stored, where one is given, or else the one
/// kept deleted.
///
/// # Errors
///
/// Where the source takes no stored token, `[people]` names no `person`,
/// the store keeps no actions, the host reads no approve key, or storing or
/// deleting failed.
pub async fn by_operator<S, C, G, V, H, P, K>(
    serving: &crate::Serving<'_, S, C, G, V, H, P, K>,
    (name, person): (&SourceName, &str),
    token: Option<&Secret<String>>,
) -> Result<Handed, String>
where
    S: herald_ports::Store,
    C: lunarlight_clock::Clock,
    G: Sealer,
    H: lunarlight_http::Http,
{
    let approver = approver(serving.config, name, read_of(serving.connected, name))?;
    let key = key_of(serving.config, name, person)?;
    let login = login_of(serving.config, &key, &approver.host())?;
    let actions = serving
        .ports
        .store
        .actions()
        .ok_or("the store keeps no actions, so it keeps no Approve token")?;
    let Some(token) = token else {
        actions
            .forget_approve_token(&key)
            .await
            .map_err(|error| format!("the token could not be deleted: {error}"))?;
        return Ok(Handed::Deleted);
    };
    let pressing = serving
        .pressing
        .ok_or("this host reads no secret a token could be sealed under")?;
    let api = serving
        .connected
        .sources
        .iter()
        .find(|(prepared, _)| prepared.name == *name)
        .map(|(_, http)| http)
        .ok_or(UNREACHED)?;
    let keeping = Keeping {
        actions,
        signer: serving.ports.signer,
        secrets: pressing.secrets,
        api,
    };
    let now = serving.ports.clock.now();
    store(&keeping, approver.as_ref(), (&key, token, &login), now)
        .await
        .map(Handed::Stored)
}

/// What doctor finds of each stored token on a source of `serving`'s config
/// that reads a token's end: a note where one ends within the source's
/// warning, a mistake where GitLab says one no longer works or has ended,
/// or where it could not be read or asked after.
pub async fn doctored<S, C, G, V, H, P, K>(
    serving: &crate::Serving<'_, S, C, G, V, H, P, K>,
) -> crate::Findings
where
    S: herald_ports::Store,
    C: lunarlight_clock::Clock,
    G: Sealer,
    H: lunarlight_http::Http,
{
    let mut findings = crate::Findings::default();
    let (Some(actions), Some(pressing)) = (serving.ports.store.actions(), serving.pressing) else {
        return findings;
    };
    let now = serving.ports.clock.now();
    for (prepared, api) in &serving.connected.sources {
        let Some(approver) = serving
            .config
            .sources
            .get(&prepared.name)
            .and_then(|source| source.token_approver(prepared.read.clone()))
            .filter(|approver| approver.approving().expiry)
        else {
            continue;
        };
        for person in serving.config.people.0.keys() {
            let key = ApproveTokenKey {
                source: prepared.name.as_str().to_owned(),
                person: person.clone(),
            };
            let said = |what: &str| format!("{person}'s Approve token for {}: {what}", key.source);
            let record = match actions.approve_token(&key).await {
                Ok(Some(record)) => record.value,
                Ok(None) => continue,
                Err(error) => {
                    findings
                        .mistakes
                        .push(said(&format!("it could not be read: {error}")));
                    continue;
                }
            };
            let lifetime = match opened(
                (serving.ports.signer, pressing.secrets),
                approver.approving(),
                &record,
            )
            .await
            {
                Ok(token) => approver
                    .lifetime(api, &token)
                    .await
                    .map_err(herald_kinds::Unpolled::into_reason),
                Err(why) => Err(why),
            };
            match lifetime {
                Err(why) => findings.mistakes.push(said(&why)),
                Ok(lifetime) if !lifetime.active => findings.mistakes.push(said(
                    "GitLab says it no longer works; they hand over a new one",
                )),
                Ok(lifetime) => match lifetime.expires {
                    Some(ends) if ends <= now => findings.mistakes.push(said(&format!(
                        "it ended at {ends}; they hand over a new one"
                    ))),
                    Some(ends) if ends.duration_since(now) <= approver.approving().warn => {
                        findings.notes.push(said(&format!("it ends at {ends}")));
                    }
                    _ => {}
                },
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_handed_over_is_one_trimmed_word_of_at_most_255_visible_characters() {
        let longest = "a".repeat(LONGEST);
        assert_eq!(
            shaped(&format!(" {longest}\n")).map(|token| token.expose().len()),
            Ok(LONGEST)
        );
        for given in [
            String::new(),
            " \n".to_owned(),
            "a".repeat(LONGEST + 1),
            "two words".to_owned(),
            "tab\tbed".to_owned(),
            "ünicode".to_owned(),
        ] {
            assert_eq!(shaped(&given).err(), Some(UNSHAPED.to_owned()));
        }
    }
}
