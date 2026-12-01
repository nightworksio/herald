# ADR-0111: A GitLab source approves as herald's bot by default, for a confirmed press by a person holding the role

**Status:** Accepted; supersedes in part [ADR-0109](0109-a-gitlab-source-approves-as-the-person-by-an-api-sign-in-revoked-after-the-one-call-or-by-a-stored-approve-token.md) decision 1, whose default it replaces; the credential, the presser's least role and the committer refusal (decisions 2 and 3) and the refusal where no credential is given (decision 4) are defaults pending the owner
**Date:** 2026-11-30

## Context

Under [ADR-0109](0109-a-gitlab-source-approves-as-the-person-by-an-api-sign-in-revoked-after-the-one-call-or-by-a-stored-approve-token.md)
decision 1, a GitLab source that does not say `approve = "as-person"`
answers Review with the merge request's page and writes nothing. The owner
decided that Review on GitLab approves as herald. GitLab approves a merge
request with `POST /projects/:id/merge_requests/:iid/approve`, `sha` the
head, and answers with the approval state, whose `approved_by` names each
approver's username
([merge request approvals API](https://docs.gitlab.com/api/merge_request_approvals/)),
and `GET /projects/:id/merge_requests/:iid/approvals` names in
`approved_by` every user who approved it, "regardless of whether their
approvals satisfy an approval rule".
GitLab creates a bot user for each project access token and makes it a
member of the project
([project access tokens](https://docs.gitlab.com/user/project/settings/project_access_tokens/)),
and a member's role, inherited or invited through ancestor groups
included, is read by `GET /projects/:id/members/all/:user_id`, Developer
being access level 30
([project members API](https://docs.gitlab.com/api/project_members/)).
The pages read name no rule on whether an approval rule counts a bot
user's or an access token's approval. The source's `write` credential is
kept to re-running alone ([ADR-0068](0068-an-operator-signed-in-at-the-forge-re-runs-a-planned-job-once.md)).

## Decision

1. **`approve = "as-herald"`, GitLab's default.** On a GitLab source,
   `approve` absent means `"as-herald"`; `"page"` opens the merge
   request's page and `"as-person"` keeps ADR-0109 and ADR-0110.
   `"as-herald"` on GitHub or Forgejo is refused, and their default stays
   `"page"`.
2. **The bot's token, `approve_bot`.** `approve_bot = { token = { secret
   }, least }` names the token herald approves with: a project or group
   access token, or a bot user's personal access token, with the `api`
   scope, of an account holding the Developer role or above on the
   project; enterprise and self-managed hosts are the source's `api`. It
   is never the source's `token` or `write`, so `write` stays limited to
   re-running. `approve_bot` is refused on GitHub and Forgejo and where
   `approve` is not `"as-herald"`. `least` is the least role the presser
   must hold: `"maintain"` (GitLab's Maintainer) where absent, a default
   pending the owner. GitLab shows the bot, not the person, as the
   approver, so by default only a person trusted with the project's
   settings makes the bot approve; `least = "write"` lets Developers.
3. **The press.** The presser is the person the operator names for the
   press's verified chat identity (ADR-0098 decision 3). A Review press is
   answered with what will happen and a Confirm button; the Confirm press,
   with the source's read credential, reads the merge request and refuses,
   making no call, where it is not open, its head is not the offer's, the
   presser opened it, or GitLab names no author for it; reads the presser's account by username and
   their role on the project and refuses below `least`; where
   `approve_bot.committers` is true, the default pending the owner, reads
   the names on the merge request's commits and refuses where one is the
   presser's GitLab name, or where it has 100 commits or more; reads the bot's
   user with its token and the bot's role on the project and refuses
   below Developer; reads who approved the merge request and refuses where
   GitLab names the presser, who approved in their own name already, or
   the bot, which approved already for an earlier press. It then marks the
   offer pressed and approves with `sha` the offer's head, and refuses
   where the answer's `approved_by` does not name the bot. The bot's
   approval only ever follows such a press, and one press adds at most one
   approval. Every read that fails refuses the press.
7. **Stated limits.** GitLab's commits API names each commit's author and
   committer by name and email, not by account, so a commit the presser
   made under another name is not caught; herald matches the name GitLab
   lists for the presser's account. herald does not read whether the
   presser is an eligible approver under the project's approval rules;
   how GitLab's rules treat the bot is part of the unknown in decision 5.
   doctor and the settings reference say both.
6. **Whom each approval was for.** GitLab names the bot as the approver;
   herald's activity record keeps each press with the presser's login and
   its answer (ADR-0099), and the line the press tells in the post's thread
   names the presser where the route has it say who pressed (ADR-0108). herald writes no comment on the merge
   request for it: herald puts no comment on the forge to stand for a
   person (ADR-0098 decision 6).
4. **No bot token.** Where Approve acts as herald and `approve_bot` is
   absent, every Review press is refused, naming the fix: give
   `approve_bot`, or set `approve = "page"`. doctor reports a mistake for
   each such source a route offers Review on.
5. **Approval rules.** Whether GitLab counts the bot's approval towards a
   project's approval rules is not known until tried; the settings
   reference, doctor and this record say so, and checking it on one merge
   request is a manual step before relying on it. Operators decide whether
   the bot counts. Where it counts, a press adds one approval for its
   person and never more; a person who approves in their own name after
   the bot approved for them adds a second, which herald cannot stop, so a
   project that requires approvals from separate people should not count
   the bot.

## Alternatives

| Option | Why not |
|--------|---------|
| **The source's `write` credential approves** | ADR-0068 keeps it to re-running alone; a stolen write credential would approve too. Offered to the owner as a choice. |
| **The read `token` approves** | It would no longer be read-only. Offered to the owner as a choice. |
| **No bot token: open the page, as before** | The owner chose approving as herald; a source that cannot is told so, and `approve = "page"` keeps the page. Offered to the owner as a choice. |
| **The bot approves at the Review press** | A stray press would approve; a Confirm press approves. |
| **Committers allowed by default** | A person who added commits would get an approval of their own work through the bot; refusing by default prevents that, and `committers = false` allows it. |
| **Matching commits by email** | GitLab lists no person's private email to the read credential, and ADR-0098 decision 3 matches no email. |
| **`least` defaulting to `"write"`** | The bot's approval does not show the person on GitLab; the higher role is the default until the owner decides. |
| **A comment on the merge request naming the person** | herald puts no comment on the forge to stand for a person; the activity record names them. |
| **The presser's role read with the bot's token** | The read credential reads every role herald checks; the bot's token is used for its own user and the one call alone. |

## Consequences

| Threat | What holds |
|--------|------------|
| Someone else's press | Only the press the operator maps to a person, whose role GitLab names as `least` or above, makes the bot approve |
| A stray press | A Confirm press before the call |
| A presser approving their own merge request | Refused where GitLab names them its author, or names no author |
| A presser who added commits | Refused where a commit names their GitLab name, by default; a commit under another name is not caught |
| A presser who is no eligible approver | Not checked: a stated limit |
| One person yielding two approvals | Refused where GitLab names the presser or the bot among the approvers already; a later approval in the person's own name is not stopped |
| The bot's token taken | It holds `api` for the bot account alone; give that account Developer on the projects herald approves on and nothing more |
| An approval rule not counting the bot | Not known until tried; a manual check |

## Related

- [ADR-0109](0109-a-gitlab-source-approves-as-the-person-by-an-api-sign-in-revoked-after-the-one-call-or-by-a-stored-approve-token.md): the modes as the person; decision 1 superseded in part here
- [ADR-0110](0110-a-person-s-gitlab-approve-token-is-handed-over-on-a-one-time-page-bound-to-their-press-sealed-under-the-source-s-approve-key-and-used-for-their-confirmed-press-alone.md): the stored-token mode
- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): offers, people and presses
- [ADR-0068](0068-an-operator-signed-in-at-the-forge-re-runs-a-planned-job-once.md): the write credential re-runs alone
