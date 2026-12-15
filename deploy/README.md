# Deploying herald

herald runs as one native binary, one wasm module, one `wasi:http` component
or one Fastly Compute service (ADR-0017). The native binary is the CLI,
`herald server` and `herald lambda`. The wasm module runs behind a thin shim
on each JavaScript host below.

`herald doctor --layer <host>` names what a config asks for that a host
cannot serve. It also says what asks the host for rounds: the cron the files
here ship, a poll every five minutes and housekeeping hourly (both every five
minutes on Lambda), and where the config's `[schedule]` disagrees with it.
On the worker layer it reads the Worker's own `wrangler.toml` beside the
config, or where `--wrangler <path>` names it, for its cron triggers,
`HERALD_HOUSEKEEP_CRON` and the bindings the config reaches through: the D1
database or Durable Object `[store]` keeps records in, the Durable Object
holding sessions and each Workers AI model's `[ai]` binding
([ADR-0116](../.docs/decisions/0116-doctor-reads-the-worker-s-own-wrangler-toml-for-its-cron-triggers-and-the-bindings-the-config-reaches-through.md)).

| Host | Shim | Stores | Rounds |
|------|------|--------|--------|
| Cloudflare Workers | `worker/` | `d1`, `durable-object`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | cron triggers |
| Deno | `deno/` | `deno-kv`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | `Deno.cron` |
| Node and Bun | `node/` | `sqlite`, `postgres`, `deno-kv`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | the config's `[schedule]` |
| AWS Lambda | `lambda/` | `postgres`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | an EventBridge schedule |
| Azure Functions | `azure/` | `sqlite`, `postgres`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | timer triggers |
| `wasmtime serve`, wasmCloud and other `wasi:http` hosts | `component/` | `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | `POST /round/*` |
| Spin | `spin/` | `sqlite`, `postgres`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | `POST /round/*` |
| Spin with neither SQLite nor models, as Akamai Functions | `spin/spin-postgres.toml` | `postgres`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | `POST /round/*` |
| Fastly Compute | `fastly/` | `fastly-kv`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | `POST /round/*` |
| A container, Compose, Kubernetes and Helm | `compose/`, `kubernetes/`, `helm/herald/` | `sqlite`, `postgres`, `dynamodb`, `git-branch`, `forgejo-branch`, `gitlab-branch`, `markers`, `repo-variables` | the config's `[schedule]` |

On every host that keeps `sqlite`, a transaction waits up to the store's
`busy` (5s) for the file's lock. On every host that keeps `postgres`, making a
connection gives up after the store's `connect_timeout` (10s), and the database
cancels a statement after `statement_timeout` (30s). herald keeps one
connection, and makes it again when the database closes it. A transaction that
was already on that connection fails and is not run again.

## The container image

`ghcr.io/nightworksio/herald` runs `herald server` as user 65532 on a
distroless static base, for `linux/amd64` and `linux/arm64`. Each release tags
it with its version, and a release that is not a prerelease also with its minor
and major versions. It is signed with cosign keylessly and carries
attestations of its provenance and of its SPDX and CycloneDX SBOMs, each made
by herald's reusable build workflow, `.github/workflows/release-build.yml`,
which the release workflow calls for a release tag. Check the version you run
against that workflow and its tag as
[SECURITY.md](../SECURITY.md#verifying-a-release) says.

| Path or setting | What it holds |
|-----------------|---------------|
| `/etc/herald/herald.toml` | the config, as `HERALD_CONFIG` names it |
| `/run/secrets` | a file per secret, as `HERALD_SECRETS_DIR` names it |
| `/var/lib/herald` | the volume SQLite keeps its file in, named in the config as `path = "/var/lib/herald/herald.sqlite"` |
| `HERALD_LISTEN` | `0.0.0.0:8080`, where the server listens |

Its health check is `herald health`, which asks the server's `/healthz` and
exits 0 where it answers.

## Compose

`compose/compose.yaml` runs the image with SQLite on a volume, reading
`compose/herald.toml` and each secret from a file under `compose/secrets/`.
`compose/compose.postgres.yaml`, added with `-f`, keeps records in a Postgres
beside it, reading `compose/herald.postgres.toml`. Its
`secrets/HERALD_POSTGRES_URL` is
`postgres://herald:<password>@postgres/herald?sslmode=disable`, with the
password `secrets/POSTGRES_PASSWORD` holds. The port is published on
`127.0.0.1` alone, for a reverse proxy in front of it to reach. A proxy
that serves herald beside a site of its own under `[server] base` forwards
the host's root `/.well-known/herald`, `/.well-known/webfinger` and
`/.well-known/nodeinfo` to herald as well, as
[`.docs/federation.md`](../.docs/federation.md#on-a-shared-site-under-a-base)
shows.

```sh
docker run --rm ghcr.io/nightworksio/herald:0 init | head -n 1 | cut -d= -f2- > secrets/HERALD_MARKER_SECRET
docker compose up -d --wait
docker compose -f compose.yaml -f compose.postgres.yaml up -d --wait
```

## Kubernetes

`kubernetes/` is a kustomization: one replica with a volume claim for SQLite,
the config as a ConfigMap made from `kubernetes/herald.toml`, and secrets from
the Secret `herald-secrets`, mounted at `/run/secrets`.

```sh
kubectl create secret generic herald-secrets --from-file=HERALD_MARKER_SECRET=./marker
kubectl apply -k kubernetes/
```

## Helm

The chart in `helm/herald/` is pushed with each release to
`oci://ghcr.io/nightworksio/charts/herald`, signed and attested as the image
is. `config` holds `herald.toml` but for its `[server]` and `[schedule]`
tables, which `server.*` and `schedule.*` write, each key the config's own.
`server.listen` also sets `HERALD_LISTEN`, which the image sets to
`0.0.0.0:8080`, and the container's port.
`secrets.values` makes the Secret, or `secrets.existingSecret` names one.

```sh
helm install herald oci://ghcr.io/nightworksio/charts/herald --version 0.1.0 \
  --set-file config=herald.toml --set server.jobs=16 --set schedule.poll=10m \
  --set secrets.existingSecret=herald-secrets
```

## Building the wasm module

`deploy/build.sh` builds `herald-wasm` for `wasm32-unknown-unknown` and
writes its bindings to `deploy/pkg`, which every JavaScript shim imports. It
needs `wasm-bindgen` at the version `Cargo.lock` pins.
`deploy/build.sh <directory> models` writes a build with the `models` feature
to `<directory>` instead.

Each release attaches the module built, one archive per platform,
`herald-wasm-deno.tar.gz` and `herald-wasm-worker.tar.gz`, and
`herald-wasm-worker-models.tar.gz`, the Worker with a build that has the
`models` feature (ADR-0131). Each holds `pkg/`, the platform's directory and
every module they import but your `herald.toml`, laid out as `deploy/` is,
and carries its provenance attestation and SBOMs as every release file does
([SECURITY.md](../SECURITY.md#verifying-a-release)).

## Secrets

Every shim reads the secrets `herald.toml` names from the host's own
environment or secret store: `wrangler secret put` on a Worker, and the
process environment on Deno, Node and Bun.

A process reads a secret from its environment, from the file its
`<NAME>_FILE` variable names, or from the file named as it is in the directory
`HERALD_SECRETS_DIR` names. Each file is read when the secret is asked for,
less one line ending. `herald lambda` also reads the AWS Secrets Manager
secret `HERALD_SECRETS_ARN` names ([below](#aws-lambda)). A secret given more
than one way is refused, naming the clash.

## Requests herald makes on others' behalf

herald fetches ActivityPub actors' keys and delivers to their inboxes only on
public HTTPS origins. The Node, Bun and Deno shims resolve each such host
themselves, and connect only where every address it resolves to is public. A
Worker's `fetch` reaches no private network. The component and the Fastly
service resolve nothing themselves, so they fetch nothing of this until told
their host's egress is guarded, as
[below](#fetching-on-others-behalf-where-herald-cannot-resolve-names) says.

## From the Action

`command: deploy` of herald's Action deploys a release's archive from your
repository (ADR-0136). It runs `herald doctor --layer <host>` on the config,
with `tree`'s `worker/wrangler.toml` as the Worker's own where it holds one,
and stops at anything it lacks there; downloads the release's archive for
`host`, checks it against the release's `SHA256SUMS` and verifies its
attestation as it does the binary's; lays `tree`, a directory of your
repository laid out as `deploy/` is, over the archive; and puts the config
where the entry point reads it. `tree` replaces none of the archive's files
but `worker/wrangler.toml` and `worker/files.mjs`. A job a `pull_request` or
`pull_request_target` event starts deploys nothing.

- `host: worker` sets up Node 24 and runs `wrangler deploy` from `worker/`,
  at the version `deploy/tools` locks, with `cloudflare-api-token` and
  `cloudflare-account-id`, which reach wrangler alone. `models: true` deploys
  `herald-wasm-worker-models.tar.gz`. Give your `wrangler.toml`, with your D1
  database's id where the store is `d1`, as `tree`'s `worker/wrangler.toml`.
- `host: deno` makes a new revision of the Deno Deploy app `deno-app` with
  `deno-token`, an organization access token sent to `api.deno.com` alone,
  and waits until it starts. The config is laid at the archive's root, so
  create the app once with the entrypoint `deno/main.ts` and `HERALD_CONFIG`
  set to `/app/src/herald.toml`, beside the secrets in its environment
  variables.

```yaml
on:
  push:
    branches: [main]

permissions:
  contents: read

concurrency:
  group: herald-deploy

jobs:
  deploy:
    runs-on: ubuntu-latest
    environment: deploy
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - uses: nightworksio/herald@<commit-sha>
        with:
          command: deploy
          host: worker
          tree: deploy
          cloudflare-api-token: ${{ secrets.CLOUDFLARE_API_TOKEN }}
          cloudflare-account-id: ${{ vars.CLOUDFLARE_ACCOUNT_ID }}
```

## Cloudflare Workers

Put `herald.toml` beside `worker/wrangler.toml`, list any template files it
names in `worker/files.mjs`, and run `wrangler deploy` from `worker/`, or
deploy it [from the Action](#from-the-action).

- `[store] kind = "d1"` reads the `HERALD_DB` binding: create the database
  with `wrangler d1 create herald` and set its id in `wrangler.toml`.
- `[store] kind = "durable-object"` keeps records in the `HeraldObject`
  Durable Object's SQLite storage, through the `HERALD` binding. The
  Worker reaches the object through its `transaction` method, which
  `worker.mjs` answers with the wasm module's `answer`, so `worker/`,
  `host.mjs` and `pkg/` are deployed from one release together.
- Where `[store] tokens` holds a token, as `herald token store` prints it,
  the Worker serves either store's database at `/store`, running only
  the statements herald keeps its records with; with none, it serves no
  such path. The CLI reaches the store there: set `[server] url` to the
  Worker's address and `HERALD_STORE_TOKEN`, or the secret `[store] token`
  names, to that token. Whoever holds it reads and writes every record the
  store keeps
  ([ADR-0119](../.docs/decisions/0119-the-cli-reaches-a-store-a-worker-keeps-through-the-worker-s-store-endpoint-with-a-store-token.md)).
- A request's work runs after its answer, through `waitUntil`.
- The cron `HERALD_HOUSEKEEP_CRON` names keeps house; every other cron polls.
- Each cron also wakes the Durable Object that holds the sessions a
  destination takes commands over: a Discord gateway, Slack's Socket Mode or a
  Matrix sync. `HERALD_SESSIONS_BINDING` names its binding, `HERALD` where
  unset, and `HERALD_SESSIONS_OBJECT` the object's name, `herald` where unset.
  Without the binding, no session is held.
- A webhook that wakes a merge queue with `applied_by = "server"` sets the
  alarm of the Durable Object `HERALD_WAKE_OBJECT` names (`merge` where
  unset), through the binding `HERALD_WAKE_BINDING` names (`HERALD` where
  unset), and that alarm takes the queue's steps, one alarm at a time.
- A model with `kind = "workers-ai"` and `binding = "AI"` is asked through
  the Workers AI binding `wrangler.toml` names as `[ai] binding = "AI"`, in a
  build with the `models` feature: `herald-wasm-worker-models.tar.gz`, or
  `deploy/build.sh deploy/pkg models`
  ([`.docs/deciders.md`](../.docs/deciders.md)).

## Deno

Run `deno run --allow-read --allow-net --allow-env --allow-sys
--unstable-cron --unstable-kv deploy/deno/main.ts` beside `herald.toml`.
`HERALD_CONFIG` names another config file. It listens on `HERALD_LISTEN`, or
where unset on the config's `[server] listen`. `HERALD_POLL_CRON` and
`HERALD_HOUSEKEEP_CRON` set the rounds' crons, every five minutes and hourly
where unset.

Deno's documentation says Deno Deploy will be sunset in April 2027, and
[Deno's post of 2026-10-09](https://deno.com/blog/cloudflare) offers its
paying customers help moving to Cloudflare Workers. Until then the shim
runs on Deno Deploy too, on the port Deno Deploy gives it: the Action
deploys it there ([from the Action](#from-the-action)), as herald's live
checks do, and a Worker serves the same module
([above](#cloudflare-workers)).

## Node and Bun

Run `node deploy/node/server.mjs` or `bun deploy/node/server.mjs` beside
`herald.toml`. The server listens on `HERALD_LISTEN`, or where unset on
the config's `[server] listen` (`127.0.0.1:8080` by default), and runs
each round at the period the config's `[schedule]` names. `HERALD_CONFIG`
names another config file; files it names are read beside it, or in a
directory its `[files] allowed` names inside one `HERALD_FILES_ALLOWED` lists
([.docs/files.md](../.docs/files.md)).

- `sqlite` uses `node:sqlite` on Node 24 or newer, and `bun:sqlite` on Bun.
  The file is readable by its owner alone.
- `postgres` needs the `pg` package installed beside the shim.
- `deno-kv` needs the `@deno/kv` package installed beside the shim.
- `HERALD_TIMEOUT_MS` bounds each request herald sends in place of the
  config's `[http] total`.

## AWS Lambda

Put the `herald` binary from the release's
`herald-aarch64-unknown-linux-musl.tar.gz` and `herald.toml` beside
`lambda/bootstrap`, and deploy `lambda/template.yaml` with SAM.

- The function answers its URL at once and hands the work a request leaves
  to itself as an event invocation.
- The `Rounds` schedule polls, keeps house and forgets the keys read longest
  ago.
- `Table` names the DynamoDB table the function may read and write.
- `Secrets` names, by its ARN, the Secrets Manager secret holding herald's
  secrets: one JSON object of each secret's name and its value, such as
  `{"HERALD_WEBHOOK": "..."}`. The function reads it once, before its first
  invocation, from `HERALD_SECRETS_ARN`, with its own role, which may read
  that secret and no other (ADR-0135). A secret also set in the function's
  environment is refused as given twice. `herald doctor --online` reads the
  same secret, where `HERALD_SECRETS_ARN` names it, with the AWS credentials
  where it runs.
- `Memory`, `Timeout` and `LogRetention` size the function and its logs: 256
  MB, 900 seconds and 30 days where not given.
- `Concurrency` reserves how many invocations may run at once; none is
  reserved where it is empty. An announcement's lease outlasts the longest
  invocation, so two invocations never send one announcement's steps
  twice.

## Asking for a round over HTTP

Every host runs a round when asked over HTTP: `POST /round/poll`,
`/round/report`, `/round/merge` or `/round/housekeep`, carrying
`Authorization: Bearer` and the secret `HERALD_ROUND_SECRET`. A poll announces
every report whose window began after its sources; `/round/report`
announces the reports alone, for a host that times them apart. With that secret unset, no request runs a round. The
`wasi:http` component, Spin and Fastly Compute have no timer of their own, so
call them this way from any scheduler.

## Merge queues

A merge round takes the steps of herald's own merge queues ([`.docs/merging.md`](../.docs/merging.md)) with
`applied_by = "rounds"`, and, on the host serving herald's endpoint, those
with `"server"`. Every poll round is followed by a merge round, and `POST
/round/merge` asks for one alone. A webhook of a `"server"` queue's
source also wakes its steps, each host by its own deferral:

| Host | What a webhook wakes |
|------|----------------------|
| A container, Node and Bun, Azure Functions | The work left after the answer |
| AWS Lambda | The event invocation the function hands itself |
| Cloudflare Workers | The alarm of a Durable Object of its own, which runs one at a time |
| Deno, `wasi:http` hosts, Spin | Nothing: their merge rounds step the queue |
| Fastly Compute | No step is taken: it has no timer to pause between reads of a head it updated |

A host loads no queue whose `update_wait`, with `[server.work] spare`, does
not fit within one invocation's limit below, and none whose steps its rounds
alone take with a `wait` no longer than the period between them.

## `wasi:http` hosts

Each release pushes the component as an OCI artifact,
`ghcr.io/nightworksio/herald-component`, its Spin build as
`ghcr.io/nightworksio/herald-component-spin`, and its build for a Spin host
with neither SQLite nor models as
`ghcr.io/nightworksio/herald-component-spin-postgres`, each signed and
attested as the image is. Fetch one with `wkg oci pull`, or build it with `cargo build --release --target wasm32-wasip2 -p herald-wasi`, which
needs a clang that targets wasm. Run `wasmtime serve -Scli --dir=. herald_wasi.wasm`
beside `herald.toml`, passing secrets with `--env`. `HERALD_CONFIG` names another
config file, and `HERALD_TIMEOUT_MS` bounds each request herald sends in place
of the config's `[http] total`. `HERALD_HOST` names the host the component runs
on, which decides the stores it opens and what it serves: `wasi` where unset,
`spin` in `spin/spin.toml`, and `spin-postgres` in `spin/spin-postgres.toml`.
A component refuses a name that is not a host
it runs on.

## Fetching on others' behalf where herald cannot resolve names

ActivityPub fetches and delivers to whatever origin an actor names. The
`wasi:http` component, Spin and Fastly Compute resolve names out of herald's
sight, so herald can refuse a private address written literally but not a name
that resolves to one; the `wasi:http` component and Spin refuse a special-use
name, such as `localhost`, as well. These hosts refuse every such fetch, and
ActivityPub with it, until `HERALD_EGRESS_GUARDED` is `true`. Set it, in the
environment or Fastly's Config Store, only once the host's own egress refuses
private, loopback and link-local addresses. Routes to configured origins are
unaffected.

## Spin

Build with `--features spin` as well, and run `spin up` from `spin/`. `sqlite`
keeps records in Spin's database `default`, or the one `HERALD_SPIN_DATABASE`
names, and `postgres` connects to the store's URL. A component built with this
feature runs on Spin alone. Built with `--features spin-postgres` in its place,
it reads Spin's variables and keeps records in `postgres` or a store that needs
only HTTP, and imports neither Spin's SQLite nor its models interface, for a
Spin host that offers neither: the host `spin-postgres`, which
`herald doctor --layer spin-postgres` checks a config against. Run it with
`spin up -f spin-postgres.toml` from `spin/`, which names the host and the
config as variables rather than in `environment`, admits any Postgres server
in `allowed_outbound_hosts` beside any HTTPS origin, and gives the component
the key-value store `default`.

Both Spin builds keep records through Lunarlight's Spin stores, which import
`spin:postgres/postgres@4.1.0` and, in the `spin` build, `spin:sqlite/sqlite@3.1.0`,
so they run on Spin 4.0 or newer. `postgres` reaches its database over TLS
unless the store's URL sets `sslmode=disable`: a URL that sets no `sslmode`,
or `prefer`, is given `sslmode=require`, so a Postgres server without TLS is
named with `sslmode=disable`.

The Spin build reads each variable and secret first from the Spin application
variables the component is given, named in lower case: `HERALD_DISCORD_TOKEN`
is `herald_discord_token`. Where the component is given none by that name, or
an empty one, it reads its environment: `environment` in `spin.toml`, or
`spin up --env`. Declare each secret the config names in `spin.toml`, as
`spin/spin.toml` declares `HERALD_ROUND_SECRET`:

```toml
[variables]
herald_discord_token = { required = true, secret = true }

[component.herald.variables]
herald_discord_token = "{{ herald_discord_token }}"
```

and give its value with `spin up --variable herald_discord_token=…`,
`SPIN_VARIABLE_HERALD_DISCORD_TOKEN`, or a Vault or Azure Key Vault provider
in the runtime config
([application variables](https://spinframework.dev/v3/variables),
[providers](https://spinframework.dev/v3/dynamic-configuration)). A secret
whose variable the provider cannot read is not read from the environment
instead. Settings such as `HERALD_LOG_LEVEL` and `HERALD_SPIN_DATABASE` are
read the same way, a variable first.

- **Fermyon Cloud** takes a variable's value from `spin deploy --variable`
  and `spin cloud variables set`, and keeps it encrypted
  ([variables](https://developer.fermyon.com/cloud/variables)). `spin deploy`
  uploads `spin.toml` with the app, its `environment` included, so give every
  secret as a variable there.
- **Akamai Functions** runs Spin 4.0 or newer, and takes a variable's value
  from `spin aka deploy --variable`, encrypted at rest and in transit
  ([variables](https://techdocs.akamai.com/akamai-functions/docs/deploy-app-variables),
  [secrets](https://techdocs.akamai.com/akamai-functions/docs/secure-an-akamai-function)).
  A variable holds at most 1024 bytes, and all of an app's at most 4096
  together, so a PEM private key, such as a GitHub App's, does not fit in
  one. Its docs name no component environment, so give every other secret
  as a variable. It offers no SQLite, so build with `--features spin-postgres` and
  keep records in `postgres` or a store that needs only HTTP
  ([quotas and limits](https://techdocs.akamai.com/akamai-functions/docs/quotas-and-limits)).

A secret too long for a variable is kept in pieces in the key-value store
`default`, the one store Akamai Functions offers
([key-value store](https://techdocs.akamai.com/akamai-functions/docs/use-the-key-value-store)).
Where the component is given no variable by a secret's name, or an empty one,
the Spin build reads the keys `<spin name>.1`, `<spin name>.2` and on, and
joins their values in order up to the first missing key: `HERALD_APP_KEY`'s
PEM, split into values of at most 1024 bytes, is kept as `herald_app_key.1`,
`herald_app_key.2` and on. A secret is kept in at most 16 pieces; a 17th is
refused, and so are pieces that do not join into UTF-8 text. List the store in
the component, as `spin/spin-postgres.toml` does:

```toml
[component.herald]
key_value_stores = ["default"]
```

A component not given the store reads no pieces.

The pieces writer writes them. It is a component of its own,
`herald-pieces-writer.wasm` in each release and
`ghcr.io/nightworksio/herald-pieces-writer` (build it with
`cargo build --release --target wasm32-wasip2 -p herald-pieces-writer`).
Akamai Functions keeps a key-value store to one application, so the writer
runs in herald's: `spin/spin-postgres-pieces.toml` is `spin-postgres.toml`
with the writer added at `/pieces/...`. herald itself writes no piece.
Deploy the writer only while the pieces are set up:

1. Deploy herald with the writer, its own secret a fresh random value of at
   least 32 characters, used for this setup alone
   ([deploy](https://techdocs.akamai.com/akamai-functions/docs/aka-command-reference#spin-aka-deploy)):

   ```sh
   writer="$(openssl rand -hex 32)"
   spin aka deploy --file spin-postgres-pieces.toml --variable "herald_pieces_secret=${writer}"
   ```

2. Write each secret by its herald name, its value the request's body:

   ```sh
   curl --fail-with-body -X PUT -H "Authorization: Bearer ${writer}" \
     --data-binary @app-key.pem https://<app>/pieces/HERALD_APP_KEY
   ```

   The writer answers `HERALD_APP_KEY is kept in 2 pieces`. It sets each
   piece in order, then deletes every later key up to `herald_app_key.17`, so
   nothing of a longer value written before is joined. `DELETE` on the same
   path removes every piece of the secret.

3. Deploy herald again without the writer, with `--file spin-postgres.toml`.
   The store keeps its values across an application's updates, and the
   writer, its route and its secret are gone.

The writer answers nothing while its secret is unset or shorter than 32
characters, and refuses a request that does not hold it as
`Authorization: Bearer`, compared in constant time. It answers `PUT` and
`DELETE` on `/pieces/<NAME>` alone, `NAME` in letters, digits and `_`,
and refuses a value that is empty or longer than 16 pieces hold.

A model with `kind = "spin"` is asked through Spin's `llm` interface, in a
build with the `models` feature as well; list it in the component's
`ai_models` in `spin.toml`, such as `ai_models = ["llama2-chat"]`
([`.docs/deciders.md`](../.docs/deciders.md)).

`allowed_outbound_hosts` in `spin.toml` admits any HTTPS origin, as the origins
a config names are not known here. List yours in its place where nothing fetches
on others' behalf. For ActivityPub, keep it and have Spin refuse private addresses,
which it checks after resolving a name:

```sh
spin up --runtime-config-file runtime-config.toml --env HERALD_EGRESS_GUARDED=true
```

## Fastly Compute

Build with `fastly compute build` from `fastly/`, which needs a clang that
targets wasm, and enable dynamic backends on the service.

- The Config Store `herald` holds `herald.toml`, each template file by its name,
  and each setting herald reads from the environment on other hosts, such as
  `GITHUB_REPOSITORY`, `HERALD_LOG_LEVEL` or `HERALD_EGRESS_GUARDED`, as an
  item of that name; an empty item is read as unset. An item holds at most
  8,000 characters.
- The Secret Store `herald` holds every secret `herald.toml` names.
- `[store] kind = "fastly-kv"` needs the service linked to the KV Store it names.
  A delete first claims the item at its generation, as Fastly's delete takes
  none.

## Limits by host

Every host answers 413 to a request whose body is larger than `[server]
body`, where the platform has not refused it first. Work a request leaves runs
after its answer, and an announcement cut short is finished by the next run,
which sends only what is missing.

`[server.work]` keeps that work within a host's limits. `after` bounds how
long it runs after the answer, and `requests` how many outbound requests the
request and its work make, counted from when herald began answering it.
herald starts no send while less than `spare` of the time, or fewer than
`spare_requests` of the requests, is left. The route stops with what it did
not send, and the next run sends it without asking the destination what
landed. Where `after` and `requests` are absent, each takes the platform's own
limit below, and is unbounded on a host that has none. Each platform's own
limits, from its documentation:

- **Cloudflare Workers** take a request body of up to 100 MB (200 MB on
  Business). `waitUntil` lets a request's work run at most 30 seconds after
  the answer, and a Cron Trigger or a Durable Object's alarm runs at most 15
  minutes
  ([limits](https://developers.cloudflare.com/workers/platform/limits/)).
  `[server.work] after` is 30 seconds there where absent.
- **AWS Lambda** runs a function for at most 900 seconds, takes 6 MB of a
  synchronous invocation's payload, and 1 MB of an event invocation's
  ([quotas](https://docs.aws.amazon.com/lambda/latest/dg/gettingstarted-limits.html)).
  The function hands a request's work to itself as an event, its body in
  base64, so a body larger than about 750 KiB is worked before the next
  request instead. `HERALD_LAMBDA_EVENT_MOST` sets the most an event carries,
  in bytes, 1048576 where unset.
- **Azure Functions** must answer an HTTP request within 230 seconds, and take
  a request of up to 210 MB
  ([hosting](https://learn.microsoft.com/en-us/azure/azure-functions/functions-scale)).
- **Fastly Compute** runs a request for at most 2 minutes (60 seconds on a
  trial), with 50 ms of CPU time, a 128 MB heap and 32 backend requests (10 on
  a trial). A Config Store value holds at most 8,000 characters
  ([resource limits](https://docs.fastly.com/products/compute-resource-limits)).
  `[server.work] requests` is 32 there where absent; set it to 10 on a trial.
  An announcement needing more backend requests than one request allows is
  finished by the next run.
- **Fermyon Cloud** runs Spin's request handler for 30 seconds and takes a
  body of up to 10 MB
  ([quotas](https://developer.fermyon.com/cloud/faq)). `spin up` on your own
  host sets neither.
- **Akamai Functions** runs a request for at most 15 seconds of wall time and
  500 ms of CPU time in 20 MiB of memory, or 30 seconds, 1000 ms and 128 MiB
  on its extended tier, and takes a body of up to 10 MiB
  ([quotas and limits](https://techdocs.akamai.com/akamai-functions/docs/quotas-and-limits)).
- **Spin** keeps `sqlite` records in its own database, so `[store] path` is
  not read there. Its refusal of private addresses is set in a runtime config,
  passed with `--runtime-config-file`.
- **`repo-variables`** keeps each record as a repository variable. A
  repository holds at most 500, and a run is handed at most 256 KB of them, so
  many records can crowd out the repository's own variables.

## Azure Functions

Put the `herald` binary from the release's
`herald-x86_64-unknown-linux-musl.tar.gz` and `herald.toml` beside
`azure/host.json`, and publish `azure/` as a custom-handler function
app. `herald server` listens on Azure's port and answers every path through
the `herald` function.

- Outside HTTP is served under `host.json`'s route prefix, `api`, so a
  webhook's URL is `https://<app>/api/hooks/<source>`. herald reads the prefix
  from `host.json`, or from the app setting
  `AzureFunctionsJobHost__extensions__http__routePrefix` where it is set.
- The `poll` and `housekeep` timers run a round each time they fire. No
  request from outside reaches their paths, which lie outside the prefix.
- With an empty prefix the timers' paths would be reachable, so herald runs
  no round there. Delete the `poll` and `housekeep` functions and ask for
  rounds as every host can, below.
