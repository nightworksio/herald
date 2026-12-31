# ADR-0158: What herald says in a chat is a catalog of messages

**Status:** Accepted; extends [ADR-0016](0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md) and [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md)
**Date:** 2026-12-31

## Context

herald answers commands, labels buttons and describes its commands to the
members of a chat. A config words each phrase as it likes, under its name in
`wording` (ADR-0016). herald's own words were in the code, in English, so
nobody who does not read the code could translate them.

Lunarlight keeps what a crate says in a catalog: a TOML file for each
language, each message with a note for its translator and the kind of each
argument. It writes the English as functions of a crate, and `lunarlight-said`
carries a message with its id and arguments beside its English.

## Decision

1. **The catalog is `crates/herald-core/messages/`.** `en.toml` holds every
   message, and `src/messages.rs` is written from it by
   `cargo run -p herald-core --example messages`. A test holds the two to each
   other, and another holds the catalog to Lunarlight's check.
2. **A message's id is the phrase's name.** `chat.already_subscribed` is what
   `wording.already_subscribed` words. The `date` phrase is a pattern, and no
   message.
3. **The config's words come first.** A phrase it words is its template, given
   the same values as before, and herald's message where the template cannot
   be rendered.
4. **A sentence within a sentence is a message.** What a press will do and did,
   how long a thing lasts and why a button does nothing are given to the
   sentence that holds them as messages, so each is said in one language with
   it. An operator's words stand within herald's sentence as `chat.worded`,
   and herald's within an operator's as text.
5. **How long a thing lasts is herald's own words**, a message for each unit
   with its plural: "an hour", "3 days".
6. **Every other language waits.** A language is a file beside `en.toml` and a
   setting that names it; neither is part of this decision.

## Differences

What a member reads is the same. Two reasons a pressed button does nothing
hold an apostrophe, which was sent to Markdown escaped and is now sent as it is.

## Options weighed

| Option | Why not |
|--------|---------|
| **The catalog read where herald runs** | English needs no file read, and a layer would carry a TOML reader for one language |
| **The phrases kept as templates, one file a language** | A template cannot say a language's plurals, and nothing checks its values against the English |

## Consequences

- `herald-core` names `lunarlight-said`, which names nothing itself, and its
  tests name `lunarlight-catalog`.
- `Phrase::default_text` is `Phrase::fixed`, which answers nothing for a phrase
  that takes values, and `in_words` is no longer public.
