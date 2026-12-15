# ADR-0143: herald takes Lunarlight components behind its own APIs

**Status:** Accepted; amends [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md) decision 1 (the MSRV) and [ADR-0138](0138-herald-may-depend-on-crates-under-the-hippocratic-license-3-0.md) decision 2; extends [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md) decision 6; decisions 3, 4 and 8 amended in place on 2026-12-10; decisions 1, 3 and 8 and the `public` row superseded by [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) on 2026-12-14
**Date:** 2026-12-10

## Context

Lunarlight is NightWorksIO's workspace of Rust components, at
`https://github.com/nightworksio/lunarlight`, a public repository. Many of
its components were lifted from herald: secrets, HTTP, retry, AWS signing,
feeds, markup, mail and others. Read at Lunarlight's `main`, `14dd79fd`:

- Every manifest names `license = "LicenseRef-Hippocratic-3.0"`, directly or
  from its workspace. None names a licence file.
- The workspace's `rust-version` is 1.98, and `rust-toolchain.toml` pins
  1.99.1, as herald's does. Cargo refuses a dependency whose `rust-version`
  is above the toolchain building it, so a job on herald's MSRV, 1.95,
  could not build a Lunarlight crate.
- Lunarlight's types are close to herald's but not the same. Its `Secret`
  shows as `[REDACTED:NAME]` where herald's shows as `«secret:NAME»`
  (ADR-0007).
- Its branch store, `lunarlight-store-forge`, writes a stamp of its own
  before each value, which no record on herald's branches holds.
- `promote.yml` moves `main` forward, a fast-forward or nothing, to the
  newest commit on `next` where the `ci`, `php` and `security` workflows
  have passed.

Lunarlight's `main` is held by two rulesets. "main: history kept" (29226004)
refuses deletion and non-fast-forward updates, with no bypass. "main: moved
by promote" (29226006) restricts updates, with the repository's admin role
as its one bypass: the promote flow pushes with a fine-grained token, which
a ruleset cannot name as a bypass actor. An admin can therefore still push
to `main` directly, and that push is not a promote run. Commits on `main`
from before the rulesets were not moved there by a promote run, and some of
them failed `ci`.

herald's deployments keep data in herald's formats: the records on a
branch (ADR-0005, ADR-0090, ADR-0103), their seal (ADR-0005), the status
page's signed links (ADR-0099 decision 6) and the recorded fixtures
(ADR-0008 decision 6).

herald's supply chain (ADR-0007 decision 6) pins every action by a full
commit SHA and every image by its digest. A crate is held by `Cargo.lock`,
which every CI job reads with `--locked`, and `cargo-deny` refuses a git
source its `deny.toml` does not allow. Dependabot's cargo groups take every
crate.

## Decision

1. **herald's surface stays herald's.** A Lunarlight component does the
   work under a herald module, which keeps its public items, its types, its
   error enums and their wording, its `Debug`, serde and schemars impls,
   and the `«secret:NAME»` marker. A Lunarlight error reaches herald's
   output only as herald's own error, chosen by the Lunarlight error's
   kind, never through its `Display`. Where herald's ports and Lunarlight's
   differ, herald converts between them and keeps its own. Every such
   conversion lives in `herald-lunarlight`, the bridges layer (ADR-0027), which
   herald-compose re-exports as `herald_compose::lunarlight`.

2. **herald's stored and signed formats stay herald's code.** The records
   on a branch, the record seal, the status page's signed links and the
   recorded fixtures are written and read by herald's own code. What herald
   stores, signs, sends or publishes is byte for byte what it was before a
   swap. Where no test of herald's pins those bytes, the swap adds one.

3. **One swap per commit, with herald's tests unchanged.** A swap moves one
   concern onto Lunarlight in a commit of its own, and a pull request may
   carry several swaps. Every test herald already has passes after each
   swap unchanged. New tests, of the conversions or of the bytes a swap
   keeps, are allowed. A test that would have to change stops the swap:
   Lunarlight gains the behaviour first, or herald keeps its code and the
   pull request says why.

4. **The dependency is one revision of Lunarlight: a signed `v0.0.x`
   pre-release tag until Lunarlight's promote flow has run, and after that
   a commit the promote flow checked.**
   - **Declared.** Each Lunarlight crate herald takes is one line of the
     root `[workspace.dependencies]`, with
     `git = "https://github.com/nightworksio/lunarlight"` and either `tag =`
     a signed `v0.0.x` tag or `rev =` a full commit hash, every line on the
     same one. `Cargo.lock` records the commit, and CI builds it with
     `--locked`.
   - **Before the first promotion.** The revision is a `v0.0.x` tag of
     Lunarlight's, an annotated tag signed by its maintainer, published to
     no registry. `v0.0.1` is commit `14dd79fd`.
   - **Checked.** Once a promote run has moved Lunarlight's `main`, the
     revision is a commit on `main` that a promote run moved `main` to,
     after `ci`, `php` and `security` passed on it. The pull request that
     sets or moves the revision names that promote run, which is the proof:
     being on `main` alone is not, since an admin push or a commit from
     before the rulesets is on `main` too.
   - **Moved.** The revision moves forward only, in a pull request of its
     own, `build(deps): Lunarlight <short hash>`, never inside a swap.
     Dependabot ignores `lunarlight-*`.

5. **Sources and licences.** `deny.toml`'s `[sources] allow-git` names
   Lunarlight's repository alone, and `unknown-git` stays `deny`. A
   Lunarlight crate's licence is the identifier its manifest names, which
   ADR-0138 allows, so it needs no `[[licenses.clarify]]` entry. The pull
   request that makes a shipped build link a Lunarlight crate names it in
   the README's Licence section (ADR-0138 decision 3).

6. **herald's MSRV is no lower than Lunarlight's.** herald's `rust-version`
   is 1.98, Lunarlight's, and the `msrv` job tests on it (ADR-0008
   decision 1). A revision that raises Lunarlight's `rust-version` raises
   herald's in the same pull request.

7. **A Lunarlight crate is placed like any crate from outside the
   workspace** (ADR-0027). The pull request that names one adds it to the
   allow list of each layer that names it, and the runtime rule holds for
   every crate it reaches.

8. **The facades are listed here.** The table names each herald module
   whose work a Lunarlight crate does. The pull request that makes a module
   a facade adds its row.

   | herald module | Lunarlight crate |
   |---------------|------------------|
   | `herald-environment`: `EnvSecrets` | `lunarlight-secret`: `EnvSecrets` |
   | `herald-environment`: `SystemClock` | `lunarlight-clock`: `SystemClock` |
   | `herald-aws`: `signed` | `lunarlight-aws`: `Signer::signature`, `Unkeyed::preview` |
   | `herald-aws`: `endpoint`, the variable names | `lunarlight-aws`: `dns_suffix`, its constants |
   | `herald-core`: `prerelease_version`, `version_named` | `lunarlight-version`: `Tag` |
   | `herald-core`: `pep440_prerelease` | `lunarlight-version`: `Pep440` |
   | `herald-lunarlight`, the bridges | `lunarlight-secret`: `Secret`, `SecretText`; `lunarlight-clock`: `Clock`, `Timer`; `lunarlight-http`: `Method`, `Request`, `Response`, `HttpError`, `Http`; `lunarlight-store`: `Versionstamp`, `Stamped`, `Pair`, `Value`, `Answers`, `Statement`, `Answer`, `Dialect`, `Kv`, `Sql`; `lunarlight-crypto`: `Algorithm`, `Sealing` |
   | `herald-core`: `IdToken::read` | `lunarlight-crypto`: `jws::Compact` |
   | base64url without padding, written and read: `herald-core` (`IdToken`, `challenge`, `hand_over_capability`, `OfferId`), `herald-keys::jwk_bytes`, `herald-oauth`'s Google assertion, `herald-wire`'s GitHub App JWT, `herald-pages`' link and sign-in cookie, `herald-live` | `lunarlight-crypto`: `encode_base64url`, `decode_base64url` |
   | An OCI registry's names and bounds, and a tag's grammar: `herald-wire::oci`'s `GHCR`, `GHCR_BLOBS`, `DOCKER_HUB_AUTH`, `LISTED_PAGE`, `MOST_TAGS`, `wire::TOKEN_ANSWER`, `wire::MANIFESTS` and `wire::names_tag` | `lunarlight-oci`: `GHCR`, `GHCR_BLOBS`, `DOCKER_HUB_AUTH`, `PAGE_TAGS`, `MOST_TAGS`, `MOST_TOKEN`, `media::ACCEPT`; `lunarlight-version`: `Tag::read` |
   | `herald-keys`: `ed25519_of` | `lunarlight-crypto`: `PublicKey::from_spki` |
   | `herald-compose`: `public` | `lunarlight-egress`: `outward::internal` |
   | `herald`: `output::escaped` | `lunarlight-ci`: `escape_message` |
   | `herald-core`: `TokenHash`, `token_hash` | `lunarlight-token`: `Hash` |
   | `herald-ports`: `Retry::wait`, whether and how long a request waits to be sent again | `lunarlight-pace`: `Retry::again_heard` over `Heard`, `timed_out` on and `reset` off |
   | `herald-compose`: `Counted`'s sending a request again, its waits held to the runs' deadlines where a host sets them | `lunarlight-pace`: `Retrying::deciding` over herald's `Retry` as a `Decision`, `Retrying::until_read`, and `Retrying::deciding_without_clock` where no deadline is set |
   | `herald-oauth`: `microsoft::Cloud`'s hosts, the client credentials grant's scope | `lunarlight-oauth`: `vendors::microsoft::Cloud`, `default_scope` |
   | `herald-oauth`: `google::TOKEN_URL` | `lunarlight-oauth`: `vendors::google::TOKEN_URL` |
   | `herald-oauth`: `google::Assertion::signing_input`, `google::refreshing`, `google::asserting`, `Held` | `lunarlight-oauth`: `Assertion` (`claim`, `order`), `Grant` (`order`, `Encoding::Unreserved`, `within`, `identified`), `Grant::preview`, `Held::keep_until`, `Held::current_at` |
   | `herald-core`: `Glob` | `lunarlight-glob`: `Glob` over a whole name, strict, its classes read |
   | `herald-sources-forge`: `Forge::codeowners`, the places a forge looks | `lunarlight-codeowners`: `Forge::places` |
   | `herald-core`: `IdToken::{held_to, screened, checked, meant_for}`, `TokenRules` | `lunarlight-webhook` with `id-token`: `openid::Rules::{new, jwt}`, `screen`, `check` |
   | `herald-core`: `ClaimPattern::matches` | `lunarlight-glob`: `Glob` over `/`-parted segments |
   | `herald-sources-feed`: `Feed::entries`, the reading of RSS, Atom and JSON Feed | `lunarlight-feed`: `read`, `Entry::written_link` |
   | `herald-core`: `public_pem`; `herald-crypto`: `rsa_key` | `lunarlight-crypto`: `pem::armour`, `pem::armour_private` |
   | `herald-keys`: `subject`, `rsa_public` | `lunarlight-crypto`: `der::write`, `der::integer`, `der::Tag::from_byte` |
   | `herald-sources-feed`: `markdown`, an entry's HTML | `lunarlight-markdown` with `html`: `html::markdown` within `Limits` |
   | `herald-sources-feed`: `Guard`, what keeps each part of a secret feed's URL out of what its entries show | `lunarlight-redact`: `Gate::new` over `lunarlight-secret`'s `Secret`, `Gate::finds`; `lunarlight-http`: `percent::decode` |
   | `herald-core`: `IdToken::{asking, askable}` | `lunarlight-http`: `percent::encode` keeping `Kept::UNRESERVED`, `Base::endpoint` with `Plain::Loopback`, as `lunarlight-ci`'s `Asking::github` writes its request |
   | `herald-native`: `NativeSqlite` | `lunarlight-store-sqlite`: `Sqlite`; `lunarlight-store`: `Said` |
   | `herald-native`: `NativePostgres` | `lunarlight-store-postgres`: `Postgres`, `Options` (`answer`, `Columns::IntegersAndText`); `lunarlight-store`: `Said`, `Said::hint`, `StoreError::closing`, `Closing`, `FailedKind::Unaddressed` |
   | `herald-fastly`: its KV Store | `lunarlight-store-fastly-kv`: `FastlyKv::generations_overwrite_protection_unproven` laid out with `Names::Joined('/')`, `Stamps::Generation` and herald's tombstone; `Fastly` |
   | `herald-wasm`: its Deno KV store | `lunarlight-store-deno-kv`: `DenoKv` |
   | `herald-wasm`: a D1 database | `lunarlight-store-d1`: `D1` |
   | `herald-store-dynamodb`: `Dynamodb::store`, its table | `lunarlight-store-dynamodb`: `DynamoDb::with_nonce`, `Table`, `Credentials` |
   | `herald-ports`: `Request::unsendable`, `Request::conditional`, whether a header carries a value | `lunarlight-http`: `Headers::unwritable` |
   | `herald-wire`: `link::links`, `link::next`, `link::next_page`, the reading of a `Link` header | `lunarlight-http`: `Link::parse_as_written`, `WrittenLink`, `Response::next_page_as_written` |
   | `herald-wire`: `back::read`, whether a listing's read back reads the page after the one it read, where it is cut and when its newest item was made or changed | `lunarlight-http`: `ReadBack::new` and `ReadBack::whole` over a `Cursor` of the listing's mark with no ids seen, `Stamped`, `After` |
   | The validators every source keeps of an answer: `herald-sources-forge`'s `validators`, and the `ETag` and `Last-Modified` its listings, its owners', its CODEOWNERS file, `herald-sources-registry` and `herald-sources-feed` keep | `lunarlight-http`: `Validators::of`, read through `herald_wire::validators` |

   Where a facade answers otherwise than the code it replaced, the owner
   decides, and the answer is listed here:

   - `SystemClock`, outside the years -9999 to 9999 that a `Timestamp`
     holds: the nearest instant it holds, where herald's own clock
     panicked. Accepted on 2026-12-10.
   - `signed`: a path is read segment by segment and written again,
     escaped once, where herald signed it as the caller wrote it. Every
     path herald writes reads the same; a configured endpoint's base path
     with other characters or lower-case escapes is signed as AWS's
     canonical URI writes it. Accepted on 2026-12-10.
   - `signed`: a signed header's value is trimmed, and each run of white
     space within it made one space, as AWS's canonical request writes it.
     Accepted on 2026-12-10.
   - `signed`: the test of the derived signing key reads a copy of herald's
     derivation kept for it, since Lunarlight's derivation is its own; the
     signature tests pin the derivation in use. Accepted on 2026-12-10.
   - `prerelease_version` and `version_named`: what follows a leading `v`
     is read as an image tag, so a character outside letters, digits, `_`,
     `.` and `-`, more than 128 characters, or a number above 2⁶⁴ − 1 reads
     as no version, where herald's own rule could read one. Accepted on
     2026-12-10.
   - `pep440_prerelease`: a version is read by PEP 440's grammar, so text
     that is not a PEP 440 version is no pre-release, where herald's own
     prefix match could call it one. Accepted on 2026-12-10.
   - `signed`: the signer refuses a region or a service that is not ASCII
     letters, digits and `-`, and a host it cannot write as a URL, where
     herald's own code signed anything. herald refuses such a value first,
     before anything is signed or posted: the dynamodb store's `region`
     and `endpoint` when the config loads, and so in `herald doctor`;
     `AWS_REGION` when the store is opened or `herald lambda` reads its
     role; and an endpoint the `AWS_ENDPOINT_URL` variables name for Lambda
     or Secrets Manager. Each refusal names the key or the variable and
     why. Bedrock's and Amazon SES's regions and endpoints were already
     checked at load by stricter rules, and the services herald signs for
     are its own constants. Decided on 2026-12-10.
   - `signed`: an access key id or a session token no header can carry,
     one with a control character, a character past ASCII or a space at
     an end, is refused, naming the secret, and the request is never sent:
     `signed` answers a `Result`, and Amazon SES says so as its refusal and
     in `herald doctor`, Bedrock leaves the question unasked, and
     `herald lambda` says it as the hand-off's or the secret's failure.
     Lunarlight's signer refuses such a value too. A request whose
     credentials are all empty, as `herald preview --format wire` holds
     each secret, is written by Lunarlight's unkeyed signer: its
     `Authorization` shows the scope and the headers signed, and its
     signature is empty, where herald's own code wrote one made with an
     empty key, so the gallery's Amazon SES pages show `Signature=` with
     nothing after it. A credential empty where another is not is refused,
     naming it, and nothing is sent. herald-aws's signing tests unwrap the
     `Result`. Owner-approved on 2026-12-13.
   - `public`: an address is refused where Lunarlight's egress rule or
     herald's own former rule refuses it. Where the two disagree, each is
     refused. Decided on 2026-12-10:

     | Address | herald's former rule | Lunarlight's rule | `public` |
     |---------|----------------------|-------------------|----------|
     | `192.88.99.2` | public | refused | refused |
     | `168.63.129.16` | public | refused | refused |
     | either of them carried in a mapped, translated, NAT64 or 6to4 IPv6 address | public | refused | refused |
     | an IPv4-compatible address in `::/96` carrying a public IPv4 address, such as `::93.184.216.34` | refused | public | refused |
     | an ISATAP address carrying an IPv4 address Lunarlight refuses, such as `2606:4700::200:5efe:10.0.0.1` | public | refused | refused |

   - `Glob`: a class whose range runs from a later character to an
     earlier one, such as `[c-a]`, is refused when the config loads, as
     "ranges backward in a [", where herald's own reading swapped its
     ends. Whether two globs overlap is worked out exactly, so a negated
     class overlaps another class only where a character is in both,
     where herald's own rule said any negated class overlapped any
     class. Decided on 2026-12-11.
   - The ID token check: a CI run's ID token is checked whole by
     Lunarlight's openid rules for an ID token, and the Bot Framework's
     bearer token by its rules for a JWT, each signature first and by an
     RSA key of at least 2041 bits; the key is found as herald finds it.
     Every audience a token names is this herald's, a token naming its
     audience more than once names an `azp`, and an `azp` it names is this
     herald's audience, both for a token herald takes and for one a run
     picks to push; a time is read by its value everywhere, so `1.8e9` is
     a whole number of seconds and the issue and expiry kept for a taken
     token are read as the check read them; a CI run's token names whom it
     is about, `sub`; and a token naming no issuer, signed with an
     algorithm herald does not check, naming a critical header member or
     naming a key shorter than 2041 bits is refused, where herald's own
     check took each. The flow tests' issuer keys are 2048 bits and their
     tokens name a `sub`. Decided on 2026-12-11.
   - `ClaimPattern`: a pattern of more than 4096 bytes is refused when the
     config loads, where herald's own rule matched patterns of any length.
     Decided on 2026-12-11.
   - `Feed::entries`: a feed is read by Lunarlight's feed reader. HTML that
     a summary or a content writes as elements is kept as markup and shown
     as Markdown, where herald's own reader kept its text alone; a feed
     that nests more than 128 deep is refused; and a feed may be a JSON
     Feed as well as RSS or Atom, which the `Accept` header herald sends
     names. An entry's link is the one it writes, as Lunarlight's
     `written_link` gives it. Decided on 2026-12-11.
   - `der::armour` is gone: an actor's public key is written by
     Lunarlight's `pem::armour` and a new key's PKCS#8 block by
     `pem::armour_private`, which write a `PUBLIC KEY` and a `PRIVATE KEY`
     block as herald's own writer did. The two tests that wrote a block
     through `armour`, herald-core's line-length test and keygen's, write
     it through `pem::armour_private`. Owner-approved on 2026-12-11.
   - `markdown`: an entry's HTML is read into Markdown by Lunarlight's
     HTML reader, within the feed's parse bound in bytes and 128 deep; an
     entry past either shows as its text on one line, where herald's own
     writer read any HTML. A tag the text ends in is dropped, as a browser
     drops it, where herald's own writer showed it escaped, and a
     paragraph within a drawing is shown. The six assertions that held
     herald's own writer to its answers for such HTML expect Lunarlight's.
     Owner-approved on 2026-12-11.
   - `IdToken::asking` and `askable`: the audience a CI is asked for is
     percent-encoded with RFC 3986's unreserved bytes kept, so a space is
     `%20` where herald's own form encoding wrote `+`, and a CI whose
     address is neither `https` nor plain `http` to this machine is asked
     for no ID token: the push stops, naming the variable, where herald's
     own code asked at any address. The test of the audience a CI is
     asked for expects `%20`. Owner-approved on 2026-12-11.
   - `NativeSqlite`: a database is kept by Lunarlight's SQLite store, and
     herald words its errors from what SQLite said. A column of a fraction
     is refused by the store and one of bytes by herald, each as herald's
     column refusal (owner-approved on 2026-12-11). The store turns on
     SQLite's foreign keys, which herald's tables do not declare, and a
     statement reading bytes has its transaction committed before herald
     refuses its answer, where herald's own code rolled it back (accepted
     by the owner on 2026-12-11). A column of text that is not UTF-8 is
     herald's column refusal, where herald's own code said why it was not
     UTF-8. Owner-approved on 2026-12-13.
   - `NativePostgres`: a database is kept by Lunarlight's Postgres store,
     and herald words its errors from what was said: the database's
     message, the driver's error with its causes, and why a connection
     closed as the driver writes the database's error, its severity,
     detail and hint. Only `int4`, `int8`, `text` and `varchar` columns
     are read, as herald's own code read them; a column of another type is
     refused as its rows are read, so its transaction keeps nothing, and
     herald says it as its column refusal. A database that says nothing
     past the store's `answer_timeout`, 5m where absent, is given up on
     and its connection made again for the next transaction, where
     herald's own code waited until the operating system gave up on the
     socket; where it cannot be made again, herald says that the database
     said nothing for that long, from the store's silent closing
     (owner-approved on 2026-12-13, `answer_timeout` and its 5m default
     with it). Each of the store's three timeouts is
     Lunarlight's Postgres `Timeout`, more than no time and at most
     2147483647ms, the longest Postgres holds a statement timeout in; the
     config refuses a longer one at load, naming its key, as it refuses
     one of no time (owner-approved on 2026-12-13). An address the store cannot read is told by the store
     as unaddressed, which herald says as the secret that is not a
     Postgres connection URL, as before, without reading the address
     itself. The TLS is Lunarlight's native client, on AWS-LC's provider
     and Mozilla's roots, as herald's own was (ADR-0144). Owner-approved on 2026-12-13.
   - The Fastly KV Store: a deleted record's mark is kept at least a
     second, where a `tombstone` of nothing was handed to Fastly as it
     was. Accepted by the owner on 2026-12-11.
   - herald-ports: headers, so that every request herald sends is one
     Lunarlight's clients send as it is written. A request carrying a
     secret in a header that holds a byte past ASCII, a control character
     other than a tab, or a space or a tab at either end is not sent: it
     is `HttpError::Unsendable`, naming the secret and never its value,
     as herald-aws names a credential no header can carry. An `ETag` or a
     `Last-Modified` that a header cannot carry as it is written, one
     holding a byte past ASCII or a character a client read in place of
     one, is not echoed, and the request asks without it. Discord's
     `X-Audit-Log-Reason` is URL-encoded UTF-8, as Discord reads it, so
     the test of the role a subscriber is given expects the encoded
     wording. herald's own code handed each of these to its client as it
     was. Owner-decided on 2026-12-12.
   - herald-wire: a `Link` header is read as Lunarlight reads one as it is
     written. A `<` or a `"` that stands where no target or quoted string
     starts is a character like any other, so it does not take the links
     after it with it, where herald's own reader opened a target or a
     quoted string at it: `link/tests.rs:104` and `:105` expect the `next`
     link after a stray `<` and a stray `"`. A field longer, or holding
     more links, than Lunarlight reads names no link. A listing's next
     page is resolved against the URL of the page that names it and held
     to that page's origin, so a relative target is followed and one at
     another origin, or one no client sends as it is written, is not:
     a forge's read back is cut there, and GitLab's next page names no
     `page_token` herald may send on. Each reader of a next page, and
     herald-wire's read back, takes the URL each page was asked for at, so
     their tests pass one. Owner-decided on 2026-12-12.
   - herald-wire: a listing's read back is weighed by Lunarlight's
     `ReadBack`, given a cursor of the listing's mark and no ids, so an
     item is weighed by its time alone and one at the mark reads on, as
     herald's own code read it; herald tells what it announced by its own
     identities. A forge's tags are read back by name, as herald's own
     code read them, each page past the first read only where the tag
     listing was read before and the page holds no tag the cursor has
     seen. An answer's `ETag` past ASCII is not kept, where herald's own
     code kept it and asked without it. Owner-approved on 2026-12-13.
   - herald-sources-forge and herald-sources-registry: a read back stops
     only at a page holding an item made or changed before the listing's
     mark, so a page holding one at the mark is read past, and package,
     image and registry versions published at the mark are announced; the
     identities the cursor has seen keep an item read twice from being
     announced twice (ADR-0128 decisions 2 and 7). herald's own code
     stopped at a page holding one at the mark. Owner-approved on
     2026-12-13.
   - herald-compose: a request herald may repeat is sent again by
     Lunarlight's `Retrying`, each sending herald's own, so it crosses the
     bridges to Lunarlight and back. A header Lunarlight's clients cannot
     write as one header makes it `HttpError::Unsendable` before it is
     sent, where herald's own native client said a host that could not be
     reached. A request it may not repeat, or on a host that gives nothing
     that waits, is sent once by herald's own code. Owner-approved on 2026-12-13.
   - herald-ports: whether a request is sent again, and after how long,
     is Lunarlight's decision over what the sending heard: a time-out is
     sent again, and a `Retry-After` alone names a wait, as herald's own
     code did. An answer larger than its request reads is not sent again,
     which herald decides before asking Lunarlight. A `Retry-After` of
     seconds is read as Lunarlight reads one, a decimal without a sign or
     an exponent, where herald's own code read any number. Owner-approved on 2026-12-13.
   - herald-oauth: Google's assertion is Lunarlight's, its claims in
     herald's order, so the bytes signed are herald's, and the token a
     sign-in gives is held by Lunarlight's held token.
     `Assertion::signing_input` answers a `Result`, and its tests unwrap
     it; `Held::keep` takes the token by reference (owner-approved on
     2026-12-11). An assertion is issued at the whole second, counted down,
     and refused where a value it carries is empty or it ends past the last
     second a timestamp holds, where herald's own code saturated; a token
     that expires of itself is not held. Owner-approved on 2026-12-13.
     Google's token requests are Lunarlight's `Grant`, their fields
     in herald's order and encoding, so the bytes sent are herald's. A
     sign-in whose credentials are empty, as `herald preview --format
     wire` holds each, is the request `Grant::preview` writes, so the
     preview shows it as before and a run sends it as herald's own code
     did. `google::refreshing`, `google::asserting` and
     `Assertion::signing_input` answer a `Result`, and their tests unwrap
     it (owner-decided on 2026-12-12). Microsoft's client credentials
     request stays herald's own form.
   - The bridges: herald's error for a response larger than its request
     reads keeps the response's status, and reaches Lunarlight as that
     response with its status and no body, as Lunarlight writes one.
     Owner-decided on 2026-12-11.
   - The bridges: a request no client sends as it is written, one with a
     header that cannot be written as one header, comes back from a
     Lunarlight client as its unsendable kind, which herald holds as
     `HttpError::Unsendable`: it says "the request cannot be sent as it
     is written" and why, counts as never sent, and is not sent again.
     herald's own native client says a header it cannot write as a host
     that could not be reached, and gives no unsendable error. Owner-approved on 2026-12-13.
   - The bridges: a secret a request carries crosses to Lunarlight under
     its name without its expiry, which a Lunarlight secret does not
     hold, and comes back without one. herald's scrubber is told of each
     secret as herald sends a request, and holds a value it was sent with
     an expiry until ten minutes past that expiry however it is sent
     again (ADR-0089 decision 5), so a GitHub App's installation token is
     redacted as long either way. A secret handed to Lunarlight to keep,
     a credential, is still refused where it expires. Owner-approved on 2026-12-13.
   - Deno KV: the host hands herald the Deno `Kv` itself, and the fake
     host of herald-wasm's tests is shaped as Deno KV is
     (owner-approved on 2026-12-11). Records are kept as herald kept
     them: each under its key's text parts, its bytes the value and
     Deno's versionstamp its token.
   - D1: the Worker hands herald its D1 binding itself, and herald-wasm's
     fake D1 offers `prepare` and `batch`. The cases real D1 cannot give,
     an integer of 2⁶⁰ round trip and a D1 offering
     `transaction(statements)`, are no D1 case: the test runs them on the
     fake host's Durable Object, which offers `transaction(statements)` and
     keeps herald's own database. D1's column of a fraction is refused with
     Lunarlight's message, where herald's own code read it as null
     (owner-approved on 2026-12-11). An integer past 2⁵³ − 1, a column of
     bytes, a column named by a number and a text of more than one
     statement are refused, and an error is Lunarlight's reading of what
     D1 threw, where herald's own code passed on the message D1 threw.
     Owner-approved on 2026-12-13.
   - DynamoDB: the table is laid out as Lunarlight's store lays it out,
     the string partition key `pk`, the string sort key `sk`, a record's
     bytes in `value` and its versionstamp in `stamp`, so a table herald
     kept with the keys `directory` and `name` is not read, and its
     records are made again in a new table (owner-decided on 2026-12-11,
     a breaking change). Each versionstamp is the run's nonce and a count
     of the versionstamps made from it in the process, which every store
     given that nonce shares. A record of bytes that are not UTF-8 is
     kept, where herald's own code refused it, and a missing table or a
     refusal is said as Lunarlight says it, where herald's own code named
     the table, its region and the keys to make it with. Owner-approved on 2026-12-13.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **herald moves onto Lunarlight's types and marker** | Read at `c762ad8d`: `Secret::new` appears 459 times in 209 Rust files, and `«secret:` 835 times in 132 tracked files, tests and fixtures among them. Moving rewrites the tests that hold herald's behaviour in the same change that moves the behaviour, so neither proves the other. |
| **Lunarlight's formats for records, seals, links and fixtures** | Records already on deployments' branches, links already sent and fixtures already recorded would stop reading back. |
| **`branch = "main"` in place of `rev`** | `cargo update` would then move the commit to whatever `main` holds, in any pull request that updates the lock. A `rev` moves only in the pull request that names it. |
| **A path dependency, a submodule or vendored copies** | A path needs a checkout of Lunarlight beside herald's in every job and every clone; a submodule adds a second pin beside `Cargo.lock`; vendored copies drift from Lunarlight unseen. |
| **Dependabot moves the revision** | It offers the newest commit on Lunarlight's `main`, without the promote run that checked it, and its cargo group would fold the move into the week's patch updates. |
| **Being on Lunarlight's `main` as the whole proof** | The admin role can push to `main` past the rulesets, and `main` holds commits from before them that failed `ci`. If the promote flow pushed with a deploy key, the ruleset could name that key as its one bypass in place of the admin role, and a commit on `main` past the rulesets' start would then be one the flow moved it to. |
| **Lunarlight lowers `rust-version` for the crates herald takes** | Lunarlight would test two floors for one workspace, with a second MSRV job. |
| **One ADR per swap** | A swap changes no behaviour of herald's: it is a facade under decisions 1 to 3, and its row in decision 8 records it. |

## Consequences

- A fix to a concern a facade covers is a Lunarlight commit through its
  promote flow, then a pull request here that moves the revision.
- herald's MSRV follows Lunarlight's.
- `cargo-deny` checks a Lunarlight crate's licence by the identifier its
  manifest names, not by the text of Lunarlight's `LICENSE.md`.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): the ports a facade keeps
- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the records and their seal
- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): the secret marker and the pinned supply chain
- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): the MSRV and the recorded fixtures
- [ADR-0027](0027-the-layer-rules-place-every-crate-and-ship-no-fakes.md): where a crate from outside the workspace may be named
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the status page's signed links
- [ADR-0138](0138-herald-may-depend-on-crates-under-the-hippocratic-license-3-0.md): the Hippocratic License 3.0
