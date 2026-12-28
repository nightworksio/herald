# herald-live

herald's live checks (ADR-0120). Each check runs a herald binary against a
real service and reads the outcome back through that service's own API: the
message exists with the right content, the thread holds the further parts, the
pin is set, the edit is applied, the mail arrived with no `Bcc` header. Each
check cleans up what it made, whatever it found, save a Teams Workflows
webhook's post, which no app may delete.

A check whose credentials are not set is skipped: `cargo test` reports it as
ignored, nextest as skipped, and the run's summary names what it misses. A
check never runs halfway for want of a credential.

## Running them

`.github/workflows/live.yml` runs them weekly and by hand from `main`, in
the `live` environment, against a published release:

- the release's `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`
  binaries, its `herald-wasm-deno.tar.gz` and its
  `herald-component-spin.wasm` are downloaded and verified with
  `gh attestation verify` against `release-build.yml` at the release's tag;
- the hosts are deployed from the tag's `deploy/` tree, its `pkg/` replaced
  by the release's wasm module, Deno Deploy from the release's Deno archive
  itself, AWS Lambda with the `aarch64` binary and Spin with the release's
  component;
- the Action job runs the tag's `action.yml` on Linux, macOS and Windows,
  x64 and arm64, and checks the binary it ran names the release's version.

The run's inputs:

| Input | What it does |
|-------|--------------|
| `services` | Only the checks whose names hold it, such as `discord` or `resend::`; `action` runs the Action job alone. Every check where empty. |
| `release` | The release checked, by its tag. The newest release where empty. |

Locally, against any herald binary:

```sh
HERALD_LIVE_BIN=/path/to/herald HERALD_DISCORD_TOKEN=... HERALD_LIVE_DISCORD_CHANNEL=... \
  cargo test -p herald-live --test live -- discord::
```

The Workers checks also need `HERALD_LIVE_DEPLOY`, a `deploy/` directory whose
`pkg/` holds the wasm module, and `wrangler` on the `PATH`
(`npm ci --ignore-scripts --prefix deploy/tools` installs the
pinned one). The Lambda and Spin checks need that tree too, and the Deno,
Lambda and Spin checks the release's file their row of
[the binary under test](#the-binary-under-test) names. The Lambda checks run
`aws` and `sam`, the Deno checks `aws`, and the Spin check `spin` with its
`cloud` plugin, each from the `PATH`.

## The checks

| Check | What it proves | Needs |
|-------|----------------|-------|
| `discord::doctor_posts_a_test_message` | `herald doctor --online --post` posts its test message, read back by its embed's title and its route | Discord |
| `discord::an_announcement_is_threaded_pinned_edited_and_withdrawn` | a long release is posted with its first part, pinned, its further parts in a thread; the release edited edits the post; the release deleted deletes the post and its parts | Discord |
| `discord::a_bot_edits_its_message_in_an_archived_thread` | Discord takes an edit of the bot's message in a thread the bot archived, and the message reads as edited, as herald edits a long announcement's further parts in its archived threads | Discord |
| `discord::an_endpoint_check_and_a_signed_press_are_answered_as_discord_expects` | `herald server`, its Discord destination's `interactions.key` the public key of an Ed25519 pair the check makes, passes Discord's check of an Interactions Endpoint URL three times over at `/interactions/<destination>`, a PING signed over another body answered `401` and a signed one `200` with `{"type":1}` as `application/json`; and answers a Review press of a made-up post, signed over its timestamp and body as Discord signs one, at once as deferred and seen by the presser alone | the binary alone |
| `slack::doctor_posts_a_test_message` | `herald doctor --online --post` posts its test message, read back by its route | Slack |
| `slack::an_announcement_is_threaded_pinned_edited_and_withdrawn` | a long release is posted with its first part, pinned, its further parts as thread replies; the release edited edits the post; the release deleted deletes the post and its replies | Slack |
| `teams::a_bot_announcement_replies_in_its_thread_and_is_edited_and_withdrawn` | a release over the bot's 10000 characters is posted by the bot, its further parts replies in the post's thread through `replyChains`; the release edited edits the post; the release deleted deletes the post and its replies | Teams |
| `teams::a_workflows_webhook_posts_an_announcement` | a release posted through a Workflows webhook arrives in the channel; the post stays, as no app may delete a message another posted | Teams, a Workflows webhook |
| `matrix::doctor_posts_a_test_message` | `herald doctor --online --post` posts its test message, read back by its route | Matrix |
| `matrix::an_announcement_is_threaded_pinned_edited_and_withdrawn` | a release over 16 KiB is posted with its first part, pinned, its further parts in an `m.thread`; the release edited sends an `m.replace` of the post; the release deleted redacts it | Matrix |
| `mastodon::doctor_posts_a_test_status` | `herald doctor --online --post` posts its test status, read back by its route | Mastodon |
| `mastodon::an_announcement_is_replied_to_edited_and_withdrawn` | a release over one status is posted, its further parts as replies; the release edited edits the status; the release deleted deletes it | Mastodon |
| `ses::doctor_posts_a_test_message`, `postmark::…`, `graph::…`, `mailgun::us_…`, `eu_…`, `au_…` | `herald doctor --online --post` sends its test message through the provider, and it arrives in the To mailbox | the provider, the mailboxes |
| `ses::a_two_part_announcement_threads_and_its_blind_copy_is_delivered`, and the same of `postmark`, `graph` and each Mailgun region | a two-part announcement arrives threaded, `To` and `Cc` as written, no `Bcc` header in any copy, the blind copy in its own mailbox; Mailgun's with `require_tls = true` | the provider, the mailboxes, a bcc mailbox |
| `postmark::a_message_is_sent_with_opens_and_links_untracked` | Postmark's message details say `TrackOpens: false` and `TrackLinks: None` | Postmark |
| `resend::an_email_is_read_back_through_resend` | `GET /emails/{id}` names the message's `message_id` at once, its `to` and `cc` as written, and Resend delivers it | Resend |
| `resend::a_two_part_announcement_threads_and_shows_no_bcc` | the second message's `In-Reply-To` and `References` name the first's `Message-ID`, `To` and `Cc` arrive as written, no `Bcc` header | Resend, the mailboxes |
| `resend::a_blind_copy_is_delivered` | the blind copy arrives in its own mailbox, with no `Bcc` header in either copy | Resend, the mailboxes, a bcc mailbox |
| `gmail::a_service_account_sends_as_its_user` | a Workspace service account sends as its user, threaded, no `Bcc` header | Gmail by service account, the mailboxes |
| `gmail::a_refresh_token_sends` | a refresh token sends, threaded, no `Bcc` header | Gmail by refresh token, the mailboxes |
| `gmail::separate_blind_copies_are_delivered` | `blind_copies = "separate"`: the blind copy arrives, no `Bcc` header in either copy | Gmail by service account, the mailboxes, a bcc mailbox |
| `gmail::header_blind_copies_are_delivered_unshown` | `blind_copies = "header"`: the same | Gmail by service account, the mailboxes, a bcc mailbox |
| `workers::a_deployed_worker_answers_and_passes_discord_s_endpoint_check` | the Worker shim, deployed by wrangler under a name of its own on workers.dev with a Durable Object store, answers `/healthz` and passes Discord's check of an Interactions Endpoint URL three times over, as `herald server` does above, each request after the first reaching the store anew; it is deleted after | Cloudflare |
| `workers::a_deployed_worker_announces_an_app_event` | the deployed Worker takes an app event and posts it to Discord | Cloudflare, Discord |
| `deno::a_deployed_app_answers` | the release's Deno archive, deployed through Deno Deploy's API as an app of its own with a `dynamodb` store in a table the check makes, answers `/healthz`; the app and the table are deleted after | Deno Deploy, AWS |
| `deno::a_deployed_app_announces_an_app_event` | the deployed app takes an app event and posts it to Discord | Deno Deploy, AWS, Discord |
| `lambda::a_deployed_function_answers` | the release's `aarch64` binary, deployed by SAM with the tag's `template.yaml` as a stack of its own, its package in an S3 bucket, its records in a table and its secrets in a Secrets Manager secret the check makes, answers `/healthz` at its function URL; the stack, the bucket, the secret and the table are deleted after | AWS |
| `lambda::a_deployed_function_announces_an_app_event` | the deployed function, given Discord's token in its Secrets Manager secret, takes an app event and posts it to Discord | AWS, Discord |
| `spin::a_deployed_app_answers` | the release's Spin component, deployed by `spin cloud deploy` with the tag's `spin.toml` as an app of its own on Fermyon Cloud with a `sqlite` store in a database linked to it, answers `/healthz`; the app and the database are deleted after | Fermyon Cloud |
| `gitlab::a_branch_store_announces_a_release_once` | `announce --from gitlab` with the `gitlab-branch` store posts a release once, keeps its records on the branch, and a second run sends nothing | GitLab, Discord |
| `gitlab::a_branch_store_starts_in_an_empty_project` | the same, the store in a new empty project | GitLab, Discord |
| `gitlab::a_branch_store_reads_a_directory_past_its_first_page` | 101 ledger entries seeded on a new branch as herald 0.3.1 kept them, the one GitLab's first page of 100 leaves out sealed with another key: `housekeep` rewrites the branch and names that one alone as unreadable | GitLab, Discord |
| `forgejo::a_branch_store_starts_in_an_empty_repository_and_announces_a_release_once` | `announce --from forgejo` with the `forgejo-branch` store, in a new empty repository, posts a release of a second new repository once, its first write making the store's branch, and a second run sends nothing | Forgejo, Discord |

## What each needs

Every name is read from the environment; live.yml hands each from the `live`
environment's secrets or its variables, as the column says. A unit test keeps
live.yml and the checks' needs in step.

### The binary under test

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_BIN` | set by live.yml | the herald binary under test |
| `HERALD_LIVE_DEPLOY` | set by live.yml | the `deploy/` tree the hosts are deployed from, its `pkg/` holding the wasm module |
| `HERALD_LIVE_DENO` | set by live.yml | the release's `herald-wasm-deno.tar.gz`, unpacked: the directory holding its `deno/` and `pkg/` |
| `HERALD_LIVE_LAMBDA_BIN` | set by live.yml | the release's `aarch64-unknown-linux-musl` herald binary |
| `HERALD_LIVE_SPIN_COMPONENT` | set by live.yml | the release's `herald-component-spin.wasm` |

### Discord

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_DISCORD_TOKEN` | secret | a bot token |
| `HERALD_LIVE_DISCORD_CHANNEL` | variable | the private text channel the checks post in, by id: the routes of the Workers, Deno Deploy, Lambda, GitLab and Forgejo checks say `private = true` |

The bot needs, in that channel: View Channel, Send Messages, Embed Links,
Read Message History, Create Public Threads, Send Messages in Threads, Manage
Threads (herald renames its threads, and the check deletes them) and Pin
Messages. `.docs/security.md` names what each is for.

### Slack

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_SLACK_TOKEN` | secret | a bot token (`xoxb-`) with `chat:write`, `users:read`, `channels:history` (or `groups:history` in a private channel), `pins:read` and `pins:write` |
| `HERALD_LIVE_SLACK_CHANNEL` | variable | the channel the checks post in, by id, which the bot has joined |

### Microsoft Teams

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_TEAMS_APP_ID` | variable | the bot's Microsoft App ID, of a single-tenant app registration |
| `HERALD_LIVE_TEAMS_APP_PASSWORD` | secret | its client secret |
| `HERALD_LIVE_TEAMS_TENANT` | variable | the tenant's id, where the app is registered and the team is |
| `HERALD_LIVE_TEAMS_TEAM` | variable | the team's group id, where the bot's Teams app is installed |
| `HERALD_LIVE_TEAMS_CHANNEL` | variable | the team's channel the checks post in, by id (`19:…@thread.tacv2`) |
| `HERALD_LIVE_TEAMS_WEBHOOK` | secret | the URL of a workflow whose trigger is "When a Teams webhook request is received", triggered by anyone, posting to that channel |

The checks read the channel through Microsoft Graph as the bot's app: its
Teams app's manifest asks for the resource-specific consent permission
`ChannelMessage.Read.Group`, granted when it is installed in the team.

### Matrix

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_MATRIX_HOMESERVER` | variable | the homeserver's base URL |
| `HERALD_LIVE_MATRIX_TOKEN` | secret | the bot account's access token |
| `HERALD_LIVE_MATRIX_ROOM` | variable | the room the checks post in, by id; the bot has joined it with the power level to pin and redact |

### Mastodon

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_MASTODON_SERVER` | variable | the server's base URL |
| `HERALD_LIVE_MASTODON_TOKEN` | secret | the account's access token, granted `write:statuses`, `read:statuses` and `read:accounts` |

The checks post with `visibility = "private"`, to the account's followers.

### The mailboxes

The email checks read what arrived through the Gmail API, as the recipients.

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_MAILBOX_ACCOUNT` | variable | a Google Workspace service account's address |
| `HERALD_LIVE_MAILBOX_KEY` | secret | its private key: the `private_key` PEM of its JSON key file |
| `HERALD_LIVE_MAIL_TO` | variable | the address each message is written to: a mailbox of that Workspace, a `+tag` allowed |
| `HERALD_LIVE_MAIL_CC` | variable | the address in each message's `Cc` |
| `HERALD_LIVE_MAIL_BCC` | variable | the blind copy's address: a mailbox of that Workspace other than `HERALD_LIVE_MAIL_TO`'s |

The service account is granted domain-wide delegation in the Workspace's
admin console for `https://www.googleapis.com/auth/gmail.readonly` alone, and
reads the `To` and `Bcc` mailboxes as their users.

### Resend

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_RESEND_API_KEY` | secret | an API key with full access: a sending key cannot read sent emails |
| `HERALD_LIVE_RESEND_FROM` | variable | the address the checks send from, on a domain Resend verified |

### Amazon SES

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_SES_ACCESS_KEY_ID` | variable | an IAM access key's id, of a user or role allowed `ses:SendRawEmail` and `ses:SendEmail` on the sending identity alone |
| `HERALD_LIVE_SES_SECRET_ACCESS_KEY` | secret | its secret access key |
| `HERALD_LIVE_SES_REGION` | variable | the region the identity was verified in |
| `HERALD_LIVE_SES_FROM` | variable | the address sent from, of a verified identity; out of the sandbox, or the mailboxes verified too |

### Mailgun

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_MAILGUN_US_API_KEY`, `_EU_`, `_AU_` | secret | a sending key of the region's domain, or the account's API key |
| `HERALD_LIVE_MAILGUN_US_DOMAIN`, `_EU_`, `_AU_` | variable | the region's sending domain; the checks send as `live@` it |

Each region's checks run where its two names are set.

### Postmark

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_POSTMARK_SERVER_TOKEN` | secret | the server token of the server the checks send through, which also reads its outbound messages |
| `HERALD_LIVE_POSTMARK_FROM` | variable | a sender signature's address, or one on a verified domain |

### Microsoft Graph

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_GRAPH_TENANT` | variable | the Microsoft Entra tenant's id |
| `HERALD_LIVE_GRAPH_CLIENT_ID` | variable | the app registration's client id |
| `HERALD_LIVE_GRAPH_CLIENT_SECRET` | secret | its client secret; the app holds `Mail.Send` as an application permission, limited to the sending mailbox by Exchange Online RBAC for Applications |
| `HERALD_LIVE_GRAPH_FROM` | variable | the mailbox sent from |

### Gmail

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_GMAIL_FROM` | variable | the Workspace user each message is sent as |
| `HERALD_LIVE_GMAIL_ACCOUNT` | variable | a service account granted domain-wide delegation for `https://www.googleapis.com/auth/gmail.send` |
| `HERALD_LIVE_GMAIL_KEY` | secret | its private key, the `private_key` PEM of its JSON key file |
| `HERALD_LIVE_GMAIL_CLIENT_ID` | variable | an OAuth client's id |
| `HERALD_LIVE_GMAIL_CLIENT_SECRET` | secret | that client's secret |
| `HERALD_LIVE_GMAIL_REFRESH_TOKEN` | secret | a refresh token `HERALD_LIVE_GMAIL_FROM` granted that client for `https://www.googleapis.com/auth/gmail.send` |

The service-account checks need the first three, the refresh-token check
the first and the last three.

### Cloudflare Workers

| Name | Kept as | What it is |
|------|---------|------------|
| `CLOUDFLARE_API_TOKEN` | secret | an API token from Cloudflare's "Edit Cloudflare Workers" template, limited to the one account |
| `CLOUDFLARE_ACCOUNT_ID` | variable | that account's id; the account has a workers.dev subdomain |

### AWS

The Deno Deploy and AWS Lambda checks make their resources in one AWS
account, each named `herald-live-` and a stamp of the check's own.

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_AWS_ACCESS_KEY_ID` | variable | an IAM user's access key id, allowed what the list below names |
| `HERALD_LIVE_AWS_SECRET_ACCESS_KEY` | secret | its secret access key |
| `HERALD_LIVE_AWS_REGION` | variable | the region the checks make their resources in, such as `eu-west-1` |

The checks run the AWS CLI and SAM as that user. It is allowed, each on
resources named `herald-live-*` alone where the action takes a resource:

- `dynamodb:CreateTable`, `DescribeTable` and `DeleteTable`;
- `secretsmanager:CreateSecret`, `DescribeSecret` and `DeleteSecret`, for
  the function's secret;
- `s3:CreateBucket`, `ListBucket`, `DeleteBucket`, `PutObject`, `GetObject`
  and `DeleteObject`, where SAM puts the function's package;
- `cloudformation:CreateChangeSet` (also on
  `arn:aws:cloudformation:<region>:aws:transform/Serverless-2016-10-31`),
  `DescribeChangeSet`, `ExecuteChangeSet`, `ListChangeSets`,
  `DescribeStacks`, `DescribeStackEvents`, `GetTemplate`,
  `GetTemplateSummary` and `DeleteStack`;
- what the stack makes and deletes: `iam:CreateRole`, `DeleteRole`,
  `GetRole`, `PutRolePolicy`, `DeleteRolePolicy`, `AttachRolePolicy`,
  `DetachRolePolicy`, `TagRole` and `PassRole` (to `lambda.amazonaws.com` and
  `scheduler.amazonaws.com`); `lambda:CreateFunction`, `GetFunction`,
  `DeleteFunction`, `UpdateFunctionConfiguration`, `GetFunctionConfiguration`,
  `TagResource`, `AddPermission`, `RemovePermission`, `CreateFunctionUrlConfig`,
  `GetFunctionUrlConfig` and `DeleteFunctionUrlConfig`;
  `logs:CreateLogGroup`, `DeleteLogGroup`, `PutRetentionPolicy` and
  `DescribeLogGroups`; `scheduler:CreateSchedule`, `GetSchedule` and
  `DeleteSchedule`.

AWS documents no least set of permissions for SAM; this list is what SAM
CLI calls and what the template makes. The function's own role is
the template's: `DynamoDBCrudPolicy` on the check's table, and
`secretsmanager:GetSecretValue` on the check's secret, alone.

### Deno Deploy

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_DENO_TOKEN` | secret | an organization access token (`ddo_`), from the organization's Settings, Access Tokens; the API scopes it to that organization |
| `HERALD_LIVE_DYNAMODB_ACCESS_KEY_ID` | variable | the access key id the deployed app keeps its records with: an IAM user allowed `dynamodb:GetItem`, `PutItem`, `UpdateItem`, `DeleteItem` and `Query` on `table/herald-live-*` alone |
| `HERALD_LIVE_DYNAMODB_SECRET_ACCESS_KEY` | secret | its secret access key |

The app is created and deployed through Deno Deploy's REST API, given the
store's key and Discord's token as secret environment variables, and
deleted through it after. Deno Deploy's `deno-kv` needs a database the
organization provisions and assigns to the app in its dashboard or with the
`deno deploy` CLI, which runs the newest `@deno/deploy` from JSR; the checks
keep their records in DynamoDB instead, which they make and delete through
AWS's own API.

### Spin on Fermyon Cloud

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_FERMYON_TOKEN` | secret | a Fermyon Cloud personal access token, from User Settings |

The check runs `spin cloud login` with the token, keeping the login in a
directory of its own, deploys with `--link sqlite:default=<name>`, and
deletes the app and the database with `spin cloud` after, read back through
Fermyon Cloud's API. An account on the Starter plan holds one SQLite
database: the check's, while it runs. herald on Spin reads its secrets from
its environment, which Fermyon Cloud is given only in `spin.toml`, so no
Spin check announces.

### Hosts without a check

- **Fastly Compute:** the release ships no Fastly package; the service is
  built with `fastly compute build`.

### GitLab

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_GITLAB_TOKEN` | secret | a project access token of the test project, role Maintainer, scope `api` |
| `HERALD_LIVE_GITLAB_PROJECT` | variable | the test project, by its full path, with at least one commit on its default branch |
| `HERALD_LIVE_GITLAB_GROUP_TOKEN` | secret | a group access token of the checks' own group, role Owner, scope `api` |
| `HERALD_LIVE_GITLAB_GROUP` | variable | that group, by its full path |
| `HERALD_LIVE_GITLAB_URL` | variable | a self-managed instance's web root; GitLab.com where unset |

The test project's token creates and deletes the releases, tags and
branches the checks make there, and herald's store and source use it. The
empty-project check creates a private project in the group with the group's
token, keeps herald's records there with it, and deletes the project after;
GitLab.com keeps a deleted project for its retention period before it is
gone. The paging check seeds its records in one commit on a branch of its
own made from the default branch, and deletes the branch after;
`housekeep` there reads each of the 101 records with two requests, more
than the 100 a minute GitLab.com's Free plan lets one user make.

### Forgejo

| Name | Kept as | What it is |
|------|---------|------------|
| `HERALD_LIVE_FORGEJO_TOKEN` | secret | an access token of the account the checks make their repositories under, scope `write:repository` |
| `HERALD_LIVE_FORGEJO_URL` | variable | another Forgejo's web root; Codeberg where unset |

The check makes two private repositories under the token's account, one
with a first commit and one empty, and deletes both after.

## Left to a person

These are judged by eye or need a person's press: a press reaches herald
signed by the platform, from the presser's own client. The one check that
signs a press stands in for Discord with a key of its own, and judges
herald's answer to it alone.

- **Rendering:** a Teams card on desktop and mobile, its backslash escapes and
  its buttons; Element's thread fallback; an email thread in a mail client.
- **Notifications:** a Teams mention pill and activity-feed notification, and
  that an edit with mentions does not notify again.
- **Presses:** Review, Done, Confirm and Subscribe presses on Discord, Slack,
  Teams and Matrix, the answer shown to the presser alone, and the lines they
  post.
- **GitLab approval:** `approve = "as-person"` with its device flow,
  `approve_token`'s hand-over page in a browser, and `approve_bot`, each
  started by a press.
- **Tenancy only an organisation holds:** a Slack Enterprise Grid org-installed
  app, and Teams in GCC High, DoD and the China cloud.
