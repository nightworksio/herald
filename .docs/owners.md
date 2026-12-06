# Every repository an owner holds

A forge source can name an `owner`, an organization, GitLab group or user,
in place of a `repository`. Each round lists the owner's repositories and
polls each one it takes on its own, with its own cursor:

```toml
[sources.plugins]
kind = "github"
owner = "lemonfiber"
include = ["plugin-*"]
exclude = ["plugin-template"]
token = { secret = "GITHUB_TOKEN" }
```

`include` and `exclude` are case-insensitive name globs (`*`, `?`, `[...]`),
and `exclude` wins. `topics` and `language` take any of their values, and
`properties` (GitHub's custom properties) needs every named property to hold
one of its values. Archived repositories, forks and templates are left out
unless `archived`, `fork` or `template` is true, and only public
repositories are taken unless `visibility` names `private` or `internal`. A
GitLab group's subgroups are included unless `subgroups = false`. A user's
listing on GitHub holds the repositories anyone may see. The listing is
asked at the same `api` as everything else, so GitHub Enterprise Server,
GHE.com and self-managed GitLab work alike.

A repository found after the first listing announces only what it publishes
after it was found; the members of the first listing announce their newest
`backfill`. A repository that leaves the selection stops being polled at
once, and its cursor is kept for `keep_members` ("30d") in case it comes
back. Each page of the listing is asked with its `ETag`, so an unchanged
owner costs one request per page and one for the page after the last. A
listing that fails keeps the members the last one found. A listing over
`most_listed` (10000 repositories before the filters) or a selection over
`most_members` (1000, at most 100000) refuses the source for the round and
names the setting.

A route that takes private or internal repositories must say its place is
private with `private = true`; otherwise the config does not load, and an
event whose `event.origin` says not everyone may see its repository reaches
only `private` routes, from an owner's member and a single repository alike.
A repository whose visibility the forge does not name counts as private.
`[doctor] private_to_public = "warn"` loads such a config and doctor names
the route, and `"allow"` says nothing. Each member is checked against the
current filters every round, and a listing kept for other filters, another
owner or another `api` is read whole. `herald doctor --online` lists each owner and
names any two repositories, of one owner or of two, that would announce as
the same project.

A member file names the repositories an owner source takes, and the filters
narrow it. It is a TOML or JSON file beside the config, read once as the
config loads, or a file in a repository on the same forge, read through its
API with the source's token each round and asked with its `ETag`. `tables`
names the arrays that list repositories and `key` the field naming each one
("name" where absent); an entry matches a repository's name or full path,
ignoring case. `herald doctor --online` names the entries the owner does
not hold.

```toml
[sources.org]
kind = "github"
owner = "lemonfiber"
members = { repository = "lemonfiber/spec", path = "30-repos/repos.toml", ref = "main" }
tables = ["repo", "ungoverned"]
project = "{{ repository.owner }}/{{ repository.name }}"
webhook = { secret = "HERALD_WEBHOOK" }
```

`project` names the project a member's events are announced as, from
`repository.name`, `path`, `owner`, `id`, `topics`, `properties` and
`visibility`; a template that reads anything else does not load. An owner
source takes webhooks from each repository and from the organization. A
delivery is announced only where the repository is one the owner holds and
the filters take by what the payload names, and only where the owner's last
membership record holds it when the work runs, so poll the source as well. A delivery
reaches a public route only where both it and the record say the
repository is public.

A GitHub owner with a `token` polls its members through GraphQL, 50 to a
request (`graphql_batch`, at most 100): one request asks each member's
newest releases by tag, and a second asks in full only those holding one
not yet seen. `transport = "rest"` polls each member with its own request,
as an owner without a token does, and `transport = "graphql"` insists on
GraphQL. The endpoint sits beside `api` (`/api/graphql` on a GitHub
Enterprise Server, `/graphql` on GitHub and GHE.com); `graphql` names
another on the same host.
`transport = "events"` reads the owner's events once a round, with its
`ETag`, and polls only the members a published release names (or a new
tag, where a member takes tags), and those never polled; where the events do not reach back to the last read, every
member is polled.

A GitLab owner with a `token` polls its members through GitLab's GraphQL
API the same way, asking each batch's projects by id; `transport =
"graphql"` asks it without a token too, as public projects need none. The
endpoint sits beside `api` (`/api/graphql` beside `/api/v4`, under any
relative root). GitLab's GraphQL API lists no tags or packages, so an owner
whose members take tags or packages polls each over REST, and does not
load with `transport = "graphql"`. A Forgejo owner polls each member over
REST; `transport = "feed"` reads the organization's or user's activity
feed once a round instead and polls only the members it names publishing a
Release (or pushing a tag, where a member takes tags), as GitHub's events
do: `feed_page` activities to a page (50, at most 200) and `feed_pages`
pages back (3, at most 12).

`[sources.<owner>.repositories."<glob>"]` overrides `project`, `signals`,
`prerelease`, `routes` and `routes_only` for the repositories a glob names, each key settled by the narrowest glob setting
it: one without wildcards before one with, and otherwise the one naming
more characters. Two equally narrow globs that set one key and could name
one repository do not load. A repository's admin controls its
name, topics and properties, so no member announces as a project another
member, source or app announces as: such a member is withheld and
reported until the two differ.

`discovery = "push"` lists the owner only where the source holds no
listing, its filters changed, or a delivery said the owner's repositories
changed (ADR-0041); `"list"`, the default, lists it each round. GitHub's
`repository` and `installation_repositories` events and Forgejo's
`repository` event, from a repository the owner holds, have herald list
the owner again and poll it at once, under either setting. herald reads no
GitLab event of a project joining a group, so doctor names a GitLab source
discovering by push, one that names no webhook, and one on a layer with
no endpoint.

A GitHub source can read as a GitHub App in place of a `token`. herald
mints an installation token before each round, keeps it in memory, and
mints the next one five minutes before it expires:

```toml
[github_apps.herald]
client_id = "Iv23liABCDEF"
private_key = { secret = "HERALD_APP_KEY" }
webhook = { secret = "HERALD_APP_WEBHOOK" }

[sources.org]
kind = "github"
owner = "lemonfiber"
app = "herald"
```

`store_token = true` keeps each token in the store as well, so a later run
reads it in place of minting one. The token, good for an hour at most, is
then a credential at rest: herald encrypts it with AES-256-GCM under a key
derived from the App's private key, bound to its record and its expiry so
it opens nowhere else and never later, and a store that keeps no records
refuses the setting. A token the store does not keep is still read with:
the round notes it for each source, naming the store, and
`herald doctor --online` names a store that refuses it. `app_id` may stand in for `client_id`. The private key is read as GitHub
hands it out (PKCS#1) or as PKCS#8. `api` names GitHub Enterprise Server's
or GHE.com's REST API, and every source naming the App reads the same host.
The owner's installation is looked up as an organization's, then a
user's, and a repository's at the repository; `installation` fixes its id.
A source whose token could not be minted is not polled that round, and
says why. The App's webhooks arrive at `/hooks/app/<name>`, and each
delivery goes to every source reading as the App that takes it: an owner
source whose owner holds the repository, or the source of that repository.

GitLab sends a group's own webhooks only on Premium or Ultimate. On Free,
`member_hooks` gives each member a project webhook of its own, pointing at
`<[server] url>/hooks/<source>` and signed with the source's `webhook`:
`"setup"` registers them when you run `herald hooks <source>` (`--url`
names herald's address in place of `[server] url`), and `"round"` has each
poll round register one on a member that has none, which needs a token with
the `api` scope that may maintain each project. `"off"`, the default,
leaves the group to its own webhook or to polling. `herald doctor --online`
names each member with no webhook to herald, and under `"round"` a token
without the `api` scope.
