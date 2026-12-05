# Deployments

A GitHub or GitLab source whose `signals` include `"deployment"` announces
the repository's deployments as `deployment` events, each in the state it
reached (ADR-0113). An owner source announces its members', and a member
override's `signals` chooses them per repository. GitHub Enterprise Server,
GHE.com and GitLab self-managed take them as the public instances do.

```toml
[sources.web]
kind = "github"
repository = "acme/web"
signals = ["release", "deployment"]
deployments = { environments = ["staging", "production"], announce = "each" }
```

## The keys

| Key | What it chooses | Where absent |
|-----|-----------------|--------------|
| `deployments.environments` | the environments, as globs | every environment |
| `deployments.states` | the states a deployment is announced in | the states one ends in under `"final"`, every state under `"each"` |
| `deployments.production` | `true`: production deployments alone; `false`: the others | both |
| `deployments.announce` | `"final"`: a post for each state a deployment ends in; `"each"`: one post, edited to each state | `"final"` |

## The states

One vocabulary on every forge, in GitHub's words where GitHub has one:

| State | GitHub | GitLab |
|-------|--------|--------|
| `queued` | `queued` | `created` |
| `pending` | `pending`, and a deployment made with no status yet | |
| `waiting` | `waiting` | `blocked` |
| `in_progress` | `in_progress` | `running` |
| `success` | `success` | `success` |
| `failure` | `failure` | `failed` |
| `error` | `error` | |
| `inactive` | `inactive` | |
| `cancelled` | | `canceled` |
| `skipped` | | `skipped` |
| `approved` | | `approved` (Premium, Ultimate, from 19.3) |
| `rejected` | | `rejected` (Premium, Ultimate, from 19.3) |

A deployment ends in `success`, `failure`, `error`, `cancelled` or
`skipped`; `announce = "final"` takes only those, and refuses a `states`
naming another.

## The event

Its title says where it went and what it reached, as `Deployment of v1.2.0
to production succeeded`; its body is the status's description, else the
deployment's on GitHub and the commit's title on GitLab, cut to 4 KiB. Its
`environment` link opens the address the environment serves at, and its
`log` link the deployment's log or job, each where the forge names one.

| Attribute | Holds |
|-----------|-------|
| `signal` | `deployment` |
| `environment` | the environment's name |
| `state` | the state it reached |
| `production` | whether the environment is production: GitHub's `production_environment`, else whether it is named `production`; GitLab's tier `production` |
| `tier` | GitLab's tier of the environment: `production`, `staging`, `testing`, `development` or `other` |
| `ref` | the branch, tag or commit it deployed, on GitHub |
| `version` | `ref` where it reads as a version, as `v1.2.0` |
| `commit` | the commit, GitLab's short SHA |
| `task` | GitHub's task, as `deploy` |
| `creator` | who made it |
| `id` | the forge's id of the deployment |

Under `announce = "final"` each state is an event of its own,
`<host>/<repository id>/deployment/<id>/<state>`. Under `announce = "each"`
every state shares `<host>/<repository id>/deployment/<id>`: the first
posts, and each later one edits that post where the route's destination
edits, as an edited Release's post is (ADR-0034), and a group's post
edits to its member's later state the same way. A state reached before
the one a post shows, delivered late, leaves the post as it is. A Slack
incoming webhook and the markers store leave the first state's post, and
doctor names the route.

## A release train in one post

A route that groups by version (ADR-0045) gathers a Release and its
deployments into one post, edited as each lands:

```toml
[[routes]]
id = "train"
sources = ["web"]
kinds = ["release", "deployment"]
destination = "discord"
group = { key = "{{ event.attributes.version }}", mode = "edit", window = "1d" }
template = "train"

[templates.train]
title = "{{ group.key }}"
body = "{% for member in events %}- {{ member.title }}\n{% endfor %}"
```

A deployment whose `ref` is no version, and every one GitLab's hook
delivers, is announced alone.

## How deployments reach herald

| Path | GitHub, GHE.com, GitHub Enterprise Server | GitLab |
|------|-------------------------------------------|--------|
| Webhook | `deployment`, `deployment_status`: the repository's, the owner's, a GitHub App's (Deployments: read) | Deployment Hook (`deployment_events`), the project's, a member hook herald registers, or a group's (Premium, Ultimate) |
| A workflow run | `herald announce --from github` in a workflow `on: deployment_status` | |

GitHub sends no webhook and starts no workflow run for an `inactive`
state. GitLab's hook names no reference, so a deployment it delivers
carries no `ref` or `version`. A poll reads no deployments. A private or
internal repository's deployments reach only private routes while
`[doctor] private_to_public` refuses.

## Forgejo, Gitea and deployers outside a forge

Forgejo and Gitea record no deployment, so a Forgejo source refuses
`"deployment"` as the config loads. A Forgejo Actions job, Argo CD, a
Kubernetes operator or any deployer announces one as an app's event of
kind `deployment`, with the same attributes, which `herald:deployment`
renders and a route groups as a forge's:

```sh
herald announce --app ci --event - <<'EOF'
{
  "kind": "deployment",
  "id": "web-v1.2.0-production-success",
  "project": "web",
  "title": "Deployment of v1.2.0 to production succeeded",
  "attributes": {
    "environment": "production",
    "state": "success",
    "production": true,
    "ref": "v1.2.0",
    "version": "v1.2.0"
  },
  "links": { "environment": "https://web.example", "log": "https://ci.example/runs/7" }
}
EOF
```

Each state is an event of its own, by an id of its own. A declared kind
(`[kinds.<name>]`, ADR-0018) carries facts the `deployment` kind does not,
such as a region, with a template of its own.
