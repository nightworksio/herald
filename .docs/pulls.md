# Pull requests

A forge source whose `signals` include `"pull-request"` announces the
repository's pull requests, and GitLab's merge requests, as `pull-request`
events. An owner source announces its members', and a member override's
`signals` chooses them per repository.

```toml
[sources.cli]
kind = "github"
repository = "nightworksio/herald"
signals = ["release", "pull-request"]
pulls = { actions = ["opened", "merged"], authors = ["dependabot[bot]", "renovate[bot]"] }
```

## The keys

| Key | What it chooses | Where absent |
|-----|-----------------|--------------|
| `pulls.actions` | what a pull request did: `opened`, `ready_for_review`, `reopened`, `merged`, `closed` (closed unmerged) | `["opened", "ready_for_review", "merged"]` |
| `pulls.drafts` | whether a draft's opening is announced | `false`: a draft is announced once ready for review |
| `pulls.labels` | the labels, as globs, any one of which it carries | every pull request |
| `pulls.authors` | the authors, as globs | every author |

## The event

Its title says what it did, as in `Pull request #4 merged: Bump left-pad`
or `Merge request !3 opened: Add feature`, and its `pull` link opens it.

| Attribute | Holds |
|-----------|-------|
| `signal` | `pull-request` |
| `action` | what it did |
| `number` | its number in the repository |
| `author` | who opened it, where the forge names them |
| `bot` | whether its author is a bot or an app |
| `base`, `head` | the branches it merges into and from |
| `commit` | its head commit's sha, where the forge names it |
| `draft` | whether it is a draft |
| `merged_by` | who merged it |
| `labels` | its labels, joined by a comma and a space |

Its identity is `<host>/<repository id>/pull/<number>/opened` for its
opening, which a webhook and a poll name alike, and
`.../<action>/<unix seconds>` for what it did after.

## Areas

A route's `match.areas` takes only the pull request events whose pull
request changes a path in one of the areas its sources name (ADR-0071,
ADR-0072), and `match.not.areas` none of them. An event's
`origin.areas` comes from the paths kept for its pull request where the
kept head is the event's `commit`, so a view must read the source kept;
`area_paths = "delivery"` on the route reads them from the forge as the
event is delivered instead, one request an event. Where the paths are
not all known, the event falls in no area: `match.areas` does not take
it and `not.areas` refuses it. Areas travel with the event, so a private
repository's reach only the routes said private.

```toml
[[routes]]
id = "web-team"
sources = ["monorepo"]
destination = "discord"
channel = "1566200000000000100"
area_paths = "delivery"
match = { areas = ["web"] }
```

## How pull requests reach herald

| Path | GitHub | GitLab | Forgejo |
|------|--------|--------|---------|
| Webhook | `pull_request` | Merge Request Hook (`merge_requests_events`) | `pull_request` |
| Poll | `/pulls`, most recently updated first | `/merge_requests`, most recently updated first | `/pulls`, most recently updated first |

A poll reads the listing under its validators and announces the openings,
merges and closes among the newest it lists; a pull request readied for
review or reopened comes only by webhook, and doctor says so where the
source names none. GitLab's webhook names only who acted, so a merge
request's author is known from its opening alone and `pulls.authors` takes
no other GitLab webhook event; a GitLab bot is a project or group access
token's (`project_<id>_bot_…`) or a name ending in `-bot` or `[bot]`. An
owner source announcing pull requests polls every member each round.

## Buttons that act

A route's `act` puts a button on each post of a pull request that acts on
the forge for the person who presses it (ADR-0098). `review` answers the
presser alone with a link to the pull request's review page: its changed
files on GitHub and Forgejo, the merge request on GitLab. herald writes
nothing to the forge for it, unless its GitHub or GitLab source approves
as the person, or its GitLab source as herald (below). `rerun` puts Re-run on a rule's re-run plan
that names a job, `snooze` puts one Snooze button for each length the
route's `snooze` lists on a rule's nudge, and `queue` puts Queue and
Dequeue on the post of a pull request whose repository has a merge queue
taking a chat gesture, `enter = { chat = true }` (see
[queueing a pull request](merging.md#queueing-a-pull-request)).

```toml
[[routes]]
id = "reviews"
sources = ["cli"]
destination = "slack"
channel = "C0123456789"
act = ["review"]
offer_lasts = "7d"

[people.ada]
chat = { slack = "U0ADA00000" }
forge = { "github.com" = "ada" }
```

| Key | What it chooses | Where absent |
|-----|-----------------|--------------|
| `act` | the buttons each post of a pull request carries | none |
| `offer_lasts` | how long a post's buttons answer presses, at most `30d` | `7d` |
| `confirm` | how a press is confirmed on Discord, Teams and Matrix, which have no confirm dialog: `sign-in`, the sign-in answer naming what will happen and its Done press confirming; `answer`, a Confirm answer before the sign-in; `none`, the sign-in answer giving the code alone. Slack opens its own dialog and refuses it | `sign-in` |
| `snooze` | the lengths a snooze offers, a button each: one to three, each once, whole hours from `1h` to `30d` | `["1d", "7d"]` |
| `act_says_login` | whether the line telling a press's step names the presser's forge login on a route not said `private`; a private route's line names it either way | `false` |
| `act_line` | where that line goes: `thread`, a reply in the post's thread; `channel`, on Slack that reply also shown in the channel and on Teams a message of its own; `reply`, on Discord a reply to the post in its channel; `none`, no line. Each destination takes only what it can post | `thread`, but `channel` on a Teams route without `threads = true` |
| `people.<name>.chat` | the person's user id on each destination: a Slack member id, a Discord user id, a Microsoft Entra object id in lower case on Teams, a Matrix user id with its server | none |
| `people.<name>.forge` | the person's login on each forge host | none |

Each button names an offer herald keeps once the post lands, and a press
counts only on that post, in the destination's own workspace and before
the offer ends. The destination names its workspace, and a route with
`act` does not load until it does: Slack's `team`, Discord's
`interactions.guild`, Teams' `tenant` as the tenant's id, a Matrix
destination's `homeserver` where it names `interactions`. A Slack app
installed on an Enterprise Grid organization, or on one of its
workspaces, names the organization's id as `enterprise` beside `team`: a
press then counts only from that organization, and from `team` where
Slack names the workspace the app is installed on (an org-installed
app's press names none, and its post's channel holds it to `team`). The
store keeps records, and a press is taken where herald carries the destination's
interactions: at its endpoint, by `herald server` and the serverless and
`wasi:http` hosts, or over a session herald holds open; doctor names
each route whose presses a layer cannot take. A presser who is not in
`[people]`, or has no login on the pull request's forge, is told to ask
the operator to add them. The webhook destinations post no such button.
Teams answers a press in the reply to the press itself: an answer that
carries Done or Confirm is a card Teams shows the presser's client in
place of the post's card, its body the answer and its one button the
answer's, and every other answer a message the presser alone is shown
(ADR-0107).

Once a press's step is done, herald tells it in one line the rest of the
channel sees: what was done to the repository's pull request, pressed by
the presser's forge login or, on a route neither `private` nor saying
`act_says_login = true`, by "a maintainer" (ADR-0108). Slack replies in
the post's thread (`chat.postMessage` with `thread_ts`). Discord posts in
the post's thread, which a route's `thread` or a forum already opened, and
otherwise starts it from the post, named as its pull request, at the first
step a press takes there. Teams replies in the post's thread through
`replyChains`, which Microsoft marks as a preview, on a route that says
`threads = true`, and otherwise posts a message of its own in the
channel. Matrix replies in the post's thread, as its answers do. A line
that cannot be posted is logged, and the step stands. Doctor names each
route whose line its channel shows and each that posts none.

Matrix has no buttons, so a Matrix post ends by naming the commands that
press its buttons, each the destination's `interactions.prefix` and the
button's verb: `!herald rerun`, `!herald queue`, `!herald dequeue`,
`!herald review`, and `!herald snooze` with each length the route lists,
such as `!herald snooze 1d`. A command presses the post it is given as a
reply to, or in whose thread it is given, and herald answers in the
post's thread, where every member of the room sees the answer and its
code; a member who signs in with another person's code yields their own
login, which is refused (ADR-0106). The answer names the command that
presses its button, `!herald done`, or `!herald confirm` where the
route's `confirm` is `answer`, given as a reply to that answer: herald
reads the answer back from the homeserver and takes the button only from
a message its own account sent, and only for the Matrix id that gave the
first command. A reply that a client adds only as a fallback for clients
that show no threads (`is_falling_back`) is not a reply to the answer.

Every press but a Review opening the page signs in at the forge (ADR-0098, ADR-0105). The
presser is answered alone with the forge's device-flow page and a code,
the pull request, its short head and what will happen, and a Done button;
on Slack the post's button first opens Slack's confirm dialog. herald keeps
the device code in the offer, sealed under the destination's own
credential, until the code expires, at most fifteen minutes. Each Done
press asks the forge once whether the presser finished; once they did,
herald reads the login they signed in as, refuses it unless it is their
`[people]` login on that forge, reads their role on the repository, takes
the offer in hand so a second press is told it is in hand, and takes the
step, then revokes the token where the forge lets a public client revoke
one. The source reading the pull request names `sign_in` and, for a
re-run, `write`, as `herald rerun --apply` asks (ADR-0068).

| Button | Who may press it | What herald does |
|--------|------------------|------------------|
| Re-run | a person holding the source's `sign_in.least`, `write` where absent | re-runs the plan's job once, after every check `herald rerun --apply` makes right before its call |
| Snooze | the pull request's author, a reviewer it asks for, or a person holding that role | keeps the rule from nudging the pull request until the snooze ends; nothing is written to the forge |
| Queue | a person holding the lowest `least` of the repository's merge queues taking a chat gesture | records the press as the gesture that queues the pull request at the post's head, refused where its head moved since the post or a press queues it already; each queue holds the presser to its own `least` at each step |
| Dequeue | the pull request's author, or a person holding that role | records the press as the gesture that takes the pull request out, refused where no press queues it |
| Review, approving as the person | a person holding `approve_sign_in.least`, `write` where absent, who did not open the pull request | approves the pull request at the post's head with the presser's own token, refused where its head moved since the post |
| Review, approving as herald | a person holding `approve_bot.least`, `maintain` where absent, who did not open the merge request, add a commit to it under their GitLab name, or approve it | approves the merge request at the post's head as herald's bot, after a Confirm press, refused where its head moved since the post |

A press that signs in is taken by `herald server` and by the serverless and
`wasi:http` hosts, which read the source's write credential for a re-run
then alone.

### Approving as the person

On a GitHub source, `approve = "as-person"` makes Review approve the pull
request in the presser's name (ADR-0098 decision 7). The presser signs in
through a GitHub App of its own, `approve_sign_in`, whose permissions are
`pull_requests: write` and `metadata: read` and nothing else, and which
has the device flow and user token expiry turned on. Before the one call,
herald refuses, making none, where GitHub's answer names no expiry for the
token, the token is not that App's user token, the App or an installation
the token reaches holds any other permission, the signed-in login is not
the presser's `[people]` login, the pull request is closed or its head is
not the post's, the presser opened it, or their role is below
`approve_sign_in.least`. The call is one review approving the post's head,
`POST /repos/{owner}/{repo}/pulls/{number}/reviews` with
`event = "APPROVE"`. The token is held for that call and dropped, never
kept; GitHub revokes a user token only for a client holding the App's
secret, which herald does not hold, so it lasts until GitHub expires it or
the person revokes it, and doctor says so.

```toml
[sources.cli]
kind = "github"
repository = "acme/cli"
approve = "as-person"
approve_sign_in = { client_id = "Iv23liApproves" }
```

On a GitLab source, `approve = "as-person"` signs the presser in through
a GitLab application of its own, `approve_sign_in`, with the device flow
turned on and the `api` scope alone (ADR-0109). `api` reaches everything
the person may do through GitLab's API, not only approving; the settings
reference and doctor say so. Before the one call, herald refuses, making none, where GitLab's answer
names no expiry for the token, GitLab names any scope for it but `api`,
the signed-in username is not the presser's `[people]` login, the merge
request is not open or its head is not the post's, the presser opened it,
or their role is below `approve_sign_in.least`, `write` being GitLab's
Developer role. The call is
`POST /projects/:id/merge_requests/:iid/approve` with `sha` the post's
head, which GitLab refuses where the head moved, where the person is not
an eligible approver, where the project asks for their password to
approve, and where SAML sign-in is enforced. The token is held for that
call, never kept, and revoked at GitLab's `/oauth/revoke` right after it,
whether the approval was made or refused; where the revocation fails, the
press's answer to the log says so and the token lasts until GitLab expires
it or the person revokes it. A self-managed GitLab is reached through the
source's `api`, and its sign-in through `approve_sign_in.web` where its web
root is not the API's. Forgejo sources refuse `approve = "as-person"`:
Review opens their review page.

```toml
[sources.lab]
kind = "gitlab"
repository = "acme/lab"
approve = "as-person"
approve_sign_in = { client_id = "a1b2c3" }
```

In place of `approve_sign_in`, a GitLab source may name `approve_token`:
each person then approves with their own fine-grained personal access
token holding "Merge Request: Approve" on the projects they choose, kept
sealed under the secret `approve_token.key`, bound to the source and the
person (ADR-0110). A Review press of a person with no token kept answers
them alone with a one-time page on herald's server, `[server] url` then
needed, which takes one token until the post's offer ends and keeps only a
digest of its address; with `hand_over = "operator"` it names the command
the operator stores it with instead, `herald approve-token store --source
<s> --person <p>`, which reads the token from standard input.
`herald approve-token delete` deletes it. A press with a token kept asks
to confirm; the Confirm press reads the merge request with the source's
read credential, refuses where it is not open, its head moved or the
presser opened it, and approves at the post's head. By default
(`whose = true`) the token must also hold "User: Read": herald reads whose
it is from GitLab when it is stored and before each approval, and refuses
one that is not the person's `[people]` login on the source's host. With
`whose = false` it holds Approve alone, and where GitLab's answer to the
approval does not name the presser among the approvers, herald deletes it.
With `expiry = true` the token must also hold "Personal Access Token:
Read": herald then reads whether it works and when it ends when it is
stored, at doctor and before each approval, and says when it ends within
`warn`, "14d" where absent.

```toml
[sources.lab]
kind = "gitlab"
repository = "acme/lab"
approve = "as-person"
approve_token = { key = { secret = "HERALD_APPROVE_KEY" }, expiry = true }
```

A GitLab source that sets no `approve` approves as herald (ADR-0111):
Review approves the merge request as the bot account whose token
`approve_bot.token` names, a project or group access token or a bot user's
token with the `api` scope, of an account holding the Developer role or
above on the project. The press is answered with what will happen and a
Confirm button; the Confirm press reads, with the source's read
credential, the merge request, the presser's role and the bot's role, and
refuses, making no call, where the merge request is not open, its head is
not the post's, the presser opened it, the presser holds less than
`approve_bot.least` (`maintain` where absent), a commit of the merge
request names the presser's GitLab name as its author or committer (where
`approve_bot.committers`, true where absent; a merge request of 100
commits or more is refused too), the bot holds less than the
Developer role (GitLab lets the Planner role and above approve, Planner
and Reporter only where the project allows it, per its
[permissions page](https://docs.gitlab.com/user/permissions/#project-merge-requests);
herald asks Developer of its bot, ADR-0111), the presser approved it
already in their own name, or the bot approved it already. It then approves at the post's head with the
bot's token and refuses where GitLab's answer does not name the bot among
the approvers; the activity record names the person each approval was made
for. With no `approve_bot`,
Review is refused naming the fix, and doctor reports a mistake for each
such source a route offers Review on; `approve = "page"` opens the merge
request's page instead. Whether GitLab counts a bot's approval towards a
project's approval rules is not known until tried: check it on one merge
request and decide whether the bot should count. Where it counts, each
press adds one approval for its person; a person who approves in their own
name after the bot approved for them adds a second, which herald cannot
stop. Commits name people by name and email, not by account, so a commit
under another name is not caught, and herald does not read whether the
presser is an eligible approver under the project's approval rules. The source's `write` credential is not used
for approving: it re-runs alone (ADR-0068).

```toml
[sources.lab]
kind = "gitlab"
repository = "acme/lab"
approve_bot = { token = { secret = "HERALD_GITLAB_BOT" } }
```

| Key | What it chooses | Where absent |
|-----|-----------------|--------------|
| `approve` | `page`, Review opens the review page; `as-person`, Review approves in the presser's name; `as-herald`, on GitLab, Review approves as herald's bot | `as-herald` on GitLab, `page` elsewhere |
| `approve_bot.token` | the secret holding the bot's token herald approves with on GitLab; never `token` or `write` | none; Review is refused without it where Approve acts as herald |
| `approve_bot.committers` | whether a press is refused where a commit names the presser's GitLab name as its author or committer | `true` |
| `approve_bot.least` | the least role a presser holds: `write` (GitLab's Developer), `maintain` or `admin` | `maintain` |
| `approve_sign_in.client_id` | the GitHub App or GitLab application the presser signs in through to approve; never the one `sign_in` or a `write` names | none; required with `as-person` |
| `approve_sign_in.web` | the web root its device flow is asked at, for GitHub Enterprise Server, GHE.com or a self-managed GitLab | the API's web root |
| `approve_sign_in.least` | the least role a presser holds: `write` (GitLab's Developer), `maintain` or `admin` | `write` |
| `approve_token.key` | the secret every stored token of the source is sealed under | none; required with `approve_token` |
| `approve_token.hand_over` | `page`, a one-time page of herald's server; `operator`, `herald approve-token store` | `page` |
| `approve_token.whose` | whether herald reads whose a token is before storing it and before each approval; the token also holds "User: Read" | `true` |
| `approve_token.expiry` | whether herald reads whether a token works and when it ends; the token also holds "Personal Access Token: Read" | `false` |
| `approve_token.warn` | how long before a token's end herald says it ends soon, with `expiry = true` | `14d` |
