# ADR-0124: A rule enters a pull request into a merge queue by the facts herald reads of it, and is judged again before each step

**Status:** Accepted; extends [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md) decisions 3, 5, 6, 11 and 14, [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md) decision 6, [ADR-0078](0078-a-pull-request-s-merge-queue-entry-is-read-with-it-and-rides-its-row-s-visibility.md), [ADR-0055](0055-a-report-announces-a-view-of-open-pull-requests-once-a-window.md)'s bump patterns and [ADR-0092](0092-a-preset-is-shipped-or-local-toml-a-table-adopts-by-name-and-overrides-key-by-key.md)'s `herald:merge-queue-small-team`
**Date:** 2026-12-05

## Context

Under ADR-0087 a pull request enters a merge queue only by a person's
gesture: a label, a comment command, or a chat press (ADR-0098). A
repository whose dependency upgrades are routine still needs a writer to
queue each one. euclid's SPEC §9.3 asks that its green patch and minor
upgrades of its own packages, touching only the manifest and the
lockfile, merge without one.

A bump's title names the package and the version it goes to (ADR-0055),
and Dependabot's commit message carries `updated-dependencies` metadata
naming each package and its `update-type`. The forge marks a GitHub
author's account as a bot (`user.type = "Bot"`); GitLab and Forgejo
mark no such type on a merge or pull request.

## Decision

1. **`enter` is one gesture or a list.** `enter = { label = "..." }`
   still loads; `enter = [{ label = "herald:merge" }, { chat = true },
   { rule = { ... } }]` names several. A list is refused empty, with a
   blank gesture, with one gesture given twice, or with two rules of one
   name.
2. **A rule is a fourth gesture.** `{ rule = { name, authors, bot, bump,
   packages, checks = "green", labels = { any, none }, paths | areas,
   approved, after, forks, not = { ... } } }`. `name` is required, at
   most 128 characters with no padding, and is what the entry's
   `entered_by` names: `rule:<name>`. A rule asks at least one fact, and
   its `not` holds the same facts but `name`, `forks` and `not`, in the
   shape of ADR-0050 decision 6's match and `not`: the rule holds where
   all it asks holds and its `not` does not.
3. **The facts are a closed set.**
   - `authors`: globs the author's login matches one of; `bot`: whether
     the forge marks the account as a bot.
   - `bump`: the sizes taken, of `patch`, `minor` and `major`, read from
     the title by the bump patterns' new `{from}` placeholder and `{to}`,
     or from Dependabot's commit metadata where the title gives no size.
     A grouped bump is its largest member's size; one whose size is
     unknown, or any of whose members' sizes is, is never taken.
   - `packages`: globs every bumped package matches one of; a package
     not read is never taken.
   - `labels`: any of `any` where it names any, and none of `none`.
   - `paths` (every changed path matches one glob) or `areas` (every
     changed path falls in one of the source's areas, ADR-0071), not
     both; a path list the forge did not give whole is never taken, and
     an area the source does not name is refused at load.
   - `checks = "green"`: every check the queue counts on the head is
     green as ADR-0087 decision 9 proves it.
   - `approved`: whether someone holding the queue's `least` approved the
     head.
   - `after`: how long ago the head arrived, at least.
   - Forks are left out unless `forks = true`.
   A fact herald did not read never holds a rule, whether the rule or its
   `not` asks it. Title text alone is never a fact.
4. **herald keeps the entry.** No forge records a rule's entry, so herald
   keeps it as it keeps a chat press (ADR-0098 decision 6): one record
   per repository holding each rule mark, keyed by rule and head, each
   vouching for exactly that head. The run that takes the queue's steps
   (`applied_by`) judges the rules on each open pull request into the
   branch and writes, in one write by compare-and-set, a mark for each
   head a rule holds for that is no draft, no entry already, and that no
   rule marked before. The same head never enters by a rule again; a new
   head does where a rule holds for it. A dry run says "would enter by
   rule `<name>`" and writes nothing.
5. **A rule entry stands only while the rule does.** Right before each
   step herald's own queue reads the facts again and judges the rule; a
   rule that no longer stands takes the pull request out as `removed`,
   not a failure. The checks and the head's age gate the entry alone:
   herald's own update moves the head and runs the checks again, and
   the queue proves the checks itself before it merges. On a queue the
   forge runs, the run writes a mark taking out each entry whose rule no
   longer stands, and `rule_lost = "take-out"` (the default) takes it out
   of the forge's queue as a cancel; `rule_lost = "stay"` leaves it there.
   `rule_lost` is refused without a rule or with `runs = "herald"`.
6. **A person's cancel vetoes the head.** Of every gesture's marks, the
   latest stands, so a person's cancel after a rule's entry takes the pull
   request out, and the rule's own mark on that head keeps it from
   entering again.
7. **What entered it is said.** The record of each gesture keeps what
   entered the pull request, so the `dequeued` event of a pull request
   that left herald's own queue carries `entered_by`: `label`, `comment`,
   `chat` or `rule:<name>`.
8. **The preset takes a list.** `herald:merge-queue-small-team`'s `enter`
   takes one gesture or a list, rules among them.

## Alternatives

- A rule's entry as a label herald adds: it would need a write
  credential in every run that judges, and a person could not tell a
  rule's label from their own.
- Re-judging every fact before each step: herald's own update would
  move the head and reset its checks, so every rule asking `checks` or
  `after` would take its own entry out.

## Consequences

- The `bot` fact is known on GitHub alone; a rule asking it never holds
  on GitLab or Forgejo.
- Renovate's default titles name no version a bump goes from, so their
  size is unknown and a rule asking `bump` takes them only where the
  operator's bump patterns give `{from}`.
- A run that judges a rule asking a costly fact reads it for each open
  pull request the listing leaves possible, at most 50 per run; a
  repository with more such pull requests is refused for the run.
- On a queue the forge runs, a rule is judged again by each run that
  takes the queue's steps; between those runs the forge's queue may merge
  an entry whose rule stopped standing.

## Related

- [ADR-0050](0050-a-forge-source-announces-its-ci-runs-and-a-route-matches-by-attributes.md): the match and `not` shape a rule follows.
- [ADR-0071](0071-a-source-names-its-repositories-areas-by-path-globs.md): the areas a rule names.
