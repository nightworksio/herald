# ADR-0126: A poll hears an issue reopened by the state its cursor last listed it in

**Status:** Accepted; supersedes in part [ADR-0053](0053-a-forge-source-announces-its-issues.md) decision 4, under which a reopening came only by webhook
**Date:** 2026-12-05

## Context

Under [ADR-0053](0053-a-forge-source-announces-its-issues.md) decision 4,
a poll of a repository's issues read each issue it listed as its state
said: an open one as its opening, `.../issue/<number>/opened`, and a
closed one as its closing, `.../issue/<number>/closed/<unix seconds>`.
GitHub's, GitLab's and Forgejo's listings name each issue's state and
when it last changed. So an issue seen open,
closed and then reopened was never announced again, as its opening was
already seen; and one first listed closed and later reopened was
announced as opened. A maintainer's triage that took `opened` and
`reopened` from webhooks heard less from herald's poll than from the
webhook it replaced.

A webhook names a reopening `reopened` on GitHub and Forgejo and `reopen`
on GitLab, and herald reads both as the action `reopened`, with the
identity `.../issue/<number>/reopened/<unix seconds>`, dated when the
issue last changed.

## Decision

1. **A poll's cursor keeps the state of each issue it lists.** It keeps
   them in its `ids` under the issue listing's name, `issue`, each as
   `<number>:open` or `<number>:closed`, those of the latest listing
   first in its order, then those kept of the rest, as many as the
   source's `remembered` (500 where absent). A listing that did not
   change keeps them as they were.
2. **What a listed issue did is read against that state.** An issue the
   cursor keeps no state of is read as its state says, as before: open
   as its opening, closed as its closing. One kept closed and listed
   open is reopened: the action `reopened`, dated when it last changed,
   as a webhook dates it. One kept open and listed open did nothing, and
   is no event. A closed one is its closing, dated when it closed, so a
   closing already announced is not announced again.
3. **Each reopening is its own event.** Its identity is
   `.../issue/<number>/reopened/<unix seconds>`, the time it last
   changed, so a second reopening after another closing announces
   again, and a webhook and a poll name one reopening alike where
   nothing changed it in between. The identity keeps ADR-0053's scheme;
   no counter is kept, as a count of reopenings would differ between a
   webhook, which names none, and a poll.
4. **Every forge with a polled issue listing reads it so**: GitHub,
   GitLab and Forgejo, a repository source and each member of an owner
   source alike.
5. **Doctor's note** on a source announcing issues with no webhook names
   what a poll still cannot hear: an issue closed and reopened between
   two polls is listed open as before, so that comes only by webhook.

## Alternatives

| Option | Why not |
|--------|---------|
| **Ask each repository's issue events for `reopened`** | One more request per repository each round, and GitLab and Forgejo name an issue's events apart from its listing in other shapes. |
| **Keep reopenings webhook-only, and have doctor say so** | A polled source would keep announcing a reopened issue first listed closed as opened. |
| **Keep only the issues listed closed** | An issue reopened, announced, and then commented on would be listed open with no state kept, and read as opened again. |
| **Count reopenings in the identity** | A webhook does not count them, so a webhook's and a poll's identities of one reopening would differ and both would announce. |

## Consequences

- A polled source announces `reopened` where a route takes it, so
  `issues.actions = ["reopened"]` and a route matching `action =
  "reopened"` take a poll's reopenings and a webhook's alike.
- An issue first listed closed and later reopened announces `reopened`,
  not `opened`.
- An open issue listed open again, such as one labelled or commented on,
  is not announced again by a poll; one that comes to match
  `issues.labels` only later is not announced as opened then.
- A cursor written before it kept issues' states reads every issue of
  its next listing as before, and keeps their states from then on.
- An issue whose state the cursor no longer keeps, as more than
  `remembered` issues were listed since, reads as one never listed.
- The cursor holds a number and a state for up to `remembered` issues
  of each repository it polls for issues; no title or author is kept.

## Related

- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): what a poll's cursor keeps
- [ADR-0053](0053-a-forge-source-announces-its-issues.md): a forge source announces its issues, decision 4 superseded in part here
- [ADR-0079](0079-a-milestone-is-a-versioned-forge-signal-a-poll-finds-by-following-the-open-ones.md): a poll keeps ids of what it follows in its cursor's `ids`
