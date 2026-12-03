# Importing an old setup

`herald import` reads what already announces a project, the GitHub app in
Slack or Teams, a forge's chat webhooks or a workflow's announcing steps,
writes what has an equivalent into `herald.toml`, and names what has none
([ADR-0097](decisions/0097-an-import-reads-what-it-may-maps-what-has-an-equivalent-names-what-has-none-and-writes-secret-names-only.md)).
It names each secret the config needs and writes no secret's value
anywhere but, under `--store-secrets`, into the forge's own secret store.
It never removes the old setup.

```sh
herald import webhooks --forge github --repo acme/app --token-secret HOOKS_TOKEN --print
herald import github-chat --from slack --channel C0123456789 < subscriptions.txt
herald import workflows --dir .github/workflows --repo acme/app
```

## What every import does

1. It reads, and tells each item it read on a line of its own:
   `hook 12 of acme/app: release: mapped`, `…: push: mapped partly: a tag is
   announced; a branch's push or creation has no equivalent`, `…: fork: no
   equivalent: herald announces no forks`, or `…: not read` for what it does
   not know.
2. It writes destinations, sources and routes, one route per kind and
   place, or the shipped `herald:announce-releases` preset for a webhook
   that announces releases alone. Into an existing config it adds what is
   new, each name made free where it is taken; a new config starts with the
   schema line, `version = 1` and the store a first run picks.
3. It loads the result as a run would and prints it. Where it does not
   load, nothing is written. `--print` (or `--dry-run`) stops here; else it
   asks before writing, and `--yes` writes without asking.
4. It names each secret to set, `Set the secret HERALD_DISCORD_WEBHOOK to
   the URL shown on hook 12 of acme/app's page in the forge's settings`,
   and ends: "Your old setup still posts; switch it off after `herald
   doctor --online --post` passes, or each event posts twice."

Where nothing read maps, it says so, writes nothing and exits 1; declined,
it exits 1 too.

## `herald import github-chat`

Paste the `/github subscribe` and `/github unsubscribe` commands, or the
output of `/github subscribe list features`, on standard input, ended by an
empty line.

| Flag | What it sets |
|------|--------------|
| `--from slack\|teams` | The chat the GitHub app is in. |
| `--channel` | The channel's id: `C0123456789` on Slack, `19:…@thread.tacv2` on Teams; asked where not given. |
| `--app-id` | The Teams bot's Microsoft App ID; asked on Teams where not given. |
| `--tenant` | The id or domain of the Microsoft Entra tenant the Teams bot's app is registered in; asked on Teams where not given. |
| `--api` | The GitHub Enterprise Server's or GHE.com tenant's API base, where the repositories are there. |

The subscriptions are written to the chat's bot destination, each with
the features the GitHub app documents as its defaults where none is
named. `issues`, `pulls`, `releases` and `workflows` map; `commits`,
`deployments`, `reviews`, `comments`, `branches` and `discussions` have no
equivalent. A `+label:` filter and a `workflows:{…}` filter's names, events
and branches become the source's filters; its actors have no equivalent,
so runs by others are announced too.

## `herald import webhooks`

| Flag | What it sets |
|------|--------------|
| `--forge github\|gitlab\|forgejo` | The forge. |
| `--repo`, `--org`, `--group` | One of: a repository's path (`owner/name`, or a GitLab project's full path), a GitHub or Forgejo organization, a GitLab group's full path. |
| `--token-secret NAME` | The environment variable holding a token that reads the hooks. |
| `--api` | The API base of a GitHub Enterprise Server, GHE.com, or a self-managed GitLab or Forgejo. |
| `--store-secrets` | Store each hook's URL into the forge's secret store (below). |
| `--app-secret ID KEY` | On GitHub, the variables holding the App's id or client ID and its private key. |
| `--write-token-secret NAME` | On GitLab or Forgejo, the variable holding the token that writes. |
| `--replace` | Replace a secret of the same name that exists. |

Each answer is read through a closed list of fields; every other field,
Forgejo's `authorization_header` among them, is dropped unread. A hook's
URL is read for its host alone: Discord, Slack, Slack's government cloud
(`hooks.slack-gov.com`), Teams Workflows (`*.logic.azure.com`,
`*.powerplatform.com`) and, on Forgejo, Matrix. An Office 365 connector's
URL (`*.webhook.office.com`) maps to a Teams destination whose Workflows
webhook is made anew. A hook that is off, or posts elsewhere, is told and
not written. A listing longer than 1,000 hooks is refused; import a
narrower scope.

| Forge event | Maps to |
|-------------|---------|
| GitHub `release`, `pull_request`, `issues`, `milestone`, `package`, `registry_package` | that kind |
| GitHub `workflow_run`; `check_run`, `check_suite`, `status` | runs, from Actions; from checks |
| GitHub `code_scanning_alert`, `dependabot_alert`, `secret_scanning_alert`, `repository_vulnerability_alert` | alerts |
| GitHub and Forgejo `push`, `create` | tags, partly |
| GitHub `*` | every kind, partly |
| GitLab `releases`, `tag_push`, `merge_requests`, `issues`, `confidential_issues`, `pipeline`, `milestone`, `vulnerability` | that kind; confidential issues to a private route alone |
| Forgejo `release`, `issues`, `pull_request`, `package` | that kind |
| Forgejo `action_run_failure`, `action_run_success`, `workflow_run_*` that end | runs, of that conclusion |
| pushes, commits, comments, reviews, deployments, wiki pages, forks, stars, members, jobs, feature flags, emoji, GitLab incident alerts | no equivalent |

What each forge documents the read token needs:

- GitHub: the Webhooks permission (read) on the repository; on the
  organization, held by an organization owner.
- GitLab: the Maintainer or Owner role on the project for its hooks and
  integrations, the Owner role on a group for its hooks; GitLab names no
  token scope for them, and `read_api` is the scope it documents as
  granting read access to the API.
- Forgejo: its documentation names no role or scope for hooks; its
  token-scope page puts `/repos/*` under `read:repository` and `orgs/*`
  under `read:organization`, and its API lets a repository's owner or admin
  collaborators list the repository's hooks and an organization's owners
  the organization's.

### `--store-secrets`

Each hook's URL is written into the forge's secret store, with
`--replace` replacing one of the same name, and the output names each
secret and whether it was stored, nothing of its value. It writes into one
repository, so it takes `--repo`.

- **GitHub**: an Actions secret, sealed in a libsodium sealed box under
  the repository's public key. The App named by `--app-secret` mints a
  token last, for the one repository, asking `secrets: write`,
  `repository_hooks: read` and `metadata: read`; a token GitHub answers
  as holding anything else is revoked at once and never used. The hook's
  URL is read again with that token, and the token is revoked once done,
  on failure too. A personal access token is refused.
- **GitLab**: a masked, unprotected CI/CD variable of the project, its
  value taken raw. The write token must hold the `api` scope alone, be
  active, hold no granular scopes, and its user must hold the Maintainer
  role on the project, each checked before the write.
- **Forgejo**: an Actions secret. The token's user must be an admin of
  the repository, checked before the write; Forgejo writes a secret for the
  repository's owner or a site administrator alone.

Not stored, each named with the page its URL is set from: an
organization's or group's hook, a GitLab integration's webhook (GitLab
does not document reading it back), a GitLab hook whose URL holds masked
variables, an Office 365 connector's URL, and a Forgejo Matrix hook's
access token. An answer that echoes a value back, as GitLab's variables
API does, is read for its status alone.

## `herald import workflows`

| Flag | What it sets |
|------|--------------|
| `--dir` | The directory of workflow files; `.github/workflows`, or `.forgejo/workflows` with `--forge forgejo`, where not given. |
| `--forge github\|forgejo` | The forge they run on. |
| `--repo` | The repository, `owner/name`; asked, its default the checkout's remote. |
| `--api` | The forge's API base, where it is not the public instance's. |

Each `.yml` and `.yaml` file is read, no further than 1 MiB. One larger,
one not UTF-8 or not YAML, and one holding more than 100,000 values or
nesting deeper than 64 levels once its anchors' aliases are expanded,
counted before it is loaded, is listed as not read; a file that cannot be
opened or read stops the import. The known announcing actions are
recognised by `uses:` at any ref, their trigger read as the kinds they
announce, and each `${{ secrets.X }}` they take becomes `{ secret = "X" }`,
so the secret keeps its name; an unknown `uses:` is listed as having no
equivalent.
