# Merging: the forge's merge queue or herald's own

A merge queue merges the pull requests a writer queues, one base branch
at a time, each only once it is green on the base it lands on
([ADR-0087](decisions/0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md)).
By default herald hands each pull request to the forge's own merge queue
or merge train. Where the forge has none, as on Forgejo, Gitea, GitHub
personal repositories or GitLab without merge trains, herald runs a
serial queue of its own on the branches that ask for it.

```toml
[sources.app]
kind = "github"
repository = "acme/app"
token = { secret = "HERALD_GITHUB_TOKEN" }

[merge_queues.app-main]
source = "app"
branch = "main"
runs = "herald"
method = "squash"
write = { app = "merger" }        # or { token = { secret = "NAME" } }
```

`herald setup merge-queue [name]` asks for each key in turn, with its
default chosen and what the forge says shown beside it (whether the
branch has a queue and why not, the method that queue merges by, whether
the forge merges into the branch only through it, and the methods the
repository allows), offers only the methods the repository allows (with
`runs = "forge"`, the forge queue's own), offers `runs = "herald"` where
the forge has no queue on the branch herald can hand a pull request to,
asks
`role_lost` of a queue the forge runs and `updated` of herald's own (with
`updated = "signed"`, `update_wait` too, and `signer` on GitHub), saying
first where a signed update can vouch for no head, and writes
the table into the config once you confirm it, editing the queue of that
branch where one is written already. A flag answers each question
(`--branch main --method squash`), `--yes` takes the default of every
question no flag answers, and `--print` prints the table in place of
writing it. It names the secret the write token is kept under, never the
token, and starts no queue: `herald merge-queue` reads it next.

| Key | What it is | Default |
|-----|------------|---------|
| `source` | a source of kind `github`, `gitlab` or `forgejo` | required |
| `repository` | the repository, where the source is an owner | the source's own |
| `branch` | the base branch the queue merges into; one table per branch | required |
| `runs` | `"forge"`: hand each pull request to the forge's merge queue or merge train; `"herald"`: herald's own serial queue, also where the forge has one | `"forge"` |
| `enter` | one gesture or a list of them: `{ label = "<name>" }`, or `{ comment = "<command>" }`: a comment whose whole body is the command, or the command and a commit's full id; or `{ chat = true }`: a press of Queue on herald's post of the pull request (see [buttons that act](pulls.md#buttons-that-act)); or `{ rule = { ... } }`: a rule that enters each head the facts herald reads of it hold the rule for (see [a rule enters a pull request](#a-rule-enters-a-pull-request)) | `{ label = "herald:merge" }` |
| `least` | the least role the person who queues holds: `"write"` (GitHub write, GitLab Developer, Forgejo write, or above), `"maintain"` or `"admin"` | `"write"` |
| `vouches` | which head a gesture vouches for: `"gesture"`, `"seen"` or `"approved"` (see [which head a gesture vouches for](#which-head-a-gesture-vouches-for)) | `"gesture"` |
| `skew` | how far apart the forge's stamps of a gesture and of a push may be: a push stamped up to this before a gesture, or before a GitLab approval's note, counts as after it, so the gesture never vouches for a head that push may have brought | `"5s"` |
| `updated` | whether a gesture vouches for the head herald's own update makes from the head it vouched for (see [herald's own queue](#heralds-own-queue)): `"signed"`, `"never"` or `"approved"`; herald's own queue alone, refused with `runs = "forge"` | `"signed"` where herald can prove the forge's signature (github.com, or GitHub Enterprise Server and GHE.com with `signer` set), `"never"` elsewhere |
| `signer` | the committer a GitHub Enterprise Server or GHE.com instance's web flow signs the commits it makes for, which you vouch is the instance's own identity and no user's: with `updated = "signed"` it lets a gesture vouch for the head herald's own update made there; GitHub alone, herald's own queue alone | `noreply@github.com` on github.com, none elsewhere |
| `update_wait` | how long herald pauses in all, at most, for the head of a pull request its own update brought up to date to move, where the forge answered before it moved: herald reads the head right after the call, and again every 2 s while it has not moved and the pauses stay within this; `"0s"` reads it once; at most `"1m"`; read with `updated = "signed"` alone; herald's own queue alone, refused with `runs = "forge"` | `"10s"` |
| `method` | `"merge"`, `"squash"`, `"rebase"`, `"fast-forward"`, or `"repository"`: the repository's one allowed method | required: a queue without it does not start |
| `message` | `"forge"`: the forge's own commit message for the method; `"pull"`: the pull request's title and body, with `"merge"` or `"squash"` | `"forge"` |
| `may_fail` | checks that may be red or missing on this branch; never one the forge requires; herald's own queue alone, refused with `runs = "forge"` | none |
| `wait` | how long herald waits for a head's checks before the pull request leaves; herald's own queue alone, refused with `runs = "forge"` | `"2h"` |
| `retries` | `{ checks = [...], times = N }`: re-run the failed job of a check named, at most N times on one head, before the pull request leaves; not on Forgejo; herald's own queue alone, refused with `runs = "forge"` | none |
| `role_lost` | what `--apply` does with a pull request herald handed to the forge's queue whose gesture's maker no longer holds `least`: `"take-out"` takes it out, `"stay"` leaves it there and says so; `runs = "forge"` alone | `"take-out"` |
| `rule_lost` | what the run taking the steps does with a pull request a rule entered and herald handed to the forge's queue, once the rule no longer stands on its head: `"take-out"` takes it out, `"stay"` leaves it there and says so; `runs = "forge"` alone, with a rule in `enter` | `"take-out"` |
| `applied_by` | `"command"`: `herald merge-queue --apply` takes the steps; `"rounds"`: each merge round takes them, on any host; `"server"`: the host serving herald's endpoint takes them in its merge rounds and as webhooks wake it. The run taking them reads the write credential | `"command"` |
| `write` | the credential the steps are made with: `{ token = { secret } }` or `{ app = "<github_apps name>" }` | none: the queue does not start |

A source sets how herald brings a branch up to date:

| Key | What it is | Default |
|-----|------------|---------|
| `sources.<name>.update` | `"merge"`: merge the base into the branch through the forge, keeping the author's commits and signatures; `"rebase"`: rebase it through the forge. GitLab offers a rebase alone | `"merge"` on GitHub and Forgejo, `"rebase"` on GitLab |

## Queueing a pull request

A writer adds the label, or writes the comment. herald reads who did it,
and their role on the repository, when it takes the pull request in and
again right before each step it takes. Forgejo and Gitea tell a
person's role on a repository to its administrators alone, so there the
source's read token is a repository administrator's. The gesture
vouches for one head, as `vouches` says: a push past it takes the pull
request out, and it comes back only by a new gesture. Where several
gestures were made, the last one counted stands, so a new comment
command after a push vouches again. An edited comment is never a
gesture; an edited comment command followed by `cancel` still takes the
pull request out. Removing the label, by anyone and also by an account
since deleted, deleting the comment, or the comment command followed by
the word `cancel` from the author, a writer or the person who queued it takes it
out. Pull requests go first in, first out per branch; nothing jumps the
queue.

With `enter = { chat = true }` the gesture is a press of Queue on
herald's post of the pull request, by a person signed in at the forge as
`[people]` names them. herald keeps it in its store with the presser's
login, the destination and chat id it was pressed from, when, and the
post's head, which it names as a comment command naming a commit does,
and reads it as a gesture the presser made on the forge: their role is
read again before each step. A press of Dequeue, by the author or a
person holding `least`, takes the pull request out. herald writes no label
or comment to the forge for either. The store keeps the 20 newest
presses of each pull request, for the 100 pull requests of a repository
pressed most lately, twice the 50 one queue's read takes in.

### Which head a gesture vouches for

| `vouches` | The head it vouches for | What it accepts |
|-----------|-------------------------|-----------------|
| `"gesture"` | the head the pull request had at the gesture's time on the forge, by the forge's own record of pushes to its branch (GitHub's repository activity, GitLab's diff versions, Forgejo's timeline), a push stamped up to `skew` before the gesture counted as after it | nothing past that record: where it cannot be read, as for a fork whose activity the read credential does not reach, a label vouches for no head. GitHub's activity, read newest first, may drop old pushes, so there a label places a head only after a push the activity lists, and otherwise vouches for none. A GitLab merge request with 100 diff versions or more, or a Forgejo timeline longer than herald reads, gives no record |
| `"seen"` | the head herald first reads with the gesture standing, by the store's record of it | the window between the gesture and herald's first read: a push in it, by the author, a fork's author too, is vouched for as if the writer had seen it; under `"approved"` only where a writer approved that head. This is why `"gesture"` is the default. `herald merge-queue --apply` writes that record the first time it reads the gesture standing; the dry run only reads it, and where none is kept takes the head it reads now as the one `--apply` would record. Where the record cannot be read or written, the pull request leaves as `unrecorded` |
| `"approved"` | the head herald first reads with the gesture standing, by the store's record of it, once a person holding `least` has approved that exact commit on the forge | the forge's review record. On GitHub and Forgejo each reviewer's last review that approves or asks for changes counts, and approves only where it names that commit; a dismissed one counts against. A GitLab approval names no commit: it counts for the head of the latest diff version only where GitLab's own note of the approval is stamped more than `skew` after that version, and a note that the approval was taken back undoes it. The record of the first-seen head is kept as for `"seen"` |

A comment command followed by a commit's full id (`/merge 3f2a…`)
vouches for that commit alone, whatever `vouches` says, so it works
where the forge's record of pushes cannot be read. It stands in for the
record of the head and never for the approval `"approved"` asks. Each read of the
gestures, pushes or reviews that comes back partial leaves the pull
request as `unread`.

## The forge's queue

With `runs = "forge"` herald checks the gesture, that the pull request is
open and not a draft and that its head is the one vouched for, then hands
it over: GitHub's `enqueuePullRequest` with the expected head, or
GitLab's merge train with the head's `sha`. The forge proves and merges
it.

Right before the call, `herald merge-queue --apply` reads the pull
request again on its own, with nothing kept from the queue's read: that
it is open into the branch, not a draft, still carries the label where
the gesture is one, that the gesture standing is the same one (the
forge's id of the label event or comment, who made it and when), that
its maker holds `least` now, that its head is the one handed over and
the one the gesture vouches for, and that every one of those reads was
whole. Any of them failing, or any read failing, hands nothing over.

| Forge | The call | What the forge checks itself |
|-------|----------|------------------------------|
| GitHub, GHE.com, GitHub Enterprise Server | GraphQL `enqueuePullRequest(input: { pullRequestId, expectedHeadOid })` at the GraphQL endpoint beside the source's API (`/graphql`, or `/api/graphql` on a server), the pull request named by its node id | that the credential may write to the repository, that the pull request's head is `expectedHeadOid`, and the branch's protection; the merge queue then proves it on the base. GitHub answers a refusal as a GraphQL error |
| GitLab.com, Self-Managed, Dedicated (Premium, Ultimate) | `POST /projects/:id/merge_trains/merge_requests/:iid` with `sha` and `auto_merge = true`: 201 when it is added, 202 when it joins once its pipeline succeeds | that the credential holds the Developer role or above, and that `sha` is the source branch's head, or the merge fails |

Both forges take the head herald hands over as the head they must find,
so a head pushed after herald's read is never merged. GitHub refuses the
call; herald takes a refusal whose pull request reads back with another
head as `head-moved`. GitLab documents no status for a `sha` that is not
the head: it says the merge fails. GitLab does not document what adding
a merge request does on a project whose merge trains are off, so herald
hands a merge request over only where GitLab says the project has them
on. A refusal is shown with the forge's own words, without the
credential. GitHub documents no permission an App needs for
`enqueuePullRequest`, and GitLab no error status for adding to a train:
herald mints `contents: write` and `pull_requests: write`, and takes any
4xx answer but 408 and 429 as a refusal. An answer that is lost, or
says neither, is read back (GitHub's `isInMergeQueue`, GitLab's train
car or the merge request's `merge_when_pipeline_succeeds`) and never
asked again. `queue = true` on a view shows where it stands (see [the
queue](queue.md#merge-queue)). Where the forge has no queue on the
branch, or none herald can hand a pull request to, the queue does not
start and `herald merge-queue` and `herald doctor` say why, and that
`runs = "herald"` runs herald's own:

| Forge | Why herald hands nothing over |
|-------|-------------------------------|
| GitHub, GHE.com, GitHub Enterprise Server | the repository is a personal one (GitHub has merge queues on an organization's repositories alone); no ruleset on the branch requires a merge queue, which on github.com a private repository has only where its organization uses GitHub Enterprise Cloud; or a GitHub Enterprise Server's GraphQL API has no `enqueuePullRequest`, which herald reads from its schema with the read credential where the branch has a merge queue, before any hand-off |
| GitLab | merge trains are off on the project (a Premium and Ultimate feature), or GitLab does not say they are on |
| Forgejo, Gitea | none has a merge queue |

On GitHub a branch under classic branch protection may have a merge
queue the REST API does not show; there doctor says the forge would not
say, and each pull request is handed over all the same.

With `runs = "forge"` the method is the forge queue's own: where GitHub's
merge queue rule names the method it merges by and `method` names
another (`"repository"` taken as the repository's one allowed method),
the queue does not start, and doctor says which to give. GitLab names no
method of its merge train's own.

## herald's own queue

With `runs = "herald"` one pull request per branch is in flight. herald:

1. brings it up to date with the base, unless its head already holds the
   base's head;
2. waits for its checks on the new head;
3. merges it, giving the head it proved as the expected head, so a head
   that moved is never merged.

A base that moves before the merge sends it back to step 1. Right
before each step herald reads the pull request, its base, its checks and
whether the forge can merge it again, on their own and with nothing kept
from the queue's read, and takes the step only where every one was read
whole and it is still due for that very step at that head: the same
gesture standing, its maker holding `least` now, open into the branch and
not a draft, the head the gesture vouches for. Where the gesture no
longer stands, herald reads every mark on it whoever made it and judges
against the gesture it judged due: a newer gesture, or a cancel made
after it, by one who holds `least` now takes no step, and marks by makers
below `least` count for nothing. Else a maker below `least` now, or with
no role (as for an account since deleted), takes the pull request out
(`removed`), recorded; a role the forge would not say is not a lost one:
no step is taken, and herald says why. GitHub takes the head an update
must find (`expected_head_sha`); GitLab's rebase and Forgejo's update take
none, so there herald reads the head again right before the call: a head
moved by then sends nothing and the next run reads it afresh, and a push
in the moment between that read and the forge's update is merged in with
it. Every merge names the head it proved (`sha`, `head_commit_id`),
so a head that moved is never merged. The method is taken only where the
repository allows it, by the forge's own settings read right before the
merge; `"repository"` takes its one allowed method.

A check that failed on the proved head, where `retries` names it and
every other check that failed, has its failed job re-run instead of the
pull request leaving. Right before the call herald reads the head's
failed runs (GitHub Actions' runs, GitLab's pipelines), records the
re-run with the check's name, and re-runs that one job alone
(`POST …/actions/jobs/{id}/rerun`, `POST …/jobs/{id}/retry`), on GitHub
with a token minted for `actions: write` alone. Each re-run sent counts
toward `times` on that head; one never sent does not. A check no failed
run on the forge ran, a re-run the forge refuses, or a check re-run
`times` already leaves as `checks-failed`. A re-run whose answer was
lost is read back from the head's failed runs: found re-run it counts as
taken, and otherwise it holds every further step, as any unsettled step
does.

The head herald's own update makes is not the head the gesture vouched
for. `updated` says whether the gesture vouches for it:

| `updated` | The gesture vouches for the updated head where |
|-----------|-------------------------------------------------|
| `"signed"` | herald's record of its update, written before the call, names the head it was taken on and the base's head and says the forge found, right before it, that the head merges into that base without a conflict; the update was made, or read back as made; the first moved head herald read with its read credential after the call, within `update_wait`, and recorded in the same record, is the pull request's head now (not a later commit on it); that head has as its parents exactly those two, in that order; and the forge itself made and signed it: GitHub's verified signature for `noreply@github.com` on github.com, or for the committer `signer` names on GitHub Enterprise Server and GHE.com, where none is vouched for without it. Its parents and signature are read when herald records the head and again right before each later step. GitLab's rebase rewrites the commits, and Forgejo's API cannot tell the instance's signature from an author's, so there it vouches for none and is not the default; where it is given there, or off github.com without `signer`, `herald doctor` says so, and herald reads no head to prove it |
| `"approved"` | herald's record names its update, and a person holding `least` approved the new head on the forge |
| `"never"` | never: the pull request leaves as `head-moved`, and a new gesture queues it |

A merge commit with those two parents and the forge's signature is not
proof alone: GitHub's web conflict editor makes one too, holding whatever
its author typed. Where the two heads merge without a conflict, though,
their merge has one content alone, whoever pressed the button, so the
only code it adds is the base's. herald therefore brings a branch up to
date only where the forge says it merges without a conflict (one that
conflicts leaves as `conflict`; one the forge is still working out waits,
and leaves as `checks-timed-out` once `wait` has passed), and the record
of the step says so.

No forge's answer to an update names the head it made: GitHub's
update-branch answers `202 Accepted` with a message and a URL, GitLab's
rebase says `rebase_in_progress`, and Forgejo's update answers nothing.
herald therefore reads the head right after the call, and where it has
not moved yet, again every 2 s while those pauses come to no more than
`update_wait`, each read within the run's budget. It proves the first
head it reads moved, and reads no other. A signature names who made a
commit, not what it holds: GitHub also signs a commit a GitHub App's
token, an Actions token among them, creates through its API with no
author or committer given, and that API takes any tree and any parents.
Between herald's update call and its read of a moved head, one holding
such a token with write access to the branch could place a commit with
the two parents and another tree, and herald would record it. That
window runs from herald's update call until herald reads a moved head:
at most `update_wait` of pauses and its reads' round trips. A commit
pushed after that read is never vouched for; where no read within
`update_wait` finds the head moved, nothing is recorded, and the pull
request leaves as `head-moved` once the head moves, as with `"never"`. Where no GitHub App or Actions
token but herald's own can write to the queue's pull request branches,
`"signed"` vouches for herald's update alone; where one may, set
`"never"` or `"approved"`. `herald doctor --online` names them where its
read credential lets GitHub say: each workflow on the queue's branch whose
jobs' token may write the repository's contents, by the job's
`permissions`, else the workflow's, else the repository's default workflow
permissions, and each App installed on the owner with Contents write but
herald's own. The workflow doctor runs from, which `GITHUB_WORKFLOW_REF`
and `GITHUB_API_URL` name in GitHub Actions, counts as herald's own. What
GitHub would not say, such as an organization's Apps to one who does not
own it, it names as unread. Its read credential reads the
workflow files with Contents: read, and the default workflow permissions and
an organization's Apps with Administration: read on the repository and on the
organization.

It is green only where every check on the head passed, every check the forge
requires on the base is there and passed, and the forge says it can
merge, which holds the reviews it requires. A head on which no check
that counts is reported is waited for, and leaves as `checks-timed-out`
once `wait` has passed; it is never merged at once. A check `may_fail`
names never counts for this. On GitLab the checks are the head's
pipeline and each commit status on the head outside that pipeline (an
external service's, or another pipeline's job), by its own name; one
GitLab allows to fail, or a job to start by hand that allows it, counts
as passed. herald never bypasses a protection. On a branch whose forge
lets a pull request merge only through its own queue (a GitHub ruleset's
merge queue rule, or GitLab's merge train enforcement at
`enforce_for_all_users` or `enforce_with_owner_override`), the forge
refuses herald's own merge, so a queue with `runs = "herald"` there takes
no step and says why, and `herald doctor` says so first.

A pull request leaves at once, with its reason, when a check fails
(`checks-failed`), its checks outlast `wait` (`checks-timed-out`), its
update conflicts (`conflict`) or cannot be made (`cannot-update`, as for
a fork that does not let maintainers edit), its head moves
(`head-moved`), herald holds no record of the head its gesture vouches
for (`unrecorded`), its gesture is taken back (`removed`), the forge says it
cannot merge (`unmergeable`) or refuses the merge (`merge-refused`), or
what decides whether it stands or is green could not be read whole
(`unread`): a failure, never taken as `removed`. herald reads at most 500
of a pull request's label events, comments or timeline entries and one
page of its head's checks, so a pull request with more leaves as
`unread`. A queue whose branch has more than 500 open pull requests, or
more than 50 that may hold a gesture (those carrying the label, or every
open one where the gesture is a comment), is not read at all: `herald
merge-queue` says why, and herald takes no step in it.
A view's row holds when and why in `queue.left`, and a rule with
`dequeued = true` tells people: every reason but `removed` is a failure
of the pull request. herald keeps the last time each pull request left
its own queue in a record of its own, keyed by the forge's API, the
repository and the pull request's number, holding when, why and the
gesture's id and never a title, a body or a credential. The run that
records the leaving in the gesture's record writes it, and where that write failed,
the next run that takes the queue's steps writes it while the gesture
still stands. Every
view, polled or kept, puts it on the row of each pull request it reads
through the queue's source on the queue's branch, unless the forge's
own queue holds the pull request now or it left that queue later. The
row keeps the last leaving after the pull request enters again.

## Running the steps

```sh
herald merge-queue                 # each queue's entries, verdicts and next steps; reads no write credential
herald merge-queue app-main --apply   # take the next steps
```

`herald merge-queue` reads, beside the store's secrets, only the token of
each source a queue merges in, or the key of the GitHub App it reads as:
it posts nothing, so it needs no destination's secret and no marker key.

Without `--apply` nothing is written and no write credential is read:
herald prints what `--apply` would do, reading the store's records as
`--apply` does, and a step recorded for a gesture with what came of it.
A queue that does not start, whose steps a merge round or the serving
host takes (`applied_by = "rounds"` or `"server"`), or whose forge says the branch has no merge
queue where the forge runs it, takes no step, and says why.

herald's Action runs it with `command: merge-queue`, naming the queue
with `queue` and taking the steps with `apply: true`; `private: true`
says its output is private. A scheduled workflow of the base
repository's own:

```yaml
on:
  schedule:
    - cron: "*/15 * * * *"
  workflow_dispatch:

permissions:
  contents: read

concurrency:
  group: herald-merge-queue

jobs:
  merge-queue:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: nightworksio/herald@<commit-sha>
        env:
          HERALD_GITHUB_TOKEN: ${{ secrets.HERALD_GITHUB_TOKEN }}
          HERALD_MERGER_KEY: ${{ secrets.HERALD_MERGER_KEY }}
        with:
          command: merge-queue
          queue: app-main
          apply: true
```

`HERALD_MERGER_KEY` is the secret `[github_apps.merger] private_key`
names, and the job's `permissions` are those the config's store needs.
The Action refuses `apply: true`, and an `args` line `--apply`, in a
job a `pull_request` or `pull_request_target` event starts, before it
fetches or builds herald: such a job may run a pull request's code.

### A rule enters a pull request

A rule enters a pull request without a person's gesture, by the facts
herald reads of it:

```toml
[merge_queues.main]
source = "app"
branch = "main"
runs = "herald"
method = "squash"
write = { token = { secret = "HERALD_MERGE" } }
enter = [
  { label = "herald:merge" },
  { rule = { name = "upgrades", authors = ["renovate*", "dependabot*"], bot = true, bump = ["patch", "minor"], packages = ["@acme/*"], checks = "green", paths = ["package.json", "package-lock.json"], after = "1h", not = { labels = { any = ["do-not-merge"] } } } },
]
```

| Key | What it asks |
|-----|--------------|
| `name` | required: the rule's name, as an entry's `entered_by` names it, `rule:<name>` |
| `authors` | globs the author's login matches one of |
| `bot` | whether the forge marks the author's account as a bot; GitHub alone says, so on GitLab and Forgejo a rule asking it never holds |
| `bump` | the sizes of bump taken, of `"patch"`, `"minor"` and `"major"`, read from the title by the bump patterns' `{from}` and `{to}`, or from Dependabot's commit metadata, where the head commit's message is read whole; a grouped bump is its largest member's size, and a bump of unknown size is never taken |
| `packages` | globs every package the pull request bumps matches one of |
| `checks` | `"green"`: every check the queue counts on the head is green |
| `labels` | `{ any = [...], none = [...] }`: one of `any`, where it names any, and none of `none` |
| `paths` | globs every changed path matches one of; not with `areas` |
| `areas` | areas of the source (see [areas](queue.md#areas)) every changed path falls in one of; not with `paths` |
| `approved` | whether someone holding `least` approved the head |
| `after` | how long ago the head arrived, at least |
| `forks` | whether a pull request from a fork may be taken |
| `not` | the same facts but `name`, `forks` and `not`: what leaves out a pull request the rule takes |

A fact herald could not read, or read only in part, never holds a rule.
The run that takes the queue's steps judges each rule on the open pull
requests into the branch, and records, in its store, an entry for each
head a rule holds for that is no draft, not already queued, and that no
rule entered before: the same head never enters by a rule twice, and a
new head is judged again. The dry run says which pull requests would
enter by which rule. Right before each step herald's own queue reads the
facts again: where the rule no longer holds, the pull request leaves as
`removed`. The checks and the head's age gate the entry alone, as
herald's own update moves the head and runs its checks again. With
`runs = "forge"`, each run that takes the steps takes out of the forge's
queue an entry whose rule no longer holds, unless `rule_lost = "stay"`.
A person's cancel of a rule's entry takes the pull request out, and that
head does not enter by a rule again.

### Taking a pull request back out

With `runs = "forge"`, `herald merge-queue` also reads the forge's queue
on the branch: on GitHub the merge queue's entries, on GitLab the merge
requests on the active merge train and the open ones set to join it once
their pipeline succeeds. Past 50 pull requests it reads none and says
why.

A take-out is judged against herald's record of what it handed over,
never against which marks happen to count now. Its anchor is the newest
gesture on the pull request whose hand-off herald recorded as reached:
queued, being called, unsettled, or found already in the forge's queue.
A pull request with no such gesture, as one queued on the forge by hand,
stays and is not listed. Against the anchor, in this order:

1. A gesture made after the anchor, and after any cancel of rule 2, by
   one who holds `least` now stands: nothing is taken out. It is a new
   gesture; the next run records it, found already queued.
2. The newest cancel made after the anchor (the label removed, the
   comment deleted, or the command followed by `cancel`) by one who
   holds `least` now takes it out, where the forge names an id for it.
   It is carried out whatever `role_lost` says.
3. Where the anchor's maker no longer holds `least` (a lower role, none,
   or an account since deleted, which the forge names as someone else
   and herald reads as holding no role), `role_lost = "take-out"`, the
   default, takes it out, said as the role lost; `role_lost = "stay"`
   leaves it there and says so. A role the forge would not say is not a
   lost one: nothing is taken out, and herald says why.

Marks made before the anchor, and marks by makers below `least`, never
count for or against. Where the anchor's maker holds `least` and no
cancel of rule 2 stands, the newest cancel after the anchor (by one
below `least`, or one the forge named no id for) is shown as one herald
could not carry out, and the pull request stays; one who holds `least`
may take it back again. A cancel stamped up to `skew` before a gesture
counts as made after it. Each pull request taken out, or shown, is
listed with the cancel judged, who made it, their role now, and what
`--apply` does with it. Marks read in part take nothing out. Right
before the call herald reads the pull request again on its own, finds
the gesture it handed over by its id and time, judges it the same way,
and calls only where the same cancel, or the same lost role, takes it
out.

| Forge | The call |
|-------|----------|
| GitHub, GHE.com, GitHub Enterprise Server | GraphQL `dequeuePullRequest(input: { id })`, the pull request named by its node id |
| GitLab.com, Self-Managed, Dedicated | From GitLab 19.5, `POST /projects/:id/merge_requests/:iid/cancel_auto_merge`; before 19.5, where `GET /version` names no version herald reads, and where `cancel_auto_merge` answers 404 or 405, `POST /projects/:id/merge_requests/:iid/cancel_merge_when_pipeline_succeeds`, which GitLab deprecated in 19.5. herald reads the version with the write credential before each take-out. Either call takes the merge request off the merge train, or stops it joining once its pipeline succeeds |

The take-out is kept in the gesture's record as the hand-off is: written
with compare-and-set before the call, keyed by the cancel's id, who made
it and when, and after the call what came of it. A lost answer, or a
refusal, is read back (GitHub's `isInMergeQueue`, GitLab's train car or
`merge_when_pipeline_succeeds`); a pull request found out counts as
taken out. A take-out recorded as being made, refused or lost is never
asked again for that cancel; one that provably never left herald is.
A queue that takes no step holds its take-outs back too.

With `applied_by = "rounds"`, a merge round takes those steps, on any
host: `herald merge` in a scheduled workflow, the platform's poll
trigger (a Lambda schedule, a Worker, Deno Deploy, Vercel or Netlify
cron), `herald server`'s `[schedule] poll`, or `POST
/round/merge` carrying `HERALD_ROUND_SECRET`. With `applied_by =
"server"`, the host serving herald's endpoint takes them in its merge
rounds and as each webhook of the queue's source wakes it:

| Host | What a webhook wakes |
|------|----------------------|
| `herald server`, Azure Functions custom handler | The work left after the answer |
| AWS Lambda | The event invocation the function hands itself |
| Cloudflare Worker | A Durable Object's alarm, which runs one at a time |
| Deno Deploy, Vercel, Netlify | Nothing: their merge rounds step the queue |
| Fastly Compute | No step is taken there: it has no timer to pause between reads of a head it updated |

Either way the steps are taken exactly as `--apply` takes them: the same
reads right before each step, the same records written first, and the
queue's own write credential, held apart, which that run reads then
alone. A webhook only wakes the queue; every step reads the forge first.
A branch's lease names the one pull request in flight there: written
with compare-and-set before each call, renewed every 30 seconds while
the step works and released once it settled, so a round and a webhook's
wake never step two at once, and a run that stopped mid-step frees the
branch two minutes after its last renewal. Each run says each step it took and what came
of it, and withholds a private repository's entries. The config does
not load where `update_wait` with the host's spare time does not fit
one invocation, or where rounds alone step the queue and `wait` is no
longer than their period. `herald doctor --layer` names, on each layer,
what asks for the queue's rounds and what wakes it, and each layer
where no step is ever taken.

Run `--apply` on a schedule or in a CI job of the base repository's own,
never in a job that runs a pull request's code; herald's Action refuses
it in a job a `pull_request` or `pull_request_target` event starts (see
[running the steps](#running-the-steps)). `herald merge-queue`
prints a private repository's entries only where its output is said
private, as `herald queue` does.

## The write credential

It is held apart as a re-run's is (see [applying a
re-run](queue.md#applying-a-re-run)): the config does not load where its
secret is one herald reads with, and it goes to the source's API alone,
following no redirect. It may be the same App or secret as the source's
`write`. Give it no more than the steps need:

| Forge | Credential |
|-------|------------|
| GitHub | an App installed on the repositories concerned with `contents: write` and `pull_requests: write` (and `actions: write` for `retries`); herald mints each step's token for the one repository with that step's permissions alone, and revokes unused a token GitHub says holds more. Or a fine-grained token with contents and pull requests write on those repositories alone |
| GitLab | a project access token with the `api` scope and the role the branch's protection lets merge |
| Forgejo, Gitea | a token with the `write:repository` scope, of a user who may merge into the branch |

herald keeps one record per gesture, keyed by the forge's API, the
repository, the pull request's number and the forge's own id of the
label event or comment. The record also names who made the gesture and
when, and both are compared on every read: where the forge names
another maker or time for that id, it is not the same gesture, and
herald writes nothing for it and says so; taking out compares the time
alone, so an account since deleted still has its pull request taken out
for the role lost. A gesture made again, even in the same second, is
another record, and a gesture that does not count (its maker below
`least`) gets none. `--apply` alone writes it: the head it first read
with the gesture standing, then, before the call and with
compare-and-set, the hand-off (the head handed over, the base's head,
the credential's name, the time), and after the call what came of it.
Right before writing the hand-off, herald reads on its own whether the
pull request is already in the forge's queue. Where it is, herald makes
no call and records the hand-off, with compare-and-set, as found
already queued: no later run hands it over for that gesture, and a
cancel or a lost role takes it out as if herald had handed it over.
Where that read fails or is not whole, nothing is handed over and
nothing written. So two runs racing never both act, and a gesture is
handed over at most once: a record that says the call was being made, that the forge's
answer was lost, that the forge refused it or that its head moved is
never called again; a new gesture is. Only a record whose call
provably never left herald (the run's request budget ended, the write
App's token could not be minted, or the request could not be made) is
handed over again, after a fresh read. A gesture the forge names no id
for is never handed over. The record of each pull request's last leaving
of herald's own queue is kept beside these, in every store that keeps
them. A store that keeps no records (`markers`) runs no queue. The forge's audit log names the credential; herald's records
name who queued.

## Hosts

Every read and step goes to the source's API: github.com, a GHE.com
tenant, GitHub Enterprise Server, GitLab.com, Self-Managed and
Dedicated, and any Forgejo or Gitea host. A GitHub Enterprise Server
whose GraphQL lacks `enqueuePullRequest` takes `runs = "herald"` alone:
herald reads that from the server's GraphQL schema before any hand-off.

## Not built

Batches and speculative trains (several pull requests proved together on
a temporary branch), priorities and jumping the queue.
