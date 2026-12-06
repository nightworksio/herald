# ADR-0130: A forge source announces its deployments in one vocabulary, each state ending in a post or editing one

**Status:** Accepted
**Date:** 2026-12-05

## Context

A release reached chat through herald, but whether it reached staging and
production did not: teams built an app event by hand in each deploy job.
GitHub, GitHub Enterprise Server and GHE.com record deployments and their
statuses, and GitLab records a project's deployments to its environments;
Forgejo and Gitea record none.

What each forge offers, read on 2026-12-05:

- **GitHub.** The `deployment` webhook ("A deployment was created") and
  `deployment_status` ("A new deployment status was created"), each with
  the one action `created`, on a repository's, an organization's and a
  GitHub App's hooks; a GitHub App receives them only with read access to
  Deployments, and "a webhook event is not fired for deployment statuses
  with an inactive state"
  ([webhook events](https://docs.github.com/en/webhooks/webhook-events-and-payloads#deployment_status)).
  A status's state is `error`, `failure`, `inactive`, `in_progress`,
  `queued`, `pending` or `success`
  ([deployment statuses](https://docs.github.com/en/rest/deployments/statuses)),
  and GraphQL's `DeploymentStatusState` adds `WAITING`. A deployment names
  `production_environment`, "true when environment is production and false
  otherwise" where it is not given
  ([deployments](https://docs.github.com/en/rest/deployments/deployments)).
  A workflow runs `on: deployment` and `on: deployment_status`, never for
  an `inactive` state
  ([events that trigger workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows)).
  GitHub Enterprise Server 3.22 documents the same events and fields.
- **GitLab** (gitlab.com and self-managed, docs of GitLab 19.7). The
  Deployment Hook, `X-Gitlab-Event: Deployment Hook`, fires as a deployment
  starts, succeeds, fails, is cancelled, is blocked, and from 19.3 on
  Premium and Ultimate is approved or rejected; its `status` is `running`,
  `success`, `failed`, `canceled`, `blocked`, `approved` or `rejected`. It
  names the environment, its tier and external URL, the job's URL, the
  commit's short SHA and title, and the user, and no reference
  ([webhook events](https://docs.gitlab.com/user/project/integrations/webhook_events/#deployment-events)).
  A project hook subscribes to it by `deployment_events`
  ([project webhooks API](https://docs.gitlab.com/api/project_webhooks/)).
- **Forgejo and Gitea.** Codeberg's API description, Forgejo
  `17.0.0-126-64d5b6b+gitea-1.22.0`, holds no path and no field naming a
  deployment (`https://codeberg.org/swagger.v1.json`).

## Decision

1. **A kind and a signal.** Kind `deployment`, not versioned; signal
   `deployment`, off unless `signals` names it, per source and per member
   override. An event carries `environment` and `state`, and where its
   forge names them `production`, `tier` (GitLab's), `ref`, `commit`,
   `task` (GitHub's), `creator` and `id`; its `environment` link opens the
   address the environment serves at and its `log` link the deployment's
   log, each where it is a web address. Its title is `Deployment of <ref>
   to <environment> <what it reached>`, as `Deployment of v1.2.0 to
   production succeeded`, without `of <ref>` where the forge names no
   reference, and its body the status's description, else the
   deployment's (GitHub) or the commit's title (GitLab), cut to 4 KiB.
2. **One vocabulary on every forge, in GitHub's words where it has one,**
   as a run's conclusions are (ADR-0050 decision 2). GitHub's states read
   as they are, in any case; GitLab's `created`, `blocked`, `running`,
   `failed` and `canceled` read as `queued`, `waiting`, `in_progress`,
   `failure` and `cancelled`, and its `success`, `skipped`, `approved` and
   `rejected` as they are. GitHub's `deployment` event, a deployment made
   with no status yet, reads as `pending`. A state no forge names here
   announces nothing.
3. **Production.** GitHub's `production_environment` says whether a
   deployment is to production, and where it is absent the environment
   named `production` is, as GitHub's own default. A GitLab deployment is
   to production where its environment's tier is `production`.
4. **A version groups a release train's deployments.** A deployment whose
   `ref` reads as a version, an optional `v` and two or more numbers
   joined by `.` with any pre-release or build part, carries it as
   `version`. A route's `group = { key = "{{ event.attributes.version }}" }`
   (ADR-0045) then gathers a Release and its deployments to staging and
   production into one post, edited as each comes where `mode = "edit"`;
   a deployment with no version is announced alone. GitLab's hook names
   no reference, so a deployment it delivers carries neither.
5. **`deployments` narrows per source.** `environments` as globs,
   `states`, `production` (true for production alone, false for the
   others), and `announce`. `announce` is the source's, in this table,
   since a deployment's identity, and so whether its states share a post,
   is set where its event is made. A `deployments` without `deployment` in the
   signals, an empty `states`, a glob that cannot be read, and a state no
   deployment ends in under `announce = "final"` are refused.
6. **Each state ends in a post, or edits one.** `announce = "final"`, the
   default, announces each state a deployment ends in (`success`,
   `failure`, `error`, `cancelled`, `skipped`, the default `states`) as an
   event of its own, `<host>/<repository id>/deployment/<id>/<state>`.
   `announce = "each"` announces every state chosen (each where `states`
   is absent) under one identity, `<host>/<repository id>/deployment/<id>`,
   so the first posts and each later state edits that post with
   ADR-0034's steps where the route's destination edits; elsewhere the
   first state's post stays, and doctor names the route. The markers store
   edits no post. A post's ledger record keeps when the state it shows was
   reached, and a state reached before it, delivered late, leaves the post
   as it is. A member of a group (ADR-0045) reaching a later state edits
   the group's post the same way.
7. **How deployments reach herald.** GitHub's `deployment` and
   `deployment_status` webhooks, on the repository, the owner and a GitHub
   App, and GitLab's Deployment Hook announce at once; a GitLab member
   hook herald registers subscribes to `deployment_events` where the
   member takes deployments. `herald announce --from github` reads a
   workflow run's own `deployment` or `deployment_status` event. A
   deployment is born with its repository's origin, so a private or
   internal repository's reaches only private routes while `[doctor]
   private_to_public` refuses. A poll reads none, and doctor says how they
   come. GitHub sends no `inactive` state.
8. **Forgejo refuses the signal at load,** naming why and pointing at an
   app's event: an app, a Forgejo Actions job or a deployer outside any
   forge sends an event of kind `deployment` with the same attributes
   (ADR-0015, ADR-0018), which `herald:deployment` renders and a route
   groups as a forge's. That path takes the shipped `deployment` kind and
   no kind of its own, as a kind's name is words joined by `-` and takes
   no `herald:` prefix; a declared kind (`[kinds.<name>]`) carries facts
   the `deployment` kind does not.
9. **What it needs.** A GitHub App delivering deployments needs
   Deployments: read, on the generated permissions page and in `herald
   doctor --permissions` (ADR-0100). `herald:deployment` is shipped
   (ADR-0095), and `herald import` maps GitHub's `deployment` and
   `deployment_status` hooks and workflow triggers, the GitHub app's
   `deployments` feature and GitLab's `deployment_events` to the signal
   (ADR-0097).

## Consequences

- A deploy job needs no hand-built app event on GitHub or GitLab: the
  forge's own record of it reaches chat, narrowed by environment and state.
- A release train's Release and deployments become one living post where a
  route groups by version.
- `announce = "each"` costs one edit per state on a destination that
  edits, and leaves the first state's post elsewhere.
- Forgejo's deployments come only from an app's events.
