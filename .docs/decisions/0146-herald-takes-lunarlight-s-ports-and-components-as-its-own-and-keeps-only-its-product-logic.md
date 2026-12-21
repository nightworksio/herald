# ADR-0146: herald takes Lunarlight's ports and components as its own, and keeps only its product logic

**Status:** Accepted; supersedes [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md) decisions 1, 3 and 8 and its `public` row, and [ADR-0027](0027-the-layer-rules-place-every-crate-and-ship-no-fakes.md) decision 6 (the bridges layer); amends [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md), [ADR-0090](0090-a-forgejo-repository-keeps-herald-s-records-on-a-branch-as-a-github-one-does.md) and [ADR-0103](0103-a-gitlab-project-keeps-herald-s-records-on-a-branch-as-numbered-versions-each-written-by-one-commit.md) on how a branch holds herald's records
**Date:** 2026-12-14

## Context

ADR-0143 took Lunarlight's components behind herald's own APIs: herald kept
its types, its ports and its errors, and converted to and from Lunarlight's
in `herald-lunarlight`. Lunarlight's ports were lifted from herald's, so
most conversions carried a value across unchanged, and each kept two
definitions of the same thing in step.

Lunarlight now holds a component for most of what herald does that is not
herald's own product: its HTTP, key-value, SQL, secret, clock, timer,
crypto, socket and retry ports; their adapters for each host; the forge
APIs, registries, chat services, mail, models, feeds, webhooks,
ActivityPub, signatures, CI output, YAML, TOML editing, git config, JSON
Schema and the test fakes. Each answers the same in Rust, TypeScript and
PHP, held to shared test vectors.

Read at Lunarlight `88f21c6e1`:

- A `lunarlight_secret::Secret` shows as `[REDACTED:NAME]`, where herald's
  showed as `«secret:NAME»`.
- `lunarlight-store-forge`'s `BranchKv` keeps each value in a file on a
  branch with a write stamp on its first line, and refuses a file without
  one. The records herald keeps on a branch hold no stamp.
- `lunarlight-egress`'s `outward::internal` refuses every IPv4-compatible
  address in `::/96`, whatever IPv4 address it carries, as herald's own
  refusal beside it does.

## Decision

1. **herald uses Lunarlight's ports and types directly.** Where a
   Lunarlight component does a piece of work, herald calls it and names its
   types: `Secret`, `SecretText`, `Request`, `Response`, `HttpError`,
   `Http`, `Kv`, `Sql`, `Clock`, `Timer`, the crypto, socket and retry
   ports, and every component's own. `herald-ports` keeps herald's product
   ports alone: the record store and its parts, markers, the keyring,
   inference, the operator token. `herald-lunarlight` and the bridges
   layer are removed. ADR-0143 decision 1 and ADR-0027 decision 6 are
   superseded.
2. **herald's product logic stays herald's.** Events, routes and the
   ledger, merge queues and their views, templates and announcement
   wording, the record store and its catalog, the config's schema and
   presets, the flows and the CLI's wizards, the peer federation protocol,
   the Actions-cache and repository-variables stores, the status page and
   the composition of all of it are herald's code.
3. **A swap is one concern per commit, and herald's tests keep their
   answers.** A test whose only change is a type, a constructor or an
   import moves with the swap. A test whose answer would change stops the
   swap until this ADR lists the difference, as ADR-0143's list does.
   ADR-0143 decision 3 is superseded.
4. **A secret shows as Lunarlight shows it, `[REDACTED:NAME]`**, in logs,
   previews, `herald doctor` and every page of the documentation.
5. **A branch keeps herald's records as `BranchKv` keeps a value**, with
   its write stamp on the first line, on GitHub, GitLab and Forgejo. A
   branch written before this decision is rewritten once, as the
   `## Migration` section of the change that makes it says.
6. **An address is public where Lunarlight's `outward::internal` says it
   is.** herald's own refusal of `::/96` is removed; Lunarlight's rule
   refuses every IPv4-compatible address itself.
7. **What is listed.** ADR-0143's table of facades (decision 8) is
   superseded: a crate's `Cargo.toml` names the Lunarlight crates it uses.
   Where a swap answers otherwise than herald's former code, the
   difference is listed below, with the owner's decision.

## Differences

Where a swap answers otherwise than herald's former code, beyond what
the decisions above say:

- **An actor's RSA key is read as DER.** The PEM `PUBLIC KEY` an
  ActivityPub actor publishes is read by Lunarlight's `PublicKey`: a
  length written in more bytes than it needs, or algorithm parameters
  other than `NULL`, refuse the key, as X.690 (section 10.1) and RFC 3279
  (section 2.3.1) write a key, and its numbers reach the verifier in their
  shortest form. The key's PEM is what is kept; no stored, signed, sent or
  shown byte changes.
- **Lengths, sizes and rates are read by lunarlight-units.** A config's
  length of time, size or rate is read by Lunarlight once herald has held
  it to its schema's pattern. Text longer than 64 bytes and a length of
  more than 2^53 - 1 milliseconds (about 285,000 years) are refused: the
  largest whole number a JSON reader keeps exact, and no setting comes
  near either.
- **A length of none is written `0s`.** Lunarlight's writer writes a
  zero length as `0s`, the form a config writes it in, where herald's
  wrote `0w`; it shows in the check of a merge queue's `update_wait`
  against `[server.work] spare`
  (`herald-compose/src/composed/stepping.rs:70`), by the owner's rule
  that wording takes Lunarlight's.
- **A shared block list is read as CSV.** lunarlight-csv reads the list
  as RFC 4180 writes CSV: a quoted cell is read without its quotes and
  may hold a comma or a line end, and a quote never closed refuses the
  list, naming its line. A Mastodon export quotes only its comments, so
  every list Mastodon writes reads as before.
- **A bump pattern is held to 1 KiB.** A view's bump pattern is matched by
  lunarlight-version's, which refuses a pattern longer than 1024 bytes
  ("a bump pattern is longer than 1024 bytes"), four times the longest
  title a forge holds. A title is still read up to its first 256
  characters, so every package a pattern reads, and the bump groups keyed
  by it, stay as they were.
- **A CODEOWNERS file is read by lunarlight-codeowners and kept as its
  text.** A kept file's record holds the file's text, form 2
  (`KEPT_CODEOWNERS`), and is read again from it; a record of form 1 is
  read again in full once, on its source's next poll. The changes below
  are each how herald reads a file now.
- **A GitLab entry naming an owner takes no default owners.** An entry
  whose rest of the line writes anything, even no owner GitLab reads,
  keeps it in place of its heading's owners: `none/ plain` under
  `[Docs] @d` gives `none/` no owner. GitLab's
  `ee/lib/gitlab/code_owners/file.rb` takes
  `entry_owners.presence || section.default_owners`.
- **A GitHub or GitLab pattern over 1024 characters is read.** A pattern
  is skipped only past the 4096 bytes a lunarlight-glob glob holds ("its
  pattern is longer than a glob holds").
- **Forgejo patterns are compiled as lunarlight-codeowners compiles
  them.** A file of 400 lines of `\\w{2}`, once refused for compiling
  past 16 MiB together, is read; a file past that bound is still refused.
  `x\{9999}` is skipped as no regular expression that is read ("invalid
  repeat count"), not as compiling past 256 KiB.
- **A Forgejo line holding only `\` is no skipped line.** It is read as
  nothing, as a blank line is.
- **A Forgejo line of 64 KiB or more ends the file.** It is skipped, and
  no line after it is read.
- **A GitLab entry repeating a pattern of its section is named.** The
  earlier entry is listed as skipped: "line N writes the same pattern in
  the same section, and GitLab keeps only the last". Who owns a path does
  not change.
- **A first GitLab heading `[CODEOWNERS]` opens a section of its own.**
  Written in another case than `codeowners`, as the file's first heading,
  it is a section of that name, which names an area.
- **A GitHub line naming an owner herald cannot name an area by is
  read.** Such an owner, longer than 128 characters or holding a control
  character, is left out, and the line still decides the paths it
  matches, where it was skipped before.
- **The doctor words a skipped line and a refused file as
  lunarlight-codeowners does.** It quotes with backticks ("GitHub does
  not read a pattern starting with `!`"), says "more than are read"
  without the bound for a line naming too many owners, and refuses a file
  as "the file is N bytes long, and at most M are read" or "the file has
  N lines, and at most M are read". The refusals of a file longer than a
  source reads, or naming more areas than it reads, keep herald's wording.
- A secret Lunarlight hands over with no name is shown as `[REDACTED]`,
  and an error that names the secret it could not use names it as empty.
  herald names every secret it reads or mints.
- Where the scrubber cannot match the values it holds against a text, the
  whole text is written as `[REDACTED:unscrubbed]`.
- A token minted for a GitHub App's installation, or opened from the
  store, is known to the scrubber from when it is minted or opened, until
  `Learned::MARGIN` past its expiry, sent or not, as
  `Learned::keep_until` holds it.
- A secret given more than one way is named as given "among NAME,
  NAME_FILE, the secrets directory and the secret store".
- A request that comes to no answer says so as Lunarlight's `HttpError`
  does: where it was going, the URL or `host:port`, what came of it, and
  why, as in `https://example.org/ may not be reached: it is not a host
  this destination may reach`. A response longer than its request reads
  is still refused as "the response is larger than N bytes".
- The URL such an error names shows each secret in it as `[REDACTED]`,
  not by its name, and withholds its query and anything else in it that
  reads as a credential, as Lunarlight's `HttpError` does. Why it went
  unanswered is the client's own account, a time-out included.
- A request refused for a header says what is wrong with the header, at
  which byte, and the secret the fault is in, as Lunarlight's header error
  says: `..., at byte 12, in the secret FORGE_TOKEN`.
- `Retry-After` is read as Lunarlight reads it: a number of seconds in
  decimal digits alone, or an HTTP date; `1e2` or `+5` asks for no wait.
- A `Date` or a `Retry-After` date whose weekday does not match its day
  is still read.
- A response's `Debug` shows its body by its length alone, and the value
  of each header not known to carry no credential as redacted.
- A preview holds each secret it names as a fixed stand-in, which it
  shows by the secret's name alone, so that each header is written as a
  real request writes it; a sealed body in a preview counts the
  stand-in's length.
- AWS credentials that are all empty are refused as unsigned
  (`AWS_ACCESS_KEY_ID` empty) where they were read as a preview's; a
  preview is told by the stand-in, and a run never holds an empty secret,
  as the environment reads one as missing.
- The native client sends `HEAD`, which herald's former client refused.
- A request the Worker's `fetch` failed on says it "broke off before it
  answered", as Lunarlight's fetch client says it: `fetch` does not say
  whether it connected, so the request may have been taken, as herald's
  former client already read it, though it worded it "could not be
  reached".
- A key-value store or a database that fails says so as Lunarlight's
  `StoreError` does, by what came of it: "the store could not be
  reached: R", "the store refused: R" or "the store's address could not
  be read: R", where herald said "the key-value store could not be
  reached: R" and "the database refused the statements: R" for every
  failure. A database that refuses a statement, a login or a file, and a
  DynamoDB table that answers 400 or holds an item not the store's, is
  said to have refused.
- A record store over such a store says "the store could not be
  reached: R" with the reason alone where the store could not be
  reached, and with all Lunarlight's error says where it refused or its
  address could not be read.
- The reason a store's error gives withholds what reads as a
  credential, as Lunarlight's `StoreError` does.
- A key that cannot sign, give its public key, seal or open says so as
  Lunarlight's `CryptoError` does. A secret that is not a key of the kind
  the algorithm takes, or cannot be read as a key at all, is "the key
  NAME is not a key RS256 signs or verifies with; give an RSA key", where
  herald said "the secret NAME is not a key for this signature; give a
  private key as PEM, PKCS#8 or an RSA key's PKCS#1". A key ring or Web
  Crypto does not take is "the key NAME is refused here", and sealing
  says "nothing can be sealed under the key NAME here" and "what was
  sealed under the key NAME cannot be opened", where herald named the
  secret and the host.
- An empty secret is no key: an HMAC or a seal under it is refused, as
  Lunarlight's `SharedKey` refuses it. A run never holds an empty
  secret, as the environment reads one as missing.
- A secret written over a connection not yet secured is refused as
  Lunarlight's guarded stream refuses it: "`host:port` may not be
  reached: the connection is not secured yet, so no secret is written over
  it", where herald said the connection "could not be reached: the
  connection is not yet upgraded to TLS, so herald sends no secret over
  it". Both are refused before anything is sent.
- A connection to an IPv6 address is named as Lunarlight's `Dial` names
  it, `[2001:db8::1]:587`, where herald wrote `2001:db8::1:587`.
- An SMTP host that herald's config takes as a host name and Lunarlight's
  `Dial` does not, such as one whose last label is all digits, fails at
  each send as "`host:port` could not be reached: the host is neither an
  address nor a host name: R", and `herald doctor` names no SMTP
  connection for it.
- On the Worker, a read of a connection hands out what fits the buffer
  it is read into and keeps the rest for the next read. Where an SMTP
  server's answer to `STARTTLS` ends where a read of 8 KiB ends and more
  was received with it, the send fails as broken off, "more was received
  than was read before TLS began", where herald refused it as bytes sent
  ahead of TLS.

- A host reached on others' behalf, an ActivityPub actor's key or a
  follower's inbox, is reached through Lunarlight's reqwest egress, which
  looks its name up and refuses it before anything is sent where it
  stands for an address that is not on the internet: "`URL` may not be
  reached: its host stands for an address that is not on the internet",
  where herald said it "could not be reached: HOST resolves to an address
  that is not public". A name that cannot be looked up "could not be
  reached: its name could not be looked up: R", and a connection to such
  a host that took too long to open "could not be reached", where herald
  said it "did not answer in time".
- Such a request connects on a connection of its own to the addresses
  its name was checked against, and the headers of its answer are read a
  character for each byte, as Fetch reads them, where herald read them as
  UTF-8.

- The native binary's WebSockets are opened through Lunarlight's tokio
  egress, which reads and writes their frames itself: a message longer
  than the handshake allows closes the socket with `1009` and is received
  as that close, where herald's failed the read as broken off. A
  handshake answered with any status but `101` is refused, "`URL` may not
  be reached: it answered the handshake with 403", and one that does not
  open within `[server] silence` "did not answer in time: it did not open
  in time", where herald said each broke off.

- The native binary's SMTP streams are dialled through Lunarlight's tokio
  egress, herald keeping each write within `[http] total` and every read
  within it of the last write. A connection secured from its first byte
  is opened, TLS and all, within `[http] connect`, "did not answer in
  time: it did not open in time", where herald gave TLS a wait of its own;
  an upgrade in place begins within the shorter of the two. A TLS failure
  says rustls' own reason, without herald's "TLS with HOST failed", and
  one in an upgrade says the connection broke off, where herald said it
  could not be reached. A second upgrade is refused, "it is secured
  already", and leaves the connection as it was, where herald's broke it
  off. An upgrade with bytes waiting unread in the socket breaks off, "more
  was received than was read before TLS began". Roots that cannot be read say "the certificate authorities in FILE
  could not be read: R". A dial held to no address is refused, "its host
  stands for no address it may connect to", where herald's could not be
  reached.

- The native binary's SQLite and Postgres stores are Lunarlight's, and an
  error says what Lunarlight's store says, where herald worded it from
  what SQLite, the driver or the database said: a statement SQLite cannot
  read is "statement 1: near \"NOT\": syntax error", without the statement
  and the offset; a column herald does not read names its place, its type
  and to cast it to text, "statement 2: a column is of the type float8;
  cast it to text in the statement", where herald said "a column holds
  neither an integer nor text"; what the database said is its message
  with its SQLSTATE beside it, "terminating connection due to
  administrator command (error 57P01)", where herald gave the message
  alone, and the severity, detail and hint too for a connection that
  closed, but only for a SQLSTATE whose message names a role, a database
  or the server's state and never a row's data: of the classes 08
  (connection), 28 (authorization), 53 (resources) and 57 (operator), and
  3D000 (no such database); any other is its SQLSTATE alone, "error
  22P02", where herald quoted its message; a connection made again in
  vain is "the connection ended
  (terminating connection due to administrator command (error 57P01)) and
  could not be made again: role \"x\" is not permitted to log in (error
  28000)", where herald said "the connection closed (db error: FATAL: …)
  and could not be made again: …"; a URL that cannot be
  read is "[REDACTED:NAME] is not the address of a database"; and a
  SQLite file that cannot be made "cannot be made". A row holding bytes
  is refused as "a value is bytes, which herald binds and reads none of",
  as the D1 store refuses one.

- `herald lambda` takes its invocations through Lunarlight's Lambda
  runtime, `lunarlight-aws-lambda`, and reads and writes each HTTP
  request as `lunarlight-aws`' payload 2.0, where herald read the runtime
  API's answers and the payload itself. A request is read only as an event
  of `version` `2.0`, its `cookies` joined into one `cookie` header, and
  one that cannot be read, a body said to be base64 that is not say, fails
  as `Runtime.UnreadableEvent` with why, where herald took it for no
  request at all. An answer writes each header once, its values joined by
  `,`, and each `Set-Cookie` into `cookies`. An event herald does not take
  fails as `Runtime.UnhandledEvent`, where herald's `errorType` was
  `Unanswered`, and every failure carries Lambda's
  `Lambda-Runtime-Function-Error-Type` header. A wait for an invocation
  that timed out is asked again; an invocation without an id stops the
  function; one whose deadline is no moment, or whose event is longer than
  6 MiB, fails as `Runtime.UnreadableInvocation`; an answer the runtime API
  refuses is followed by a failure, `Runtime.RefusedAnswer`; and a `5xx`
  to an answer or a failure stops the function, "the runtime API answered
  500; the function stops", where herald took none of them for a stop. An
  unset `AWS_LAMBDA_RUNTIME_API` says "AWS_LAMBDA_RUNTIME_API is not set,
  so this is not running as a Lambda function's runtime", and one naming
  no host and port is refused.

- An AWS request, to Lambda, Secrets Manager, SES or Bedrock, is signed
  by Lunarlight's signer over the request as it is sent: its path is read
  from its URL and signed as every service but S3 reads it, where herald
  signed a path it wrote out itself, and it signs the same headers herald
  did. The time, the session token and `Authorization` come after the
  request's own headers, in that order, where herald wrote the time before
  the `x-amz-` headers and the session token last; and the signature is a
  secret of `Authorization`, as the key's id is, so a request that is shown
  shows neither.

- The `wasi:http` component, on Spin and every other host of it, sends
  through Lunarlight's Spin egress, which waits in the host for each
  answer, so requests awaited together are sent one after the other,
  where herald's client let them overlap. A request on others' behalf to
  a special-use name, such as `localhost`, is refused before it is sent,
  even where `HERALD_EGRESS_GUARDED` is `true`. A failed request says what
  Lunarlight's egress says of the host's error, where herald said what
  its client said. A connection opens within the whole of `[http] total`,
  as herald's did.

- Spin's SQLite and Postgres are Lunarlight's Spin stores, and an error
  says what Lunarlight's store says, as the native binary's does, where
  herald wrote the host's error as the host printed it; a Postgres error
  quotes the database's message under the native binary's rule. A
  Postgres URL that sets no `sslmode`, or `prefer`, is reached with
  `sslmode=require`, where Spin's host fell back to plain text. A column
  of a type herald keeps no records in is refused as "statement 1: a
  column is of the type bool; cast it to text in the statement", where
  herald read a `bool`, a `"char"` or a `timestamp` as an integer and
  refused the rest as "a column of a type herald keeps no records in"; a
  row holding bytes is refused as "a value is bytes, which herald binds
  and reads none of". A SQLite connection keeps foreign keys; a Postgres
  transaction begins by rolling back what its pooled connection was left
  in; each statement is held to as many values as it has parameters
  before any runs; and a rollback that fails after a failed statement is
  not added to the error. A component built with `spin` or
  `spin-postgres` imports `spin:postgres/postgres@4.1.0`, and with `spin`
  `spin:sqlite/sqlite@3.1.0`, where it imported `@3.0.0` of each, so it
  runs on Spin 4.0 or newer.

- The Worker's Durable Object store is Lunarlight's. In the object, the
  statements run in its own storage; from the Worker, they cross to the
  object's `transaction` method in Lunarlight's form, and the object
  answers with the wasm module's `answer`, where it ran herald's
  `worker/sql.mjs` and threw its error across. An error says what
  Lunarlight's store says, and keeps across the call whether the store
  refused or could not be reached, where herald said the store could not
  be reached with what the object threw. A transaction that changes
  anything checks the foreign keys deferred to its end. An integer past
  2^53 - 1 is refused, "an integer is past 2^53 - 1, which JavaScript
  rounds; cast it to text in the statement", where herald bound it as a
  `BigInt`; a column holding a fraction is refused, "statement 1: a column
  holds a fraction; cast it to text in the statement", and one holding
  bytes, "a value is bytes, which herald binds and reads none of", where
  herald read either as null.

- The Worker's WebSockets are opened through Lunarlight's Workers egress,
  which asks the Worker's `fetch` for the upgrade itself, where
  `worker.mjs` opened them and handed their text across. A handshake that
  does not open within `[server] silence` "did not answer in time: it did
  not open in time", where herald's waited as long as the Worker did; one
  answered with any status but `101` is refused, "`URL` may not be
  reached: it answered the handshake with 403", where herald's broke off,
  "HOST answered 403, not a WebSocket". A close the other side sends is
  answered with its code, and closing a socket closes it, where herald's
  did nothing; a close that carries no code, or a connection that ends
  without one, is a close with none, where herald's passed on `1005` or
  `1006`; a binary message is received as bytes, and one is sent, where
  herald's read one as text and refused to send one, "this host's sockets
  carry text alone"; a message longer than the handshake allows closes the
  socket with `1009` and is received as that close, where herald's took
  any length.
- A feed item's HTML is read with each carriage return a character
  reference gives (`&#13;`, `&#xd`) as a space and each NUL left out,
  before Lunarlight's reader chooses how preformatted text is written, so
  such text can be a fence where herald wrote code spans and then replaced
  each carriage return in them.
- A key herald cannot read from its secret, to sign with or to publish
  the public half of, is refused as Lunarlight's key error says why: "the
  key NAME cannot be read: it is not one PEM block of a key, with nothing
  around it but whitespace", where herald said it "is not a key ALG signs
  or verifies with". A key read whole that is of another kind is still
  refused so.
- The public half of a private key of a kind the native signer gives
  none of, an EC key among them, is refused as Lunarlight's unsupported
  key error says: "no public key of the key NAME, an EC key on P-256, is
  given here", where herald said the key "is refused here: its size, or a
  number in it, is not one this implementation signs, verifies, agrees or
  seals with".
- The Worker signs, verifies and seals through Lunarlight's WebCrypto
  backend, where herald's own Web Crypto code did. It checks an
  HMAC-SHA512 signature, which herald's said it could not; it seals and
  opens under ChaCha20-Poly1305, which Web Crypto lacks, through
  Lunarlight's RustCrypto, where herald's answered that nothing could be
  sealed; and it gives no public half of a key Web Crypto cannot sign
  with, which it refuses as the native signer refuses a key ring reads no
  pair of, where herald's read the half out of the key.
- `herald preview --format wire` holds each secret it names as
  Lunarlight's stand-in, whose value is `stand-in`, where herald's held
  `preview`, so a body that carries a secret, shown by its length alone,
  is a byte longer for each such secret: `«sealed: 151 bytes»` where it
  was 150.
- A file a config names beside `herald.toml` is read with Lunarlight's
  files reading, parted as the platform parts a path: on Linux and macOS a
  relative path that holds a `\`, such as `templates\body.md`, or starts
  with a drive, such as `C:body.md`, is refused at load, saying "the path
  leaves its directory: it holds a `\`, ..." or "... it starts at the root
  of a file system, not below it", where herald read the `\` and the `:`
  as part of a name. A path holding a NUL is refused there too. On
  Windows a `\` parts the path, as before, and a name Windows gives a
  device, such as `CON`, is refused.

- On GitHub Actions, the masks are written as Lunarlight's `masks`
  writes them, each secret's whole value and then each of its lines, one
  secret after another, where herald wrote every value and line of them
  together, the longest first. The runner masks the same values. A warning
  annotation is Lunarlight's `Annotation`, its title escaped as a
  property is; herald's two titles hold nothing that is escaped.

- A line the CLI says starts no workflow command, as Lunarlight's `inert`
  writes it: one that starts with `::`, after any white space, has a `\`
  before the `::`, and `##[`, `##vso[` and `##teamcity[` anywhere in it
  have a space before the `[`, where herald wrote them as they were. The
  format characters a line drops are `lunarlight-shown`'s, which hold
  U+2065 as well.

- The repository's `origin` is read from its git config as
  `lunarlight-gitconfig` reads it, as git does: the older
  `[remote.origin]` header, a comment after a value, escapes and a `\`
  that continues a line are read, a `[url]` `insteadOf` is put in, and an
  IPv6 host keeps its brackets; a config git refuses, or one past 1 MiB,
  names no remote; and a `.git` file is read only as `gitdir:` and one
  space, where herald's line scan took any of them otherwise.

- `herald status --summary` writes each row as Lunarlight's `Inline`
  quotes text in Markdown: Markdown's and HTML's syntax characters, `:`
  and `@` as character references and the dot of `www.` as `&#46;`, where
  herald put a backslash before each ASCII punctuation character, and a
  control or invisible character as its escape, where herald kept it. The
  summary keeps within the 1 MiB a runner takes for a step's summary, as
  Lunarlight's `Summary` keeps it, leaving out the last rows that do not
  fit and saying how many, where herald wrote every row.

- The scrubber is Lunarlight's `Learned`, finding each secret by its
  value alone, as `[REDACTED:NAME]`; no key and no shape of Lunarlight's
  redactor is turned on. Where two values held overlap in a text, the
  whole of them is one marker, `[REDACTED]` where their names differ,
  where herald wrote the longest that starts first and then what follows
  it. A name other than 1 to 64 ASCII letters, digits, `-`, `.` and `_`
  is written as `[REDACTED]`. A marker already in a text is left as it
  is, and no value is looked for across it. A secret that carries when it
  expires is held until `Learned::MARGIN` past that, where herald held
  every secret it read for as long as it ran (the owner's decision), and
  each line of a value kept or sent with its expiry is held on its own
  too.

- A workflow file is read by `lunarlight-yaml`, a plain `<<` read as
  the key it is written as, as GitHub's reader reads it (the owner's
  decision). A file with a key twice, a tag, a key that is no scalar,
  more than one document, an integer past 64 bits, or values that say
  more than 1 MiB once its aliases are expanded is not read, said as
  `which is not read (line N: …)`, where herald read its first document
  and the last of two keys. A file that is no YAML is said as `which is
  not YAML (line N: the text is not YAML)`, in place of the parser's own
  message.
- `herald init` and `herald import workflows` read a workflow's jobs and
  steps as `lunarlight-ci`'s `Workflow` reads them: a `with` or an `env`
  value written as a number or a boolean is read as the text the runner
  makes of it, and a command in a folded `run: >-` is on the line the
  `run` is on, where herald put it on the line after. `herald import
  workflows` tells a file in a shape the runner refuses, such as `jobs`
  that are no mapping, as `the file, which is not a workflow (line N: a
  value is not in the shape a runner reads a workflow in)`, where herald
  mapped its triggers; `herald init` still reads such a file as making
  no release, as no runner runs it.
- The check of who may write a GitHub repository's branches reads a
  workflow's permissions as `lunarlight-ci`'s `Workflow` reads them, and
  a workflow in a shape the runner refuses, such as a permission that is
  not `read`, `write` or `none`, is not read, said as `it is a file that
  is not a workflow (line N: …)`, where herald took it to grant nothing.

- A Postgres error names the server's message as Lunarlight's
  `Quoting::Messages` words it, as the store's own `Quoting` option, the
  message trimmed and left out where it is empty.

- On Spin, a Postgres address takes its timeouts as Lunarlight's
  `SpinPostgres::within` writes them: `connect_timeout` in whole seconds
  rounded up, and the statement timeout in milliseconds rounded up, where
  herald rounded both down; and an address that sets `options` of its own
  keeps them, with the statement timeout put before them, where herald
  left such an address without a statement timeout.

- `herald peers` edits `herald.toml` through `lunarlight-config`'s
  `Toml`: a file it cannot read is refused as `line L, column C: the
  TOML reader refuses the file`, where herald quoted `toml_edit`'s
  message.

- The store's seal is Lunarlight's `hmac` and `hmac_holds`, HMAC-SHA256
  over the path, a zero byte and the record, compared in constant time.
  The seal of every record is the same; a store key that is empty seals
  nothing, as `SharedKey` refuses it.

- JSON the CLI prints (`--format json`, a JSON log line) is written by
  `lunarlight-ci`'s `inert_json_within`, within the length of the JSON
  and at any depth: the white space between its values is left out, where
  herald wrote a line break as a space and kept the rest, and each `#` in
  a string is written as `\u0023`, where herald wrote it as it is.

- The gallery's drawings write an element's text as Lunarlight's
  `HtmlEscape` does with quotes left as they are, a `"` as it is, where
  herald wrote `&quot;`; and a message's colour in its `fill` attribute
  as `HtmlEscape::escape` does, a `'` as `&#39;`, where herald wrote it as
  it is.

- A line the CLI says or warns of is written through Lunarlight's
  `Shown`: each control character, format character and line or
  paragraph separator a name or an answer herald was handed holds is
  written as its escape, such as `\u{1b}`, `\r\n` or `\u{2028}`, where
  herald dropped it or wrote a line break as a space. A message of
  herald's own in parts, such as each secret a run could not read or
  each mistake in the config, is said one part a line, where herald
  joined the parts with a space; only the text herald was handed is
  escaped within its part. Accepted by the owner (2026-12-16).
- A feed's text and titles read their character references as
  `lunarlight-xml`'s `html::unescape` reads them, as HTML reads one
  between tags: every named reference, a legacy name without its `;`,
  and a number from 128 to 159 as Windows-1252 writes it, where herald
  read XML's five, 16 more names and any number; `&nbsp;` is a no-break
  space, where herald wrote a space. A date in RFC 5322's form is read by
  `lunarlight-http`'s `mail_date`, which reads past a weekday that is not
  the date's own. Accepted by the owner (2026-12-16).
- `herald import --store-secrets` seals a GitHub Actions secret through
  `lunarlight-crypto-rustcrypto`'s sealed box, which refuses a
  repository key of small order, as libsodium does; herald sealed under
  any 32 bytes. Accepted by the owner (2026-12-16).
- A store that keeps its records in base64, the Actions cache and a
  Forgejo or git branch, says a record that is not base64 as `it is not
  base64`, where herald quoted the decoder's message. Accepted by the
  owner (2026-12-16).
- The run's ID token is asked for and read by `lunarlight-ci`'s
  `Asking`: any 2xx answer is read, where herald read a 200 alone; a
  token that is not three base64url parts, or whose audience is not the
  one asked for, is refused as it is read. Accepted by the owner
  (2026-12-16).
- An approval form is read by `lunarlight-http`'s `Form`: a body over
  1 MiB or of more than 1000 fields names no field. Accepted by the
  owner (2026-12-16).
- The status page's cookie is written by `lunarlight-http`'s
  `SetCookie`, its attributes in the order RFC 6265 lists them,
  `Max-Age; Path; Secure; HttpOnly; SameSite`, where herald wrote
  `Path; Max-Age; HttpOnly; Secure; SameSite`, and read by its `cookies`,
  which reads no cookie from a `Cookie` header over 16 KiB. A pending
  sign-in whose `Set-Cookie` would pass 4096 bytes is refused with 503,
  as a signed-in viewer's already was, where herald sent it. Accepted by
  the owner (2026-12-16).
- The CI job a run is in is read by `lunarlight-ci`'s `Job`, which takes
  a variable set to nothing as not set: a run takes its leases as
  `local` where its run id is empty or its attempt is not a whole number
  from 1, the attempt written as a number, where herald wrote both as
  they were; and a `GITHUB_WORKFLOW_REF` naming no ref after its
  `@refs/`, or an empty `GITHUB_API_URL`, names no workflow doctor runs
  from. Accepted by the owner (2026-12-16).
- **A client's quiet bound is its whole bound.** Lunarlight's egress
  holds each request to an idle bound beside its total one; herald sets
  both to the request's own bound, `[http] timeout` or the longer one a
  call is given, so a request is given up on when it was before.
  Accepted by the owner (2026-12-17).
- **A PEM block is decoded by Lunarlight's base64.** A private key's PEM
  is read four characters at a time into one buffer by
  `lunarlight_crypto::decode_base64_into`, with no change to what is
  read or refused. Accepted by the owner (2026-12-17).
- **A Teams text's escapes are read by CommonMark's rule.** The gallery
  reads a Teams text's backslash escapes through
  `lunarlight_markdown::unescaped`: a `\` before a character that is not
  punctuation, and a `\` at the end, are kept as written, where herald
  dropped them. The committed gallery holds neither, and is unchanged.
  Accepted by the owner (2026-12-17).
- **A feed entry past the limits keeps its lines.** An entry's plain
  text is read by `lunarlight_markdown::text_flattened`; where an entry
  is past the reader's limits and is read as text alone, its paragraphs
  and list items keep their own lines, where herald joined them into
  one. Accepted by the owner (2026-12-17).
- **The gallery's site writes `>` as it is.** The site's pages are
  written by Lunarlight's Markdown render, which escapes `<` and `&` in
  text and leaves `>`, where herald wrote `&gt;`; a browser shows the
  same page. Accepted by the owner (2026-12-17).
- **A peer's window is Lunarlight's tally.** The count of what a peer
  sent in its window is stepped by `lunarlight_store::Tally`: a window
  whose start is ahead of the clock is judged as it is written, a record
  keeps the count of the window before it as `past`, and a record over
  its rate written before this change says its first refusal once more.
  Accepted by the owner (2026-12-17).
- **herald signs and verifies with Lunarlight's Ring.** An RSA key is
  read at each signing, so a key changed under one name signs at once;
  an Ed25519 signature by a key of small order is refused; HMAC with
  SHA-384 and SHA-512 and EC keys are taken; a failure of the system's
  randomness is said in Lunarlight's words. Accepted by the owner
  (2026-12-17).
- **herald.toml is edited by Lunarlight's Toml.** `herald import`,
  `herald init`, `herald queue setup`, `herald peers` and `herald preset
  eject` write through `lunarlight_config::Toml`. A file that defines a
  key twice is refused, as TOML refuses it; an import checks that each
  section it writes into is a table, and `routes` an array of tables,
  before it writes anything; an eject splices a preset's expanded
  sections as the expansion writes them, a list of tables or a table of
  tables, each over a table of its name as before, and refuses a section
  the file writes inline and a name the file gives a value that is no
  table, which it wrote over. Accepted by the owner (2026-12-17).
- **A base's client is Lunarlight's reqwest egress.** Each native client
  is `lunarlight_egress_reqwest::client` under herald's policy. The
  Lambda extension's long poll of `/next` is given up on after 900
  seconds without a byte and asked again, where it waited without bound,
  and a client that cannot be set up, or a request that fails, is said
  in Lunarlight's words. Accepted by the owner (2026-12-17).
- **Every URL is read by lunarlight-url.** A URL that names a login
  shows the login as `[REDACTED]` wherever herald writes the URL through
  its `Display`; a URL with an empty host, as `file:///x`, is no URL
  with a host; an origin is written as Lunarlight writes it; and a Slack
  slash command's form is read by `lunarlight_http::form`, which refuses
  a form over 1 MiB or 1000 fields as no command. Accepted by the owner
  (2026-12-17).
- **herald-arch reads the workspace through lunarlight-arch.** What a
  crate reaches is the graph a build of it alone holds through its
  normal and build dependencies, read by Lunarlight against the
  committed lockfile, as herald's own walk read it. No rule or layer
  changes; `sha2`, which no crate of the core or kits layers names, is
  gone from their allow lists. Accepted by the owner (2026-12-17).
- **`herald doctor --format json` writes the shared doctor report.** The
  JSON is version 1 of Lunarlight's doctor report: each note is a `warn`
  check with the id `note`, each gap and each mistake a `fail` check
  (`gap`, `mistake`), and each value still to fill a `warn` check
  (`unfilled`), `fail` with `--strict`. herald's `layer`, `online`,
  `gaps` and `federation` are under `extension`, which
  `herald-doctor.schema.json` describes; the exit code is herald's.
  Decided by the owner (2026-12-16).
- **The scrubber also withholds what a key or a shape shows to be a
  credential.** Beside each value herald knows, a value under a key that
  names a credential (`password=`, `"token":`, `HERALD_ROUND_SECRET: x`)
  and one of a shape a credential takes (`ghs_…`, `xoxb-…`) are written
  as `[REDACTED]`. A JSON `true`, `false` or `null` under such a key is
  left as it is, and a number, a list or an object there is written as a
  quoted `[REDACTED]`, so JSON stays JSON. The name under a `secret`
  key, and a `[REDACTED:NAME]` marker, are left where they stand alone,
  where the name is words of capitals, each with digits after it or
  none, or of digits, joined by `_`, each at most 15 bytes and the whole
  at most 64, as `lunarlight_redact::reference::is_reference` says; a
  name of another form is withheld where it is shown. `herald queue
  setup` takes only such a name; `herald import` writes only such names,
  splitting a word where digits are followed by a letter or past 15
  bytes and leaving out the words past 64; and the tokens herald signs
  in for are named `TEAMS_BOT_TOKEN`, `GMAIL_SENDER_TOKEN` and
  `GRAPH_SENDER_TOKEN`. A status link, a Matrix registration's tokens,
  the value of each header `herald preview` shows and the ARN
  `HERALD_SECRETS_ARN` names are shown on purpose, and left where they
  stand alone. A gap and a note that a feature is served only where its
  setting is made name their key after the feature (`keeping records in
  sqlite, which store.kind asks for, cannot be served: …`), so no key
  stands where a credential's would. Decided by the owner (2026-12-16).
- **A model is asked through lunarlight-llm.** Each model's API is
  `lunarlight_llm::Api` at the model's base, with its key placed the
  provider's own way or in the header the config names, and its answer
  read within the model's `most`; TypeSafe is asked `Questions` of one
  choice each, and a model a host runs is asked an `Inference`. The
  config stays the policy for plain HTTP: a base it allows (HTTPS, plain
  HTTP on this machine, or elsewhere with `insecure = true`) is taken as
  it is. A Bedrock request is signed with the `Content-Type` the request
  already names.
- **Canonical JSON breaks a tie as RFC 8785 does.** herald's canonical
  JSON is `lunarlight_json`'s: a double that lies halfway between two
  shortest decimals is written with its last digit even, as RFC 8785
  lists (`1424953923781206.25` is written `1424953923781206.2`), where
  herald could write the other; and an integer no double holds is
  refused as `an integer reads as a double written otherwise`, without
  the number. Accepted by the owner (2026-12-17).
- **A proof is Lunarlight's `eddsa-jcs-2022`.** A document with an
  `@context` carries it in its proof's members as the cryptosuite asks
  (herald's own documents have none, so none of their bytes change); the
  proved text keeps the document's members in the order `serde_json`
  wrote them, with `proof` after them, so the static log's `.sig` file
  and a pushed envelope's body list `proof` last; a proof whose
  `created` or `expires` is no string is refused; the refusals are
  Lunarlight's (`the document carries no proof`, `the proof is for
  another purpose`, `the proof does not say when it was made`). Accepted
  by the owner (2026-12-17).
- **A message signature is Lunarlight's RFC 9421.** herald signs with
  the same parameters in the same order, so its signatures are
  unchanged. A signature it is shown is read by RFC 9651's grammar and
  Lunarlight's components: a parameter of the wrong type and a part
  covered twice are refused; `;key`, `;bs` and a field marked `;req` are
  read (a field of the request a response answers is missing, so such a
  signature has no base); a folded field line is unfolded; the target
  URI's path and query are signed as sent, its host and port as the URL
  Standard writes them, and one naming a user or no host is refused. A field `fields` cannot write in a
  structured field (a key id past ASCII) is refused where it was
  written. The refusals are Lunarlight's words, but for `the message
  carries no signature tagged herald` and `the signature names no key`,
  which stay herald's; a URL that is no address with a host is refused
  as `the request's target is not an absolute URI with a host and no
  user information`. Accepted by the owner (2026-12-17).
- **WebFinger and NodeInfo are Lunarlight's.** A WebFinger query is read
  by `lunarlight_activitypub::webfinger::asked`: as a form, so `+` reads
  as a space; a query naming no `resource`, naming it twice, or naming
  one that is neither an `acct:` account nor an `http(s)` URL on a host
  name is refused 400, as RFC 7033 (section 4.2) asks, where herald
  answered 404 as no such actor; and an account's host is read in lower
  case, so `acct:cli@HERALD.example` finds the actor
  `acct:cli@herald.example` does. The answer is
  `lunarlight_activitypub`'s `Jrd`, and the NodeInfo links document its
  `nodeinfo::links`: the same members, written subject, aliases, links,
  and each link's `rel`, `type`, `href`, in RFC 7033's order, where
  `serde_json` wrote them sorted. Accepted by the owner (2026-12-17).
- **A model is asked as `lunarlight_llm` writes the request.** Every
  request names `Accept: application/json`; a chat server is sent
  `max_tokens`, the model's `tokens` (4096 where the config names none);
  Anthropic's user message is a list of one text block; Spin's prompt is
  the questions, then `Answer with one JSON value, and nothing else, that
  meets this JSON Schema:` and the schema's canonical form on the next
  line, then the state's JSON string alone. TypeSafe's body, Gemini's and
  Workers AI's, and Bedrock's schema text are written as herald wrote
  them. Accepted by the owner (2026-12-17).
- **Every answer is held to the schema of the options.** An answer that
  names an option not offered, a member the schema does not name, or no
  answer to a question is refused, and the task's next model is asked;
  an answer the model declined, that was cut off at its tokens, or that
  filled the model's context, as the provider's stop reason says, is
  refused likewise; JSON that writes a key twice is refused. TypeSafe's
  answer to each question is held to its kind: a `choice` among the
  options with a `confidence` and the probability of each option
  offered, each from 0 to 1. An answer that names no model is kept as
  the configured model's. Accepted by the owner (2026-12-17).
- **Why a model gave no answer is `lunarlight_llm`'s.** It is a
  `lunarlight_llm::Error`, whose `Kind` names a refused key, a rate limit, a refusal, a cut-off answer and the rest in
  Lunarlight's words. The `Infer` port is `lunarlight_llm`'s: it takes a
  `lunarlight_llm::Inference` and answers the model's `Answer`, read within
  the inference's limits and held to the schema by the host's adapter,
  `lunarlight_llm_workers::WorkersAi` or `lunarlight_llm_spin::SpinLlm`,
  or that error, a host's thrown words read by `Inference::failed`. Nothing shows the words: the
  board says `no model it asked answered` for every one. Accepted by the
  owner (2026-12-17).
- **A base or a key no request can carry is refused before any run.** A
  model's base is held to `lunarlight_http::Base`: one with a login, a
  query or a fragment, or one no reader of a URL finds the same host in,
  fails the config's load, naming the model's `base` and the fault in
  Lunarlight's words, never the base itself. A key, which the config
  names only as a secret, that is empty, holds a byte that is not
  printable ASCII, or a space at an end, as
  `lunarlight_http::Credential` checks one, stops every run before it
  starts (`the model "<name>" reads its key from <secret>, and …`), and
  doctor names it. Decided by the owner (2026-12-17); the key refused
  when a run reads its secrets, decided by the owner (2026-12-18).
- **A model's `response_format` is a setting.** An `openai-compatible`
  model, a preset of it, and a `workers-ai` model with a binding take
  `response_format`, one of `lunarlight_llm::ChatFormat`'s names:
  `json_schema`, the schema under its name, strictly, a chat server's
  where absent; `schema_alone`, the schema alone, a binding's where
  absent; `json_object`; or `told`. Every other kind holds the answer
  its own way, and a config giving it `response_format` does not load.
  Decided by the owner (2026-12-17).
- **A chat's Markdown is written by `lunarlight_markdown::chat`.** Each
  destination's `Markup` is a constant Lunarlight `Profile` and whether
  its list items take a config's bullet; `Markup::spelled` adds the
  destination's symbols, and a piece no part holds is cut rather than
  refused (`LastResort::Cut`). A markup that escapes entities, Slack's,
  breaks no sigil, as herald's did not. The Markdown is read by
  Lunarlight's parser in place of `pulldown-cmark`. herald's tests and
  its markup fuzz target judge each text by Lunarlight's oracle,
  `chat::inert`, and a title is shortened by `Measure::shortened`, the
  ellipsis alone where no grapheme fits beside it, as before.
- **Teams shows a link's target as it is written.** Teams' profile sets
  `targets_as_written`: `([https://example.org/a_b](https://example.org/a_b))`,
  with a backslash only before what Teams could read as a mark. Decided
  by the owner (2026-12-18).
- **HTML is written as Lunarlight's renderer writes it.** In Matrix's
  `formatted_body` and an ActivityPub note's `content`, a code block's
  last line has no line end before `</code>`, and a nested list closes
  as `</ul></li>` on one line. Accepted by the owner (2026-12-18).
- **A long text is cut where Lunarlight cuts it.** A list or a quote too
  long for one part is cut between its items, and each part holds as
  much as fits, so a long text is sent in other parts than before, and
  sometimes in more or fewer: the gallery's long deployment fills each
  Mastodon reply with 27 list items where it held 20, and is sent to
  Matrix in one message more. A list is read as one list across its
  parts, so a list with a blank line between any two items is a loose
  list, and its HTML writes each item in a paragraph. Accepted by the
  owner (2026-12-18).
- **Markdown Lunarlight refuses is shown as it is.** A body over 256 KiB,
  nested deeper than 128, or holding one of the two shapes its parser
  cannot read (a block left open across a list item, an underline with
  no heading) is written as its literal text, every mark escaped, rather
  than as Markdown. Accepted by the owner (2026-12-18).
- **A host's model is asked through Lunarlight's adapters.** Spin's
  model is asked at the ask's temperature where it sets one, else at
  `lunarlight_llm_spin::Sampling`'s 0.8, where herald always asked at
  0.8; the tokens Spin counted are read; an error of Spin's interface
  is written in its kebab-case name (`model-not-supported`,
  `runtime-error: …`, `invalid-input: …`). An inference for Workers AI
  that carries no inputs is refused as `unsupported`, where herald
  refused it as a server error. Accepted by the owner (2026-12-18).
- **Every AWS region is held to `lunarlight_aws::is_region`.** A
  Bedrock model's region is checked by it when the config loads, as
  `models.<name>.region: "<region>" is no region`, and herald-aws's
  `region_refused`, which a DynamoDB store's region and the region herald
  reads on AWS Lambda are checked by when they are read, is it too: the
  signer at this pin refuses what `is_region` refuses. A region in upper
  case, ending in `-` or longer than 63 bytes is refused, and the refusal
  says to write it as AWS names it, in lower-case ASCII letters, digits
  and `-`; before, such a region was taken there and every request for
  it failed. Accepted by the owner (2026-12-18).
- **A field's value is read as a signature covers it.** `Message::field`
  (the entity tag an answer saying nothing changed is held to) and the
  `Content-Digest` a request's and an answer's body is checked against
  are read by `lunarlight_signature::message::combined`, which unfolds an
  obsolete folded line into one space, where herald kept the line break.
  The value then matches what the signature covers. A conforming HTTP
  client sends no folded line. Accepted by the owner (2026-12-18).
- **Spin's model with no prompt.** An inference for Spin's model that
  carries no prompt is refused as `unsupported`, where herald refused it
  as a server error, as it now refuses one for Workers AI that carries
  no inputs. herald asks Spin's model only with a prompt. Accepted by the owner
  (2026-12-18).

- **A signature base names the host and port as a client sends them.**
  `@target-uri` and `@authority` write the host as the URL Standard
  does and leave out the scheme's default port, read as a number. The
  signatures herald made at Lunarlight ab2f7b32 are kept in
  `crates/herald-crypto/fixtures/signatures-made-at-lunarlight-ab2f7b32.test.json`
  and read back by `crates/herald-crypto/tests/across_pins.rs`: Ed25519
  requests and answers over URLs herald's config writes through
  `Address` (a host, a port, a punycode host, an IPv6 host) and URLs
  built from a `Host` header (with a query, a port, an upper-case host,
  `:443`, a punycode host, an IPv6 host), and RSA ActivityPub
  deliveries to inboxes `Address` reads. Every one of them verifies at
  this pin, and this pin signs each byte for byte as ab2f7b32 did, so a
  peer on older herald and one on this herald accept each other's
  signatures over them. Two Ed25519 forms are signed otherwise:
  `https://Bücher.example/…`, signed as `https://bücher.example/…`
  before and as `https://xn--bcher-kva.example/…` here, and
  `https://herald.example:0443/…`, signed with `:0443` before and with
  no port here. A signature made before over either is refused here,
  and one made here verifies here. An RSA delivery to either inbox is
  signed as before, since `Address` wrote both hosts so at ab2f7b32
  too. Those two forms reach a base only through a `Host` header holding
  a non-ASCII host or `0443`. Accepted by the owner (2026-12-18),
  after the cross-version test.

- **Email boundaries are Lunarlight's.** A message's parts are divided
  by `=_alternative` where herald wrote `=_herald`, and Mailgun's form by
  `=_form:` where herald wrote `=_herald_form`; no reader depends on a
  boundary's name. Accepted by the owner (2026-12-18).
- **An empty subject writes no `Subject`.** A title of nothing or of
  whitespace alone wrote `Subject:` with no value; it writes no field,
  which RFC 5322 (section 3.6) allows. Accepted by the owner
  (2026-12-18).
- **A parent is a Message-ID Lunarlight reads.** herald took any
  `<…>` of up to 900 printable ASCII bytes as a parent; Lunarlight's
  `MessageId::parse` takes `left@domain`, a dot-atom at a host name, up
  to 960 bytes, in angle brackets or not. A Resend Message-ID read back
  as `a2@example.org` is kept as `<a2@example.org>` and threads the next
  part, where it was dropped; `<aaa>`, with no `@`, threads nothing.
  Accepted by the owner (2026-12-18).
- **More refusals of an email API wait.** Read by
  `lunarlight_mail::vendors`, where herald refused or waited its own
  length, each a wait its provider documents:

  | Answer | herald | Lunarlight |
  | --- | --- | --- |
  | Amazon SES `ThrottlingException`, Mailgun 420 | `limited` | `Retry-After`, else `limited` |
  | Amazon SES 400 `TooManyRequestsException` | refused | `limited` |
  | Gmail 403 `rateLimitExceeded`, `userRateLimitExceeded`, `dailyLimitExceeded` | refused, naming the credential | `limited` |
  | 408 from any API; Resend 409 `concurrent_idempotent_requests` | refused | `outage` |

  Accepted by the owner (2026-12-18).
- **A refusal names more codes.** Gmail's refusal names its error's
  reason (`Gmail refused it with 400: invalidArgument`, where herald
  named none), and a code may hold `_` where herald repeated letters and
  digits alone. Accepted by the owner (2026-12-18).
- **Requests are written by Lunarlight.** Every API is sent `Accept:
  application/json`, so Amazon SES's signature signs
  `accept;content-type;host;x-amz-date`; Postmark is sent no `TextBody`
  where the text is empty beside HTML; JSON members stand in Lunarlight's
  order; Resend's idempotency key holds at most 255 bytes, where herald
  sent 256 (herald's keys are far shorter); and a provider's empty id
  for a message is not kept, where herald kept it. Accepted by the owner
  (2026-12-18).
- **An SMTP session refuses earlier.** A password PLAIN cannot carry (a
  NUL), an empty LOGIN credential and an XOAUTH2 token holding `\x01` are
  refused before herald dials ("the user name or the password holds a
  character its mechanism cannot carry"), where herald sent them; a reply
  the server sends before herald asks ends the session ("the SMTP server
  sent a reply nothing asked for"), where herald read it as the next
  command's answer. Accepted by the owner (2026-12-18).
- **A credential no header carries is refused as Lunarlight says it.**
  A Postmark, Resend or Mailgun credential holding a line break is
  refused before any request is written ("Postmark: the credential
  is empty, or holds a character its header cannot carry as it is
  written"). herald wrote Postmark's and Resend's request with a header
  `lunarlight-http` holds unsendable, and sent Mailgun's, the key in
  base64 in its `Authorization`. Accepted by the owner (2026-12-18).
- **Each SMTP reply is waited for within RFC 5321's waits.** `Signing`
  and `Probing` carry the host's clock and its timer, `Host::pauser()`,
  and an SMTP session is carried by `lunarlight_mail::deliver` with
  `lunarlight_mail::Waits::new()`: five minutes for the greeting, `EHLO`,
  `STARTTLS`, `AUTH`, `MAIL FROM` and each `RCPT TO`, two for `DATA`,
  three for each 64 KiB of the message written and ten for its answer.
  herald waited on a silent server for as long as its connection stayed
  open. A server that says nothing within a wait is left, as a
  connection that broke is ("nothing came within 300s"); one that closes
  before its reply is "the server closed the connection before its
  reply", where herald said "SMTP closed the connection before its
  reply"; and a session ends by closing its connection, after `QUIT` is
  answered or within a minute, where herald dropped it. A host with no
  timer refuses each SMTP connection before it
  dials ("this host has no timer to bound each wait for an SMTP server's
  reply, so it sends no email by SMTP"); those hosts, Fastly Compute
  and the WASI component, open no TCP connection either. A preview's
  session, whose every answer comes at once, waits for none. Decided by
  the owner (2026-12-19).
- **Resend's Message-ID is read back by Lunarlight**
  (`Api::read_message_id`). An id beyond letters, digits and hyphens is
  asked for percent-encoded, where herald did not ask (Resend's are
  UUIDs), and an answer naming `message_id` twice threads nothing.
- **NodeInfo is written sorted by Lunarlight**
  (`NodeInfo::to_json_sorted_with`), byte for byte what herald wrote, as
  the owner decided (2026-12-18). A count of actors past 2^53, which no
  JSON reader holds exactly, leaves its members in the schema's order.
- **A Microsoft Teams post is written, cut and read by
  `lunarlight_chat`**, through the kit `herald-chat`, for the webhook and
  the bot. Every text is cut where herald cuts it, by the same limits and
  the same markup. herald keeps the sign-in, the cards that only mention
  members, the lines it tells of a step and its answers to commands.

  | What | herald | Lunarlight |
  | --- | --- | --- |
  | JSON members of a card; a preview's headers | sorted; `Content-Type` before `Authorization` | Lunarlight's order |
  | a part whose card passes 28 KB (80 KB for the bot) | refused | cut into more messages |
  | a title and links that alone pass it | refused, naming both sizes | refused: "Microsoft Teams: a piece of the post that is never cut is longer than a message may be" |
  | a link longer than 512 characters, or past 25 buttons | a button | shown under the text as a link |
  | a button's URL holding a character no URL holds | written as given | percent-encoded |
  | a `*`, `~`, `` ` ``, `[` or `]` in the text of a link shown under the post | as written | escaped, so it shows as it is |
  | a scheme written `HTTPS:` in a post's link | written as given | lower case |
  | a post with a blank title | a blank title | the project's name |
  | a `[people]` name longer than 64 characters | mentioned by it | mentioned by the label and a number |
  | a deletion answered 404 or 410 | refused | done, as on herald's other destinations |
  | a `conversation` of more than 255 bytes, or holding a space or a character outside ASCII | sent | refused |
  | `threads = true` where `conversation` is itself a thread (`;messageid=`) | parts posted to `replyChains` under it | parts posted in that thread |
  | an answer that names its wait in a rate limit header other than `Retry-After` | the config's wait | the wait it names |
  | what Teams says of a refusal | as sent | with credentials withheld |

- **A post is taken up in as many messages as its cut now has.** A route's
  steps are planned from the destination's own cut (`Reach::parts`), and an
  edit under way takes, beside the steps it recorded, each part they did
  not plan (`herald_core::resumed`), so no part of a post in flight is
  lost, and none is posted twice.

### Open for the owner

1. **A name that ends in a number is no host's name**
   (`lunarlight_mail::is_host_name`, RFC 1123 section 2.1). An email
   destination's `hello`, `tenant` and `domain` are refused at load where
   they are a bare IPv4 address or end in a number (`192.0.2.1`,
   `mail.123`), where herald took them. Its `host` still takes an IP
   address; one such as `mail.123`, which herald took and never dialled,
   is refused at load.
2. **Dependabot's commit metadata is read by Lunarlight**
   (`lunarlight_version::Bumps::read`), where a pull request's title gives
   no size. A message not read whole (`Bumps::complete`) names no bump,
   not even its title's, so no rule that asks `bump` or `packages` takes
   the pull request.

   | Message | before | now |
   | --- | --- | --- |
   | declares more updates than its metadata names | judged by those named | refused |
   | an entry with no name, or one holding a space or a comma | judged | refused |
   | a quoted name, `"@scope/name"` | held its quotes, so `@scope/*` never matched | the name |
   | text and metadata of different versions | the metadata's step | unknown |
   | text moving further than `update-type` says | the metadata's step | the larger |
   | a package the text alone names | passed over | judged by its versions |
   | a subject that is no bump, or names one package and no version, as Dependabot's `Bump actions/setup-node` does (Lunarlight owe 53) | judged | refused |

3. **A symbol Lunarlight holds unsafe is refused at load.** A Teams
   destination's `symbols` may hold a symbol outside ASCII, `-`, `*`, `+`
   or `_`; a letter, a digit or other ASCII punctuation (`done = "x"`),
   which herald wrote, is refused, naming a symbol to give.
4. **A post is cut again for each of its messages.** Lunarlight cuts a
   whole post for each request, so a post of `n` messages is cut `n + 2`
   times, where herald cut it once.

## Alternatives

- **Keep herald's surface (ADR-0143).** Every port and value is defined
  twice and converted at each crossing, and every Lunarlight change is
  followed by a bridge change. Rejected by the owner on 2026-12-14.
- **Keep `«secret:NAME»`**, with Lunarlight letting a consumer choose its
  marker. herald would differ from every other Lunarlight consumer in the
  one place a reader looks for a leak. Rejected by the owner on 2026-12-14.
- **Keep herald's branch stores, or have `BranchKv` read a file without a
  stamp.** The first keeps a second branch store; the second makes
  Lunarlight read a format no Lunarlight store writes. The owner chose a
  one-time rewrite on 2026-12-14.
- **Keep herald's own refusal of `::/96` beside Lunarlight's.** It
  refuses nothing Lunarlight's rule lets through. Decided against by the
  owner on 2026-12-14: herald follows Lunarlight's shared rule.

## Consequences

- herald's crates name Lunarlight's types, and a Lunarlight change to one
  reaches herald's code at the next revision.
- A deployment that keeps its records on a branch rewrites them once.
- The logs and previews show secrets as `[REDACTED:NAME]`.
- `herald-arch` judges what a crate reaches by the graph a build of that
  crate alone holds, with its own features, as `cargo tree` resolves it. A
  Lunarlight crate that turns a feature on for the whole workspace, as
  `lunarlight-egress-tokio` turns on `lunarlight-rand`'s `system`, counts
  against the crates whose own build holds it, and no other.
