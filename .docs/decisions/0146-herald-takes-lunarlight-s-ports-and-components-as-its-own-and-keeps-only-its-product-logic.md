# ADR-0146: herald takes Lunarlight's ports and components as its own, and keeps only its product logic

**Status:** Accepted; supersedes [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md) decisions 1, 3 and 8 and its `public` row; amends [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md), [ADR-0090](0090-a-forgejo-repository-keeps-herald-s-records-on-a-branch-as-a-github-one-does.md) and [ADR-0103](0103-a-gitlab-project-keeps-herald-s-records-on-a-branch-as-numbered-versions-each-written-by-one-commit.md) on how a branch holds herald's records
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
- `lunarlight-egress`'s `outward::internal` judges an IPv4-compatible
  address in `::/96` by the IPv4 address it carries.

## Decision

1. **herald uses Lunarlight's ports and types directly.** Where a
   Lunarlight component does a piece of work, herald calls it and names its
   types: `Secret`, `SecretText`, `Request`, `Response`, `HttpError`,
   `Http`, `Kv`, `Sql`, `Clock`, `Timer`, the crypto, socket and retry
   ports, and every component's own. `herald-ports` keeps herald's product
   ports alone: the record store and its parts, markers, the keyring,
   inference, the operator token. `herald-lunarlight`'s bridges are
   removed. ADR-0143 decision 1 is superseded.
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
   is.** herald's own refusal of `::/96` is removed; an IPv4-compatible
   address is judged by the IPv4 address it carries.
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
- **Keep refusing all of `::/96`.** Decided against by the owner on
  2026-12-14: herald follows Lunarlight's shared rule.

## Consequences

- herald's crates name Lunarlight's types, and a Lunarlight change to one
  reaches herald's code at the next revision.
- A deployment that keeps its records on a branch rewrites them once.
- The logs and previews show secrets as `[REDACTED:NAME]`.
