# A first run

`herald init` writes a first `herald.toml` and the workflow that runs it
(ADR-0091). It asks the forge and the repository, read from the `origin`
remote where it can, the chat and the way into it, that chat's own
questions, the presets to announce with, and where herald runs. Each
question is also a flag: `--forge`, `--repository`, `--api`, `--chat`,
`--variant`, `--with <key>=<value>` for each of the chat's own questions,
`--announce` once per preset, `--store-token`, `--runs`, `--action`,
`--runs-on`, `--trigger` and `--host`. `--yes` takes the default of every question no
flag answers and writes without asking; `--print` prints every file and
writes none, each under a line naming it where there are two. It never
writes over a config or a workflow that exists: `herald setup …` adds to a
config, and `herald doctor` judges it.

## The workflow

`--runs` says where herald runs: the forge's own CI, where absent, or
`none`.

- `actions` (GitHub) writes `.github/workflows/herald.yml`, and
  `forgejo-actions` (Forgejo) writes `.forgejo/workflows/herald.yml`,
  naming each Action by its full URL. Each runs herald's Action as
  `--trigger` says, with the `permissions:` the config needs granted to
  the job's own token, a concurrency group (below), the checkout keeping
  no credential, and each secret the config names passed from the forge's
  own secret of that name. Where the config holds a rule or a report, such
  as `herald:review-reminders`, it also polls hourly at 17 minutes past
  (`schedule`). On GitHub the config's source reads with the job's own
  token, `token = { secret = "GITHUB_TOKEN" }`, which the Action passes.
  The `permissions:` are those
  `herald doctor --permissions --for actions` prints: `contents: read`
  for the checkout, and each entry a request needs once the job's own
  `GITHUB_TOKEN` makes it, as a source's `token`, a `write` credential or
  a git-branch store's. Each request a source makes with that token that
  no entry can grant is said before the files are written, with a GitHub
  App to read as in its place.
- The concurrency group is `herald` with `queue: max` where GitHub itself
  runs the forge (github.com, or a GHE.com tenant's `api.<tenant>.ghe.com`),
  so one run goes at a time and every pending run waits its turn. A GitHub
  Enterprise Server takes no `queue`, and a group's pending run is
  cancelled when a later one arrives, so there each release runs in a
  group of its own, `herald-${{ github.ref_name }}`, or
  `herald-${{ inputs.tag || github.ref_name }}` where a dispatch names the
  release by its `tag` input, and the hourly polls share the default
  branch's. Forgejo's is `herald`.
- `--action` is the commit of `nightworksio/herald` the Action is pinned
  to, by its full 40-character id. A release build of herald pins its own
  commit where `--action` is absent, and the workflow then runs that
  release's attested binary: on GitHub the Action finds the release its
  pinned commit is, so a pin moved to another release's commit runs that
  release, and on Forgejo the workflow names it as the Action's `release`.
  Any other build has no default, so `--yes` alone refuses and says to
  give `--action`. An Action pinned to a commit that is not a release's
  builds herald from that commit on each run.
- `--runs-on` is the runner label of the job: `ubuntu-latest` on GitHub
  and `docker` on Forgejo where absent.
- `--trigger` is what starts herald; [What starts herald](#what-starts-herald)
  below says how its default is read.
- GitLab runs herald's release container image pinned by digest, which no
  build of herald knows, so `herald init` writes no GitLab job: on GitLab
  `--runs` is `none` where absent, and `gitlab-ci` is refused.
- `none` writes the config alone and prints the
  `herald doctor --layer <host>` line for the host `--host` names,
  `server` where absent; `herald doctor --layer` lists every host. For
  `worker` and `deno` on GitHub or Forgejo it also names the Action's
  `command: deploy`, which deploys that host from a release's attested
  archive ([deploy](../deploy/README.md#from-the-action)). `--action`,
  `--runs-on` and `--trigger` are refused with it.

It names each secret and writes no secret's value. After writing it says,
for each secret, where the forge keeps it and the section below on making
it.

## Values still to fill, and what is kept off

A value still to fill is written as a placeholder, a whole string in angle
brackets such as `channel = "<the releases channel's id>"`. The config loads
with it: where the value is one a platform issues, such as an id, a client
id, a public key or an address, it is checked with a value of that shape in
its place. `herald doctor` lists each placeholder with its key, names that
key, still to fill, wherever a note would tell the value standing in for it,
and `herald doctor --strict` fails while one is left. A run leaves out each
route, board and destination holding one, warning of each, and a
placeholder outside them stops the run
([ADR-0006](decisions/0006-one-herald-toml-with-sandboxed-templates-and-a-published-schema.md)).

A value that is no secret may instead be read from the host's environment,
written `{ env = "NAME" }`, such as `channel = { env = "RELEASES_CHANNEL" }`
read from a repository variable, which a workflow step maps into its `env`
as `RELEASES_CHANNEL: ${{ vars.RELEASES_CHANNEL }}`. Where the variable is
not set, or is empty, the value is still to fill, as a placeholder is, and
doctor names the variable. A secret's key, and a variable the config names
as a secret, refuse it.

`off = true` keeps a route, a board or a merge queue off: it is loaded and
checked as though it were on, `herald doctor` names it, and nothing
announces, posts or steps for it.

## What starts herald

On GitHub a release made with the run's own token (`github.token`, or
`secrets.GITHUB_TOKEN`) starts no workflow: GitHub's
[Triggering a workflow from a workflow](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow#triggering-a-workflow-from-a-workflow)
says so, and that `workflow_dispatch` always starts one. A workflow on
`release: published` then never runs for it. `--trigger` picks one of:

- `release`: `herald.yml` runs on each published release.
- `dispatch` (GitHub alone): `herald.yml` runs on each published release
  and on `workflow_dispatch` with a `tag` input, which it announces; on
  the `actions-cache` store, on `workflow_dispatch` alone.
  `herald init` prints the step to add at the end of the job that makes
  the release:

  ```yaml
        - name: Start herald for the release
          env:
            GH_TOKEN: ${{ github.token }}
            TAG: ${{ github.ref_name }}
          run: gh workflow run herald.yml --repo "${GITHUB_SERVER_URL#https://}/${GITHUB_REPOSITORY}" --field tag="${TAG}"
  ```

  That job's `permissions` then need `actions: write`. On a GitHub
  Enterprise Server the GitHub CLI reads `GH_ENTERPRISE_TOKEN` in place
  of `GH_TOKEN`, and init names that one.
- `job`: `herald init` prints an announce job for the workflow that makes
  the release, `needs:` the job that makes it, running herald's Action
  with `tag: ${{ github.ref_name }}`, as herald's own release workflow
  announces itself, with the `permissions:` and the concurrency group
  `herald.yml` would have. It never writes into that workflow; it writes
  `herald.yml` only where the config polls.
- `schedule`: `herald.yml` polls hourly (`17 * * * *`) and announces each
  release it has not, which needs a store that keeps cursors: it is
  refused on the `markers` store, as `herald doctor` says `herald poll`
  stops there.

`dispatch` and `job` name the release by `github.ref_name`, the tag a
tag's push runs on; where the release's workflow runs on anything else,
give the release's tag there.

The `actions-cache` store saves records only from a run on the default
branch ([The store](#the-store)), and a run on a published release, or in
the release's workflow, is on the release's tag. On that store `release`
and `job` are refused, saying why. The default is `dispatch` where a step
making a release is read, as `gh workflow run` starts `herald.yml` on the
default branch where it names no `--ref`, and `schedule`, which polls
there, where none is.

Where `--trigger` is not given, `herald init` reads the workflow files of
the repository (`.github/workflows`, or `.forgejo/workflows` on Forgejo;
each `*.yml` and `*.yaml`) as files, with no shell and no network, and
looks for a step that makes a release:

| Step | Makes a release where | Token it reads |
|------|-----------------------|----------------|
| `softprops/action-gh-release` | always | its `token`, the run's own where absent |
| `ncipollo/release-action` | always | its `token`, the run's own where absent |
| `googleapis/release-please-action` | always | its `token`, the run's own where absent |
| `actions/github-script` | its `script` calls `createRelease` | its `github-token`, the run's own where absent |
| `actions/create-release` | always | `GITHUB_TOKEN` in `env` |
| `goreleaser/goreleaser-action` | its `args` hold `release` | `GITHUB_TOKEN` in `env` |
| `actions/forgejo-release` | its `direction` is `upload` | its `token`, Forgejo's own where absent |
| `gh release create` in `run` | always | `GH_TOKEN`, then `GITHUB_TOKEN`, in `env` |
| `semantic-release` in `run` | always | `GH_TOKEN`, then `GITHUB_TOKEN`, in `env` |
| `gh api` in `run` | it writes to a `/releases` endpoint | `GH_TOKEN`, then `GITHUB_TOKEN`, in `env` |
| `curl` in `run` | it writes to a `/releases` endpoint | the token its command names |

`env` is the step's, then its job's, then its workflow's.

- A step that makes a release with the run's own token makes `dispatch`
  the default, and init says which file and line.
- No such step makes `release` the default.
- Where it cannot tell, the default is `release` and init says why: a
  release made with a token it cannot classify, such as a secret of
  another name or an App's token; a workflow file it cannot read; or, on
  Forgejo, any release a workflow makes, since Forgejo's documentation
  says neither whether a release its automatic token makes starts a
  workflow nor which token may start one through its API. A token
  written as a value in a workflow is never printed.

The operator is asked with that default, or the `actions-cache` store's;
`--yes` takes it.

On GitLab `herald init` writes no job, so `--trigger` does not apply.
GitLab's documentation says a tag that a CI job's release creates starts
a tag pipeline
([Skip multiple pipelines when creating a release](https://docs.gitlab.com/user/project/releases/release_cicd_examples/#skip-multiple-pipelines-when-creating-a-release)).

## The repository's Actions settings

Before it asks to write a GitHub workflow, `herald init` reads whether the
repository's Actions settings let the workflow run `nightworksio/herald`
at its pinned commit and the checkout at its pin, with the token in
`GITHUB_TOKEN` (a classic token reads them with the `repo` scope).
`herald doctor --online`, run beside a config whose repository's `origin`
is on GitHub, a GHE.com tenant or a GitHub Enterprise Server a GitHub
source reads, reads the same for `nightworksio/herald` at each ref a step
of the repository's `.github/workflows` names it at, or at any ref where
none does. On a GitHub Enterprise Server, `herald init --yes` sends the
token only to an API `--api` names. Each says (ADR-0117):

- that the settings allow it;
- a mistake where they plainly refuse it: Actions turned off, only the
  owner's own actions allowed on GitHub.com, or a list of allowed actions
  that names it in no pattern or blocks it with a `!` pattern; allowing
  the pattern `nightworksio/herald@*` mends it;
- unknown, and why, where herald cannot tell: a pattern naming it at some
  refs or in some letter cases alone, verified creators allowed, only the
  enterprise's own actions allowed on GitHub Enterprise Server or GHE.com,
  or settings the token may not read. Where the repository's cannot be
  read, its organization's are said beside, as the organization's;
- that every action must be pinned by its full commit id, where the
  settings say so.

Neither reads anything in a GitHub Actions run, nor `herald init --print`.

## The test message

Once the config is written, `herald init` shows the test message as
`herald preview` shows a post, and asks whether to post it. It is posted
once, on the config's first route, by `herald doctor --post`'s trial: a
message that says it is a test and announces nothing, kept apart from
every record a real announcement reads.

- Each credential the post needs is read from the environment where its
  secret's variable is set. Otherwise, on a terminal, it is asked for, and
  what is typed is not shown. It is held in memory for that one post and
  never written or printed; everything the post prints is scrubbed of it.
- With `--yes`, or with no terminal, it asks nothing and posts nothing,
  even where the environment sets every credential. Where the operator
  declines, or where nothing is typed, nothing is posted. Each time, it
  prints the `herald doctor --online --post` command that posts it once
  the environment sets the secret.
- Where the chat refuses the message or cannot be reached, it says what
  the chat answered, scrubbed of the credential, and the secret to check
  and the command to run again; the files stay written, and it exits with
  the doctor's code for a test message that did not land, `1`.

## The store

- A way in that reads its posts back, such as a bot, keeps "sent once" in
  the posts themselves: the `markers` store, which needs nothing. It keeps
  no cursors, so a preset holding a rule or a report
  (`herald:review-reminders`), which `herald poll` runs from cursors, is
  refused with it; the refusal names the store that keeps them here.
- A webhook cannot read its posts back. On GitHub herald keeps its records
  in the Actions cache (`actions-cache`), on Forgejo on the repository's
  `herald-state` branch (`forgejo-branch`), and on GitLab on the project's
  `herald-state` branch (`gitlab-branch`), each sealed with
  `HERALD_STORE_KEY`, a key `herald init` makes and prints once. On Forgejo
  and GitLab, `--store-token` names the secret holding the branch's token,
  `HERALD_STORE_TOKEN` where absent.
- A host may keep its records in a store of its own, such as a config the
  CLI runs on Actions with `repo-variables` and a Worker serves with `d1`:
  `[layers.worker.store]`, written as `[store]` is, takes `[store]`'s place
  on that host alone. `herald doctor` checks each host's own store against
  what that host serves
  ([ADR-0002](decisions/0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md)).

The `markers` store reads its posts back. Each destination reads back up to
`read_back` pages of its own posts, 5 by default and at most 20, and stops at
the page holding the post it looks for. A rerun that finds a post an earlier
run attempted but cannot read the channel back stops rather than post it twice.
Discord, Slack and Matrix look up at most `pin_lookups` pins, 25 by default and
at most 100, as they find a route's earlier pins, and say so where more are
pinned. A route's `thread` takes `archive_after`, how long after the
announcement housekeeping archives the thread, and `lock_after`, how long after
the announcement housekeeping locks and archives it.

The Actions cache lets every run restore what a run on the default branch
saved, and nothing a run on a release's tag saved, so herald saves its records
only from a run on the default branch; a run on a tag reads them and refuses to
write, saying why
([ADR-0005](decisions/0005-an-announcement-is-sent-once-and-finished-if-interrupted.md)).
So does a run whose job GitHub gives read-only access to the cache, as
`ACTIONS_CACHE_MODE` names it.
The release's workflow announces it by dispatching herald's on the default
branch, from a job granted `actions: write`:

```yaml
      - run: gh workflow run herald.yml --repo "$GITHUB_REPOSITORY" --ref "$DEFAULT_BRANCH" -f tag="$TAG"
        env:
          GH_TOKEN: ${{ github.token }}
          DEFAULT_BRANCH: ${{ github.event.repository.default_branch }}
          TAG: ${{ github.ref_name }}
```

and `.github/workflows/herald.yml` runs on that dispatch, and polls on its
schedule:

```yaml
on:
  workflow_dispatch:
    inputs:
      tag:
        description: The release to announce, by its tag.
        required: true
        type: string
  schedule:
    - cron: "17 * * * *"

permissions:
  contents: read

concurrency:
  group: herald
  queue: max

jobs:
  herald:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: nightworksio/herald@<commit-sha>
        with:
          command: ${{ github.event_name == 'schedule' && 'poll' || 'announce' }}
          tag: ${{ inputs.tag }}
        env:
          HERALD_SLACK_WEBHOOK: ${{ secrets.HERALD_SLACK_WEBHOOK }}
          HERALD_STORE_KEY: ${{ secrets.HERALD_STORE_KEY }}
```

GitHub deletes an entry of the Actions cache that nothing read for 7 days,
and the entries read longest ago once a repository's caches pass its limit,
10 GB where nobody raised it. A build that saves gigabytes there can so
delete herald's records, and herald then posts an announcement again where it
is run for it again. Where the repository's other caches come near the limit,
keep the records in a store of another kind, such as `repo-variables`.

A `workflow_dispatch` run starts even where the run's own token dispatches
it, unlike most events that token makes
([GitHub](https://docs.github.com/en/actions/concepts/security/github_token)).
This is the workflow `herald init` writes for the `actions-cache` store
([What starts herald](#what-starts-herald)). The group `herald` with
`queue: max` runs one run at a time and keeps every pending run waiting
its turn, where GitHub itself runs the forge. A GitHub Enterprise Server
takes no `queue`, and GitHub cancels a run waiting in a `concurrency`
group when another run of that group queues, whatever
`cancel-in-progress` says
([GitHub](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax#concurrency)),
so there each announcement runs in its release's own group,
`herald-${{ inputs.tag || github.ref_name }}`, and the polls in the
default branch's, so no poll cancels an announcement waiting for its turn.

## Making each credential

### `discord-webhook`

A webhook of the Discord channel herald posts to; its URL is the secret.
Discord's developer documentation describes webhooks at
<https://docs.discord.com/developers/resources/webhook>.

### `discord-bot`

A bot token: create an application in Discord's developer portal; on its
"Bot" page, under "Token", "Reset Token" makes the token, shown once
(<https://docs.discord.com/developers/quick-start/getting-started>). The
bot posts to the channel whose id the first run asks.

### `mastodon-token`

An access token of the account herald posts as, on its server, granted
`write:statuses`, `read:statuses`, and `profile` or `read:accounts`. Mastodon's documentation describes
obtaining one at <https://docs.joinmastodon.org/client/authorized/>.

### `matrix-bot`

An access token of the bot's account on its homeserver, as a login
answers it (the Matrix specification's "Login" section,
<https://spec.matrix.org/latest/client-server-api/>). The bot posts to a
room it has joined, whose id the first run asks.

### `slack-webhook`

An incoming webhook's URL: create a Slack app, or open one; on its
"Incoming Webhooks" page turn on "Activate Incoming Webhooks", choose "Add
New Webhook to Workspace", pick the channel and "Authorize"; the URL is
listed under "Webhook URLs for Your Workspace"
(<https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks>).

### `slack-bot`

A bot token (`xoxb-…`) of a Slack app installed in the workspace
(<https://docs.slack.dev/authentication/tokens>). The bot posts to a
channel it has joined, whose id the first run asks.

### `teams-webhook`

A Workflows webhook's URL: in Microsoft Teams, open the channel's "More
options" (…), choose "Workflows" and the template "Send webhook alerts to
a channel", set it up, save it, and copy the webhook link it shows
(<https://learn.microsoft.com/en-us/microsoftteams/platform/webhooks-and-connectors/how-to/add-incoming-webhook>).
Its trigger, "When a Teams webhook request is received", must let anyone
trigger it: herald sends the URL alone, and the trigger's other choices
want a Microsoft Entra token with each request
(<https://learn.microsoft.com/en-us/connectors/teams/>). In Microsoft's
GCC, GCC High and DoD clouds the workflow's post cannot be made as the Flow
bot, so it posts as a user (the same page). The workflow belongs to the
person who made it and is orphaned when they leave unless it has
co-owners (the first page). The URL can be longer than 255 characters.

### `teams-bot`

A bot's app registration and a client secret of it: in the Azure portal,
create an "Azure Bot" resource with a single-tenant app (Microsoft no
longer creates bots registered for every tenant); its "Configuration"
page shows the "Microsoft App ID" and "App Tenant ID" the first run asks,
and "Manage", next to the app id, leads to "Certificates + secrets", where
a new client secret is made and its value shown once
(<https://learn.microsoft.com/en-us/azure/bot-service/bot-service-quickstart-registration?view=azure-bot-service-4.0>).
The secret is the value herald's secret holds. The bot signs in under its
tenant; a bot registered for every tenant, which Microsoft created until
31 July 2025 and which keeps working (the same page), writes
`registration = "multi-tenant"` and signs in under its cloud's Bot
Framework tenant
(<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication?view=azure-bot-service-4.0>). In GCC High and DoD the bot
is registered on Azure Government and `cloud` names it
(<https://learn.microsoft.com/en-us/azure/bot-service/how-to-deploy-gov-cloud-high?view=azure-bot-service-4.0>).

The bot posts only where its app is installed: in the team of the
channel, or in the chat
(<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/send-proactive-messages>).
The conversation the first run asks is the channel's or chat's id, which
starts with `19:`. A channel's link holds it, URL-encoded: in
`https://teams.microsoft.com/l/channel/19%3A…%40thread.tacv2/…` the id is
`19:…@thread.tacv2`; a chat message's "Copy link" holds the chat's
(<https://learn.microsoft.com/en-us/microsoftteams/platform/concepts/build-and-test/deep-link-teams>).
A route that says `threads = true` posts each overflow part as a reply in
its post's thread, through an endpoint Microsoft marks as a preview
(<https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads>).

With `[destinations.<name>.interactions]` the bot takes what Teams posts
to it at `https://<your host>/interactions/<name>`, the messaging endpoint
its Azure Bot names, on `herald server` or a serverless host. Each
activity is taken only on the bearer token the Bot Framework vouches for
it with: herald reads the signing keys from its cloud's Bot Framework
metadata document (`openid`) and reads them again within a day, and
checks the token's issuer (`issuer`), its audience (the app id), its times
give or take five minutes, that its key is endorsed for Teams, and that
the service URL it names is the activity's own and lies on the origin of
the bot's `service`
(<https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-authentication?view=azure-bot-service-4.0>).
Anything else is refused before its body is read, with an answer that
says nothing of why. Each activity is taken once and answered.

A member gives the bot a command in a message: after its mention in a
channel or a group chat, `@herald latest herald`, and alone in a chat with
the bot, `latest herald`; `commands` names those it answers, all four
where unset. herald acts only for the member the activity names by
Microsoft Entra object id (`from.aadObjectId`), so subscribing changes that
member's own subscription. Its answer replies to the member's message, where
everyone in the conversation reads it, through the service URL the
activity named, with the bot's token; the token goes to that service
origin alone, and the bot signs in at its `login` host alone.

A route that says `mentions = { subscribers = true }` mentions each member
subscribed to the project it announces by their Microsoft Entra object id,
under the label the wording's `mentioned` phrase gives ("subscriber 1",
"subscriber 2" where unworded), as herald keeps no member's name. With
`subscribe = {}` as well, each post carries a Subscribe button
(`Action.Execute`): a press subscribes the member who pressed it, or
unsubscribes one already subscribed, is answered at once with the
wording's `pressed` phrase, and is said in a reply under the post.

### `email-ses`

Amazon SES in one region. Its address `from` must be one SES verified, and
an account still in SES's sandbox sends only to the addresses and domains
it verified, at most 200 messages a day and one a second
(<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_SendEmail.html>,
<https://docs.aws.amazon.com/ses/latest/APIReference-V2/API_GetAccount.html>,
<https://docs.aws.amazon.com/ses/latest/dg/quotas.html>). The access key
belongs to an IAM user or role whose policy allows `ses:SendEmail` and
`ses:SendRawEmail` on the identity that verified `from`, which is what
`SendEmail` with a whole message needs, and `ses:GetAccount`, which
`herald doctor --online` asks so that it sends nothing
(<https://docs.aws.amazon.com/service-authorization/latest/reference/list_amazonsimpleemailservicev2.html>).
The secrets hold the key's id and its secret access key; a role's
temporary credentials also need `session_token`, such as
`{ secret = "AWS_SESSION_TOKEN" }`.

herald sends each part of an announcement as one message, whole, by
`SendEmail` to the region's endpoint alone, each request signed with AWS
Signature Version 4. `to` and `cc` stand in the message's fields, and
`bcc` beside the message alone; SES takes at most 50 recipients a message,
and a route naming more is refused as the config loads. Open and click
tracking is off for every message, whatever the account or a configuration
set says. `fips = true` reaches the region's FIPS endpoint where AWS lists
one, `dual_stack = true` its endpoint on IPv6 too, and `endpoint` any
other, such as a VPC endpoint's
(<https://docs.aws.amazon.com/general/latest/gr/ses.html>).

### `email-mailgun`

Mailgun, as one domain it verified, in the region the domain was made in:
`us` (`api.mailgun.net`), `eu` (`api.eu.mailgun.net`) or `au`
(`api.au.mailgun.net`, which Mailgun offers by contract alone)
(<https://documentation.mailgun.com/docs/mailgun/api-reference/api-overview>).
Make a domain sending key for that domain: it may only send, by
`messages` and `messages.mime`, as that domain alone, where the account's
own key may do everything the account may
(<https://documentation.mailgun.com/docs/mailgun/api-reference/authentication>).
The secret holds the key; herald sends it as the password of the user
`api`, to the region's host alone. A sandbox domain sends only to the
recipients the account authorised
(<https://documentation.mailgun.com/docs/mailgun/user-manual/domains/domains-sandbox>).

herald sends each part of an announcement as one message, whole, by
`messages.mime`, with every address of `to`, `cc` and `bcc` as a `to`
beside it, so `bcc` stands outside the message alone; Mailgun takes
messages of at most 25 MB
(<https://documentation.mailgun.com/docs/mailgun/api-reference/send/mailgun/messages/post-v3--domain-name--messages-mime>,
<https://documentation.mailgun.com/docs/mailgun/user-manual/sending-messages/send-http>).
Open and click tracking is off for every message, whatever the domain
says. Mailgun falls back to plaintext where a recipient's server offers
no TLS; `require_tls = true` has it deliver each message over TLS alone,
or not at all. `herald doctor --online` reads the domain (`GET /v4/domains/{name}`),
which sends nothing; a domain sending key may not read it, so with one
doctor says that whether it sends is not asked.
Mailgun sends to and from addresses with characters beyond ASCII before
their `@` (SMTPUTF8) through its HTTP API
(<https://documentation.mailgun.com/docs/mailgun/user-manual/internationalization/internationalization>);
herald writes such an address only where the table says
`utf8_addresses = true`, and on no other transport: Amazon SES takes ASCII
alone (<https://docs.aws.amazon.com/ses/latest/dg/send-email-raw.html>),
and the Gmail, Microsoft Graph, Postmark and Resend APIs document no such
address.

### `email-gmail`

Gmail, as the user who granted an OAuth client a refresh token with the
scope `https://www.googleapis.com/auth/gmail.send`, the least
`users.messages.send` takes
(<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages/send>).
herald exchanges the refresh token at `https://oauth2.googleapis.com/token`
for an access token it holds in memory alone, until shortly before it
ends, as the client `client_id` with its secret where it has one
(<https://developers.google.com/identity/protocols/oauth2/web-server>,
"Refreshing an access token"). Google limits how many refresh tokens a
client and user hold, and an older one stops working past the limit.
`herald doctor --online` asks for an access token, which sends nothing.

herald sends each part of an announcement as one message, whole, as an
upload of at most 36,700,160 bytes, the `maxSize` Gmail's discovery
document gives
(<https://gmail.googleapis.com/$discovery/rest?version=v1>). Gmail sends a
message to the addresses its `To`, `Cc` and `Bcc` fields name, and to no
other, so a route naming `bcc` is refused as the config loads unless the
destination says `blind_copies`: `"separate"` sends `to` and `cc` one
message and each blind copy a message of its own naming it alone in its
`Bcc` field; `"header"` writes every blind copy in one `Bcc` field and
relies on Gmail to remove it, and a provider that does not remove it shows
every recipient the blind copies, which `herald doctor` says of the
destination. A route saying `separately = true` sends each recipient a
message of its own instead.

### `email-gmail-service-account`

Gmail in a Google Workspace domain, as a service account the domain's
administrator delegated the scope
`https://www.googleapis.com/auth/gmail.send`, acting for the user `user`,
or for `from`'s address where `user` is unset. herald signs an assertion
with the service account's private key (RS256, lasting an hour) and
exchanges it at `https://oauth2.googleapis.com/token`
(<https://developers.google.com/identity/protocols/oauth2/service-account>);
the secret holds the PEM of the key file's `private_key`. Domain-wide delegation lets the service account act
for any user of the domain with each scope delegated to it, so delegate it
`gmail.send` alone; `herald doctor` says so of the destination. Messages,
blind copies and `separately` are as `email-gmail`'s.

### `email-graph`

Microsoft 365, through Microsoft Graph's `sendMail` from the mailbox of
`user`, or of `from`'s address where `user` is unset, as an app
registration granted the application permission `Mail.Send`
(<https://learn.microsoft.com/en-us/graph/api/user-sendmail?view=graph-rest-1.0&tabs=http>).
The app signs in with its client secret under its tenant for a token it
holds in memory alone
(<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>).
`cloud` names where it is registered: `public` (Office 365 GCC among it),
`gcc-high`, `dod`, or `china`, each reaching its own sign-in and Graph
hosts alone (<https://learn.microsoft.com/en-us/graph/deployments>). An
app granted `Mail.Send` as an application may send as any user of its
tenant; scope it to the mailboxes it sends from with RBAC for Applications
in Exchange Online
(<https://learn.microsoft.com/en-us/exchange/permissions-exo/application-rbac>).
`herald doctor --online` asks for a token, which sends nothing.

herald sends each part of an announcement as one message, whole, in
base64, of at most `request_bytes`: 3,000,000 bytes where unset, read from
Microsoft's "under 3 MB" for a single request
(<https://learn.microsoft.com/en-us/graph/outlook-large-attachments>), and
at most 150,000,000, the largest message size limit an Exchange Online
administrator sets
(<https://learn.microsoft.com/en-us/office365/servicedescriptions/exchange-online-service-description/exchange-online-limits>).
`max_bytes` is bounded by it.
Microsoft Graph takes the recipients from the message alone, so blind
copies and `separately` are as `email-gmail`'s.

### `email-postmark`

Postmark, through one server, as an address of a sender signature or
domain it confirmed, with the server's token, which the secret holds and
herald sends in `X-Postmark-Server-Token` to `https://api.postmarkapp.com`
alone, or to `endpoint` where the table names one, such as a proxy's
(<https://postmarkapp.com/developer/api/email-api>).
`message_stream` names the stream each message is sent through; the
server's default transactional stream where unset. `herald doctor --online`
reads the server (`GET /server`), which sends nothing, and says where it
is a sandbox, which delivers no message
(<https://postmarkapp.com/developer/api/server-api>).

Postmark takes a message's parts, not the message: herald gives it the
subject, the plain and HTML bodies, `to`, `cc` and `bcc`, the reply
address and its own `Auto-Submitted` field, and Postmark writes the
message. Postmark threads no message, so each later part of an
announcement is a message of its own. Each is sent with open and link
tracking off. Postmark takes at most 50 recipients across `to`, `cc` and
`bcc`, and requests of at most 10 MB
(<https://postmarkapp.com/developer/api/overview>). `herald doctor` says
both differences of the destination.

### `email-resend`

Resend, as an address of a domain it verified, with an API key, which the
secret holds and herald sends as a bearer token to `https://api.resend.com`
alone, or to `endpoint` where the table names one
(<https://resend.com/docs/api-reference/emails/send-email>). A key with
sending access alone is enough to send. Resend answers a sent email's
Message-ID (`GET /emails/{id}`), which herald names a later part's parent
by, only to a key with full access
(<https://resend.com/docs/api-reference/errors>). `herald doctor --online` lists the
account's domains (`GET /domains`), which sends nothing; a key with sending
access alone may not list them, so with one doctor says that whether it
sends is not asked (<https://resend.com/docs/api-reference/errors>).
Resend takes no tracking setting with a message: open and click tracking
are settings of the sending domain, which apply to every message sent from
it, off unless turned on in the domain's settings or by
`PATCH /domains/{id}`, and tracking only once the domain's tracking
subdomain is verified
(<https://resend.com/docs/dashboard/domains/tracking>). Where the key may
list domains, `herald doctor --online` says whether the domain herald
sends from tracks opens or clicks; with a key of sending access alone, it
cannot.

Resend takes a message's parts, not the message: herald gives it the
subject, the plain and HTML bodies, `to`, `cc` and `bcc`, the reply
address and its own `Auto-Submitted` field, and Resend writes the message,
once for each idempotency key herald sends with it. After the first part
is sent, herald reads back the Message-ID Resend gave it
(`GET /emails/{id}`, one more request), and each later part replies to it;
where none is read back, later parts are messages of their own
(<https://resend.com/docs/api-reference/emails/retrieve-email>). Resend
takes at most 50 addresses in `to`
(<https://resend.com/docs/api-reference/emails/send-email>), and herald
sends at most 50 recipients a message. `herald doctor` says both
differences of the destination.

### `email-smtp`

An SMTP server, as an address the user may send as, signed in to with a
user name and the password the secret holds. herald connects to `host` with
TLS from the first byte, on port 465 where `port` is unset (RFC 8314);
`tls = "starttls"` connects on 587 and upgrades in place, refusing a server
whose `EHLO` answer offers no `STARTTLS`, so nothing is sent in the clear
(RFC 3207), and ending the session where the server sent more after its
answer to `STARTTLS` before TLS began. Bytes sent then that herald has not
yet read stay with the platform: herald's own build and Node hand them to
the TLS handshake, which refuses them, but on a Worker
(`cloudflare:sockets`, whose `startTls()` runs in Cloudflare's network and
whose page does not say), on Deno Deploy and on Bun that is not verified,
so use `tls = "implicit"` there wherever the server takes it; `herald
doctor` notes a destination upgrading in place on those hosts. `auth` is `plain` where unset, or `login`; `auth = "xoauth2"`
with `oauth = "microsoft"` signs in as an app of Exchange Online
(`tenant`, `client_id`, `client_secret`, the app granted `SMTP.SendAsApp`
and its service principal the mailbox,
<https://learn.microsoft.com/en-us/exchange/client-developer/legacy-protocols/how-to-authenticate-an-imap-pop-smtp-application-by-using-oauth>),
or with `oauth = "google"` with a refresh token or a Workspace service
account, as Gmail's way in takes them. The host herald runs on opens the
connection: `herald doctor --layer` names those that open none and the
ports their providers block, port 25 among them on Workers, Lambda and
Azure. `herald doctor --online` connects, signs in and quits before
`MAIL FROM`, which sends nothing.

On every transport, a step sending several messages, as `separately` and
`blind_copies = "separate"` do, that fails after its first stops there and
sends nothing more; its refusal names by place, such as `to[1]` or
`bcc[0]`, which recipients received it and which missed it, and no
address.

### `git-branch`

A token that may push to the repository's `herald-state` branch
(`branch`): a fine-grained token or GitHub App limited to the one
repository with Contents: read and write, a classic token's `repo`, or a
workflow's own `GITHUB_TOKEN` with `contents: write`
(<https://docs.github.com/en/rest/authentication/permissions-required-for-github-apps#repository-permissions-for-contents>,
<https://docs.github.com/en/rest/repos/contents#create-or-update-file-contents>).
`token` is the secret `GITHUB_TOKEN` where absent, and `repository` the
run's own (`GITHUB_REPOSITORY`); a run outside the repository's own
Actions names `repository`. Before its first write a run reads the
branch; where there is none it makes the branch from a commit
of its own with no parent, holding one `README.md`, so none of the
repository's files or workflows ride on it. GitHub refuses a reference
that exists, so of two runs making it at once one names it and the other
writes on it. GitHub makes no reference in an empty repository
(<https://docs.github.com/en/rest/git/refs#create-a-reference>), so one
first commit on any branch comes before herald's first write (ADR-0005).

Where the branch holds records as an earlier herald kept them, herald
rewrites it as the store opens, whatever the command, and does not start
where it cannot finish; the token must be one that may push. An older herald
finds the rewritten branch empty and announces again, so every herald that
keeps its records there is upgraded together. The `forgejo-branch` and
`gitlab-branch` stores do the same (ADR-0156).

### `forgejo-branch`

A token that may push to the repository's `herald-state` branch: an
access token limited to the one repository, with `write:repository`
(<https://forgejo.org/docs/latest/user/token-scope/>). herald's first
write makes the branch in an empty repository, with a `README.md`; in one
that holds other branches it is made once, with no history, such as with
`git switch --orphan herald-state`, an empty commit and a push, as
Forgejo's API makes a new branch only from an existing one (`new_branch`
of `POST /repos/{owner}/{repo}/contents`) and makes no tree, commit or
reference of its own (ADR-0090).

### `gitlab-branch`

A token that may create commits on the project's `herald-state` branch
through GitLab's REST API: a fine-grained personal access token whose
project resources take Commit: Create, Branch: Read and Repository: Read
(<https://docs.gitlab.com/auth/tokens/fine_grained_access_tokens/>), and
Project: Read where herald makes the branch in an empty project, or a
project access token with the `api` scope and a role that may push to the
branch. The `api` scope reaches every API call the role may make in the
project, so the fine-grained token reaches the least. A CI/CD job token
cannot create commits through the API. herald's first write makes the
branch in an empty project, with a `README.md`; in one that holds other
branches it is made once, with no history, such as with `git switch --orphan herald-state`, an
empty commit and a push, as GitLab's commits API starts a new branch
from `start_branch` or `start_sha` alone
(<https://docs.gitlab.com/api/commits/#create-a-commit-with-multiple-files-and-actions>).
On GitLab Self-Managed and GitLab Dedicated, a
run in the project's CI/CD reaches its own instance; elsewhere the store's
`api` names it (ADR-0103).

### `repo-variables`

The store writes the repository's Actions variables with `token`, a
secret holding a token with the repository's Variables permission, which
no workflow's `GITHUB_TOKEN` can be given, or with `app`, a
`[github_apps.<name>]` table. With `app`, herald mints the App's
installation token itself, holding `actions_variables: write` on the store's
repository alone, keeps it in memory and mints the next one five minutes
before it expires; a token GitHub answers holding more is revoked unused.
The App is installed on the repository with the Variables repository
permission set to Read and write, and mints at the store's `api`.
`herald doctor` says which of the two the store writes with (ADR-0118).

```toml
[store]
kind = "repo-variables"
app = "variables"
key = { secret = "HERALD_STORE_KEY" }

[github_apps.variables]
client_id = "Iv23liABCDEF"
private_key = { secret = "HERALD_VARIABLES_KEY" }
```
