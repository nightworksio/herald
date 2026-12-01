# ADR-0109: A GitLab source approves as the person by an api sign-in revoked after the one call, or by a stored Approve token

**Status:** Accepted; supersedes in part [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md) decision 7, whose GitLab modes it settles; decisions 3 and 4 extended by [ADR-0110](0110-a-person-s-gitlab-approve-token-is-handed-over-on-a-one-time-page-bound-to-their-press-sealed-under-the-source-s-approve-key-and-used-for-their-confirmed-press-alone.md), which builds the stored-token mode; decision 1 superseded in part by [ADR-0111](0111-a-gitlab-source-approves-as-herald-s-bot-by-default-for-a-confirmed-press-by-a-person-holding-the-role.md), under which a GitLab source that sets no `approve` approves as herald's bot
**Date:** 2026-11-30

## Context

[ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md)
decision 7 names two ways a GitLab source's Approve could act as the
person, `stored-token` and `sign-in`, and leaves open where a stored token
is sealed, who may make herald use it, how it is revoked, whether the
sign-in may hold the `api` scope and whether herald revokes that token, and
how a token's lifetime is read; nothing of either was built. A GitLab
OAuth token is revoked at `/oauth/revoke`
([OAuth 2.0 identity provider API](https://docs.gitlab.com/api/oauth2/)),
which herald already calls for an operator's read-only sign-in
(ADR-0068). A fine-grained personal access token reads its own
`expires_at` only where it also holds "Personal Access Token: Read", which
reads the metadata of the person's other tokens too.

## Decision

1. **A setting chooses the mode, off by default, never both.** Where a
   GitLab source does not say `approve = "as-person"`, Review opens the
   merge request's page and herald writes nothing (ADR-0098 decision 6).
   The operator turns on one mode; a source naming both is refused.
2. **`sign-in`: `approve = "as-person"` with `approve_sign_in`.**
   `approve_sign_in = { client_id }` names a GitLab application of its own,
   with the device flow turned on and the `api` scope alone; `web` and
   `least` read as on GitHub, `least = "write"` being GitLab's Developer
   role, and the client id is never `sign_in`'s.
   - Scope: the sign-in asks for `api`, and herald refuses the token,
     making no call, unless GitLab's `/oauth/token/info` names `api` and no
     other scope. `api` reaches everything the person may do through
     GitLab's API; the settings reference and doctor say so.
   - Lifetime: the token is held in memory for the one approval, never
     stored, sealed, logged or put in an offer, and revoked at GitLab's
     `/oauth/revoke` right after the step, whether it was taken or
     refused, a token GitLab names no expiry for included. Where the
     revocation fails, the press's answer to the log says so, or for a
     token refused for naming no expiry the refusal itself, and the token
     lasts until GitLab expires it or the person revokes it.
   - Checks before use, each refusing with no call made: GitLab's token
     answer names an expiry; the token holds `api` alone; the signed-in
     username is the presser's `[people]` login; the merge request is
     open, its head is the offer's, GitLab names its author, and the
     presser did not open it; the presser's role holds `least`.
   - The call: `POST /projects/:id/merge_requests/:iid/approve` with
     `sha` the offer's head, as ADR-0098 decision 7 names it.
3. **`stored-token`, built after `sign-in`.** Each person's fine-grained
   personal access token, "Merge Request: Approve" on the chosen projects,
   is sealed in herald's store under a key drawn from the operator's
   secrets, never kept in the store; herald uses it only for a press its
   person's verified chat identity makes; it is revoked by the person in
   GitLab or deleted by a herald command. By default the token holds
   Approve alone and herald reads no expiry; an operator may turn on an
   expiry check, which requires "Personal Access Token: Read" as well, and
   herald then reads the token's `expires_at` when it is stored and at
   doctor and refuses one that has expired. How far ahead of the end the
   expiry check warns is a setting, 14 days where absent, as the owner
   decided (ADR-0110).
4. **A stored token is handed over on a one-time page, by default.** A
   person hands herald their token on a page of herald's own server,
   opened from a button that only that person's press reveals, bound to
   their offer and expiring with it; the token never passes through chat
   or the operator. A setting may choose instead an operator command
   reading the token from standard input. A direct message to the bot,
   sealed on receipt and deleted where the platform lets a bot delete it,
   is not offered: herald takes no direct message (ADR-0110).

## Alternatives

| Option | Why not |
|--------|---------|
| **GitHub alone approves as the person** | The owner chose a setting offering both GitLab modes. |
| **The `api` token kept until GitLab expires it** | It reaches everything the person may do through the API; revoking it right after the call ends that reach. |
| **Both modes on at once** | Two paths to the person's approval for one press, each with its own risk; one setting names one. |
| **A direct message to the bot** | The platform keeps the token until the bot deletes it, and herald takes no direct message (ADR-0110). |
| **An operator command by default** | The operator would handle every person's token; a setting offers it. |
| **A stored token's expiry read always** | It needs "Personal Access Token: Read", which reads the metadata of the person's other tokens; the owner made it an operator's choice. |

## Consequences

| Threat | What holds |
|--------|------------|
| A person's `api` token taken from herald | Held in memory for one call, revoked at GitLab right after it |
| A token wider than `api` | Refused before any call, by the scopes GitLab names for it |
| The revocation failing | Logged with the press; the token lasts until GitLab expires it |
| A store that leaks (stored-token) | Sealed tokens, readable only with the key from the operator's secrets |

## Related

- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): approving as the person; decision 7 superseded in part here
- [ADR-0068](0068-an-operator-signed-in-at-the-forge-re-runs-a-planned-job-once.md): the device flow and revocation at GitLab
- [ADR-0110](0110-a-person-s-gitlab-approve-token-is-handed-over-on-a-one-time-page-bound-to-their-press-sealed-under-the-source-s-approve-key-and-used-for-their-confirmed-press-alone.md): the stored-token mode built; decisions 3 and 4 extended
- [ADR-0106](0106-a-press-s-sign-in-is-sealed-under-its-destination-s-credential-a-post-offers-queue-and-dequeue-and-a-matrix-command-is-answered-in-its-post-s-thread.md): a press's sign-in sealed while it waits
