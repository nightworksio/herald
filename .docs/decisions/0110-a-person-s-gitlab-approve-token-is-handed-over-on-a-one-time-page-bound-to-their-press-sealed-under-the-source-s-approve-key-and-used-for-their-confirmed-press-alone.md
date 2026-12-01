# ADR-0110: A person's GitLab Approve token is handed over on a one-time page bound to their press, sealed under the source's approve key, and used for their confirmed press alone

**Status:** Accepted; extends [ADR-0109](0109-a-gitlab-source-approves-as-the-person-by-an-api-sign-in-revoked-after-the-one-call-or-by-a-stored-approve-token.md) decisions 3 and 4, whose `stored-token` mode it builds
**Date:** 2026-11-30

## Context

[ADR-0109](0109-a-gitlab-source-approves-as-the-person-by-an-api-sign-in-revoked-after-the-one-call-or-by-a-stored-approve-token.md)
decides that a GitLab source may approve as the person with their own
fine-grained personal access token, "Merge Request: Approve" on the chosen
projects, sealed in herald's store under a key from the operator's secrets,
used only for a press its person's verified chat identity makes, deleted by
a herald command, and handed over by default on a one-time page of herald's
own server opened from a button only that person's press reveals, bound to
their offer and expiring with it. GitLab's fine-grained token permissions
([fine-grained access tokens, REST](https://docs.gitlab.com/auth/tokens/fine_grained_access_tokens_rest/))
name `POST /projects/:id/merge_requests/:merge_request_iid/approve` under
"Merge Request: Approve", `GET /personal_access_tokens/self` under
"Personal Access Token: Read" and `GET /user` under "User: Read", so a token
holding Approve alone cannot say whose it is or when it expires. The
approval's answer is the merge request's approval state, whose
`approved_by` names each approver's username
([merge request approvals API](https://docs.gitlab.com/api/merge_request_approvals/)).

## Decision

1. **`approve_token` on a GitLab source.** With `approve = "as-person"`,
   `approve_token = { key = "<secret>" }` turns the stored-token mode on in
   place of `approve_sign_in`; a source naming both is refused, and so is
   `approve_token` on GitHub or Forgejo.
   - `key` names a secret of the operator's that every stored token of the
     source is sealed under (AES-256-GCM, its key derived by HKDF-SHA256
     for the purpose `herald approve token`), bound to the source's name
     and the person's `[people]` name, so a sealed token moved to another
     source or person does not open. The key is never kept in the store.
   - `hand_over`: `"page"` where absent, or `"operator"` (decision 3). A
     direct message to the bot, which ADR-0109 decision 4 names as a
     choice, is not offered: herald takes no direct message on any chat
     platform it serves, so there is nothing to receive the token in.
   - `whose`: `true` where absent. The token
     must then also hold "User: Read"; herald reads its user's id and
     username from `GET /user` with the token itself when it is stored and
     right before each approval, refuses to store one that is not of the
     person's `[people]` login on the source's host, binds the sealing to
     that user's id, and deletes a stored one GitLab no longer names the
     person for, approving nothing with it. Where `false`, the token holds
     Approve alone and is checked only after the call (decision 5).
   - `expiry`: `false` where absent. Where `true`, the token must also hold
     "Personal Access Token: Read"; herald reads its `expires_at` and
     `active` from `GET /personal_access_tokens/self` when it is stored, at
     doctor and right before each approval, and refuses or deletes one that
     is inactive or has ended. Where `whose` is `false`, herald holds the
     token to the person by that answer's `user_id` and that user's
     username from `GET /users/:id` with the source's read credential, as
     `whose` does by `GET /user`; one that names no user is refused.
   - `warn`: how long before a stored token's `expires_at` the press's
     answer and doctor say it ends soon, read where `expiry = true`; "14d"
     where absent, as the owner decided.
2. **One record per source and person.** The sealed token is kept in the
   actions store, one record per source and `[people]` name, with when it
   was stored and, where `expiry = true`, when it expires. Nothing else of
   it is kept; a new hand-over replaces it.
3. **The hand-over.**
   - `"page"`: the page names the person and the source it takes a token
     for. A Review press whose presser has no stored token is
     answered, to the presser alone, with a link to
     `<[server] url><base>/hand-over/<offer id>/<capability>`. The
     capability is 32 random bytes in base64url; the offer keeps its
     SHA-256 alone, under the presser's chat id, until the offer expires,
     and a later press replaces it. The page asks for the token in one
     password field and posts it to the same address. Its first post that
     names a kept capability takes the capability off the offer by
     compare-and-set before the token is read, so the address works once.
     A source whose config gives no `[server] url` refuses the press.
   - `"operator"`: the press is answered with the operator command that
     stores the token. `herald approve-token store --source <s> --person <p>`
     reads it from standard input, never from an argument or the
     environment.
   - In every mode `herald approve-token delete --source <s> --person <p>`
     deletes the record, and the person revokes the token at GitLab.
4. **The press.** A Review press on such a source signs in nowhere: the
   presser is the person the operator names for the press's verified chat
   identity. A press with a stored token is answered with what will happen
   and a Confirm button; the Confirm press reads the merge request with the
   source's read credential and refuses, making no call, where it is not
   open, its head is not the offer's, GitLab names no author for it, or
   the presser opened it; where
   `expiry = true` it refuses a token past its `expires_at`. It then opens
   the token, and where `whose` or `expiry` is `true` asks GitLab again
   whose it is and whether it still works (decision 1), and approves with
   `sha` the offer's head. GitLab decides
   whether the person may approve. Where the answer's `approved_by` does not
   name the presser's `[people]` login, herald deletes the record and tells
   the presser the token is not theirs.
5. **The page's threat model.**
   - Who can open it: whoever holds the address, which is shown to the
     presser alone and lasts no longer than their offer. Holding it lets
     one hand over a token for that person on that source and nothing
     else; it reads nothing back.
   - Replay: the first post consumes the capability; a second post, or a
     post after the offer expires, is answered 404 like an unknown address.
   - CSRF: the capability in the address is the only credential and a
     cross-site page does not know it; a post carrying an `Origin` other
     than `[server] url`'s is refused.
   - What it serves: no script; `Cache-Control: no-store`,
     `Referrer-Policy: no-referrer`, `X-Content-Type-Options: nosniff`,
     `Content-Security-Policy: default-src 'none'; form-action 'self';
     frame-ancestors 'none'`.
   - What is logged: the activity record keeps the press as ADR-0098
     decision 10 says; nothing logs the capability, the address or the
     token, and an error names neither.
   - What an operator can read: the sealed record, and with the key secret
     and the store together the token itself. herald offers no command
     that prints it.
   - A token that is not the person's: where `whose` or `expiry` is
     `true` it is refused before it is stored and before each approval, by
     GitLab's word of whose it is. Where both are `false` the token holds
     Approve alone, which reads no identity (`GET /user` needs "User: Read"
     and `GET /personal_access_tokens/self` "Personal Access Token: Read"),
     so herald cannot tell before the first approval; whoever could paste
     another person's token could approve with it at GitLab directly, and
     herald deletes it at that first approval, whose `approved_by` does not
     name the presser. That is why `whose` is on by default.

## Alternatives

| Option | Why not |
|--------|---------|
| **The capability kept in the offer as given** | A store that leaks would hand out working addresses; its SHA-256 alone is kept. |
| **The page consumes the capability on GET** | A chat platform's link preview would spend it before the person opens it. |
| **The owner read only after the first approval, by default** | One approval in the person's name could be made with another person's token before herald could tell; `whose = false` offers it. |
| **"Personal Access Token: Read" required to tell whose a token is** | It reads the metadata of the person's other tokens; "User: Read" reads the person's own profile alone. |
| **A direct message to the bot** | herald takes no direct message on any platform it serves. |
| **A Review press approving at once** | A stray press would approve in the person's name; a Confirm press approves. |
| **The person's role read before the call** | Approve alone reads no membership; GitLab refuses an approval from one who may not give it. |

## Consequences

| Threat | What holds |
|--------|------------|
| A store that leaks | Sealed tokens bound to source and person; capabilities kept as hashes |
| A forwarded or copied hand-over address | Works once, for the presser's own record, until the offer expires |
| Someone else's press | Only the press the operator maps to the person opens their token |
| A stray press | A Confirm press before the call |
| A token that is someone else's | With `whose` (the default) or `expiry`, refused before it is stored and before each approval; with both off, deleted at its first approval, when `approved_by` does not name the presser |

## Related

- [ADR-0109](0109-a-gitlab-source-approves-as-the-person-by-an-api-sign-in-revoked-after-the-one-call-or-by-a-stored-approve-token.md): the modes; decisions 3 and 4 extended here
- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): offers, people and presses
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the activity record
