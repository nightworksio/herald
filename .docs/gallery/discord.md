# discord

## release

### plain

![release (plain) on discord](discord/release-plain.svg)

```text
release to discord, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
release to discord, sample release (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project v1.2.0","description":"## Added\n\n- a sample change","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

### pre-release

![release (pre-release) on discord](discord/release-pre-release.svg)

```text
release to discord, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    ## Added
    
    - a sample change
```

```text
release to discord, sample release (pre-release):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project v1.2.0-rc.1 · pre-release","description":"## Added\n\n- a sample change","color":9406663,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

### long

![release (long) on discord](discord/release-long.svg)

```text
release to discord, sample release (long):
  title: sample-project v1.2.0
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind release --sample long` prints it all
```

```text
release to discord, sample release (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project v1.2.0","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on discord](discord/release-no-body.svg)

```text
release to discord, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to discord, sample release (no-body):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project v1.2.0","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

## package-version

### plain

![package-version (plain) on discord](discord/package-version-plain.svg)

```text
package-version to discord, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
package-version to discord, sample package-version (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project sample package v1.2.0","description":"## Added\n\n- a sample change","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

### pre-release

![package-version (pre-release) on discord](discord/package-version-pre-release.svg)

```text
package-version to discord, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    ## Added
    
    - a sample change
```

```text
package-version to discord, sample package-version (pre-release):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project sample package v1.2.0-rc.1 · pre-release","description":"## Added\n\n- a sample change","color":9406663,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

### long

![package-version (long) on discord](discord/package-version-long.svg)

```text
package-version to discord, sample package-version (long):
  title: sample-project sample package v1.2.0
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind package-version --sample long` prints it all
```

```text
package-version to discord, sample package-version (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project sample package v1.2.0","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on discord](discord/package-version-no-body.svg)

```text
package-version to discord, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to discord, sample package-version (no-body):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project sample package v1.2.0","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

## feed-entry

### plain

![feed-entry (plain) on discord](discord/feed-entry-plain.svg)

```text
feed-entry to discord, sample feed-entry (plain):
  title: sample-project: A sample entry
  part 1:
    The sample entry\'s text\.
```

```text
feed-entry to discord, sample feed-entry (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: A sample entry","description":"The sample entry\\'s text\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/entry#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Read","url":"https://example.org/entry"}]}]}
```

### long

![feed-entry (long) on discord](discord/feed-entry-long.svg)

```text
feed-entry to discord, sample feed-entry (long):
  title: sample-project: A sample entry
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind feed-entry --sample long` prints it all
```

```text
feed-entry to discord, sample feed-entry (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: A sample entry","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on discord](discord/message-plain.svg)

```text
message to discord, sample message (plain):
  title: sample-project: A sample message
  part 1:
    What the sample app says\.
```

```text
message to discord, sample message (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: A sample message","description":"What the sample app says\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"Release","url":"https://example.org/release"},{"type":2,"style":5,"label":"Changelog","url":"https://example.org/changelog"}]}]}
```

### long

![message (long) on discord](discord/message-long.svg)

```text
message to discord, sample message (long):
  title: sample-project: A sample message
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind message --sample long` prints it all
```

```text
message to discord, sample message (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: A sample message","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on discord](discord/run-plain.svg)

```text
run to discord, sample run (plain):
  title: sample-project: CI failed on main
  part 1:
    Add a sample
```

```text
run to discord, sample run (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: CI failed on main","description":"Add a sample","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"run","url":"https://example.org/run"}]}]}
```

### long

![run (long) on discord](discord/run-long.svg)

```text
run to discord, sample run (long):
  title: sample-project: CI failed on main
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind run --sample long` prints it all
```

```text
run to discord, sample run (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: CI failed on main","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on discord](discord/run-no-body.svg)

```text
run to discord, sample run (no-body):
  title: sample-project: CI failed on main
  part 1:
```

```text
run to discord, sample run (no-body):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: CI failed on main","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"run","url":"https://example.org/run"}]}]}
```

## alert

### plain

![alert (plain) on discord](discord/alert-plain.svg)

```text
alert to discord, sample alert (plain):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity\: high\.
```

```text
alert to discord, sample alert (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Code scanning alert #1 opened: A sample finding","description":"Severity\\: high\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"alert","url":"https://example.org/alert"}]}]}
```

### long

![alert (long) on discord](discord/alert-long.svg)

```text
alert to discord, sample alert (long):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity\: high\.
```

```text
alert to discord, sample alert (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Code scanning alert #1 opened: A sample finding","description":"Severity\\: high\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"alert","url":"https://example.org/alert"}]}]}
```

## pull-request

### plain

![pull-request (plain) on discord](discord/pull-request-plain.svg)

```text
pull-request to discord, sample pull-request (plain):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample\-author
    - add\-a\-sample into main
    - labels\: enhancement
```

```text
pull-request to discord, sample pull-request (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Pull request #1 merged: Add a sample","description":"- by sample\\-author\n- add\\-a\\-sample into main\n- labels\\: enhancement","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/pull"}]}]}
```

### long

![pull-request (long) on discord](discord/pull-request-long.svg)

```text
pull-request to discord, sample pull-request (long):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample\-author
    - add\-a\-sample into main
    - labels\: enhancement
```

```text
pull-request to discord, sample pull-request (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Pull request #1 merged: Add a sample","description":"- by sample\\-author\n- add\\-a\\-sample into main\n- labels\\: enhancement","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/pull"}]}]}
```

## issue

### plain

![issue (plain) on discord](discord/issue-plain.svg)

```text
issue to discord, sample issue (plain):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample\-author
    - labels\: bug
```

```text
issue to discord, sample issue (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Issue #3 closed: A sample issue","description":"- by sample\\-author\n- labels\\: bug","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"issue","url":"https://example.org/issue"}]}]}
```

### long

![issue (long) on discord](discord/issue-long.svg)

```text
issue to discord, sample issue (long):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample\-author
    - labels\: bug
```

```text
issue to discord, sample issue (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Issue #3 closed: A sample issue","description":"- by sample\\-author\n- labels\\: bug","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"issue","url":"https://example.org/issue"}]}]}
```

## milestone

### plain

![milestone (plain) on discord](discord/milestone-plain.svg)

```text
milestone to discord, sample milestone (plain):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone\'s description\.
```

```text
milestone to discord, sample milestone (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","description":"The sample milestone\\'s description\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"milestone","url":"https://example.org/milestone"}]}]}
```

### pre-release

![milestone (pre-release) on discord](discord/milestone-pre-release.svg)

```text
milestone to discord, sample milestone (pre-release):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone\'s description\.
```

```text
milestone to discord, sample milestone (pre-release):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","description":"The sample milestone\\'s description\\.","color":9406663,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"milestone","url":"https://example.org/milestone"}]}]}
```

### long

![milestone (long) on discord](discord/milestone-long.svg)

```text
milestone to discord, sample milestone (long):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind milestone --sample long` prints it all
```

```text
milestone to discord, sample milestone (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on discord](discord/milestone-no-body.svg)

```text
milestone to discord, sample milestone (no-body):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
```

```text
milestone to discord, sample milestone (no-body):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"milestone","url":"https://example.org/milestone"}]}]}
```

## deployment

### plain

![deployment (plain) on discord](discord/deployment-plain.svg)

```text
deployment to discord, sample deployment (plain):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    Deployment finished successfully\.
    
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample\-author
```

```text
deployment to discord, sample deployment (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Deployment of v1.2.0 to production succeeded","description":"Deployment finished successfully\\.\n\n- commit 0123456789abcdef0123456789abcdef01234567\n- by sample\\-author","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"environment","url":"https://example.org/environment"},{"…
… cut here; `herald preview --destination discord --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on discord](discord/deployment-long.svg)

```text
deployment to discord, sample deployment (long):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
    - a sample change
… cut here; `herald preview --destination discord --kind deployment --sample long` prints it all
```

```text
deployment to discord, sample deployment (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Deployment of v1.2.0 to production succeeded","description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 5:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 6:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&thread_id=0
    Content-Type: application/json; charset=utf-8
… cut here; `herald preview --destination discord --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on discord](discord/deployment-no-body.svg)

```text
deployment to discord, sample deployment (no-body):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample\-author
```

```text
deployment to discord, sample deployment (no-body):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-project: Deployment of v1.2.0 to production succeeded","description":"- commit 0123456789abcdef0123456789abcdef01234567\n- by sample\\-author","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"environment","url":"https://example.org/environment"},{"type":2,"style":5,"label":"log","url":"…
… cut here; `herald preview --destination discord --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on discord](discord/report-daily.svg)

```text
report to discord, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    **release\: not ready**
    
    - sample\-owner\/sample\-project\#​1 (<https://github.com/sample-owner/sample-project/pull/1>) failed\: sample\-check and 1 more
    - base branch main of sample\-owner\/sample\-project failed\: sample\-check
    - \(private\)
    - and 1 more
    
    **waiting\-on\-review**
    
    - sample\-owner\/sample\-project\#​1 (<https://github.com/sample-owner/sample-project/pull/1>) Add a sample\: review\-requested\, 15d\, stale
    
    **bumps**
    
    - sample\-package to 1\.1\.0\: 1 open\, 1 green\, 0 failing
    **load**
    - team sample\-team\: 1 requested\, 1 reviewed
    - sample\-area \(paths\)\: 1 requested\, 1 reviewed
    - other\: 1 requested\, 1 reviewed
    **advisories**\: 1 open
    - sample\-owner\/sample\-project (<https://github.com/sample-owner/sample-project/security/dependabot/1>) dependency\-scanning high\: A sample advisory\, open\, 0m old
```

```text
report to discord, report daily (sample view):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"queue: 2 open pull requests, 2 stale","description":"**release\\: not ready**\n\n- sample\\-owner\\/sample\\-project\\#​1 (<https://github.com/sample-owner/sample-project/pull/1>) failed\\: sample\\-check and 1 more\n- base branch main of sample\\-owner\\/sample\\-project failed\\: sample\\-check\n- \\(private\\)\n- and 1 more\n\n**waiting\\-on\\-review**\n\n- sample\\-owner\\/sample\\-project\\#​1 (<https://github.com/sample-owner/sample-project/pull/1>) Add a sample\\: review\\-requested\\, 15d\\, stale\n\n**bumps**\n\n- sample\\-package to 1\\.1\\.0\\: 1 open\\, 1 …
… cut here; `herald preview --destination discord --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on discord](discord/nudge-plain.svg)

```text
nudge to discord, sample nudge (plain):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to discord, sample nudge (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-owner/sample-project#1 has waited sample waited","description":"Add a sample\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/pull"}]}]}
```

### long

![nudge (long) on discord](discord/nudge-long.svg)

```text
nudge to discord, sample nudge (long):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to discord, sample nudge (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-owner/sample-project#1 has waited sample waited","description":"Add a sample\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/pull"}]}]}
```

## rerun

### plain

![rerun (plain) on discord](discord/rerun-plain.svg)

```text
rerun to discord, sample rerun (plain):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to discord, sample rerun (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-owner/sample-project#1: sample check looks flaky","description":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/…
… cut here; `herald preview --destination discord --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on discord](discord/rerun-long.svg)

```text
rerun to discord, sample rerun (long):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to discord, sample rerun (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-owner/sample-project#1: sample check looks flaky","description":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/…
… cut here; `herald preview --destination discord --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on discord](discord/dequeued-plain.svg)

```text
dequeued to discord, sample dequeued (plain):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left\: sample reason\.
```

```text
dequeued to discord, sample dequeued (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-owner/sample-project#1 left the merge queue","description":"Add a sample left the merge queue at sample left\\: sample reason\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/pull"}]}]}
```

### long

![dequeued (long) on discord](discord/dequeued-long.svg)

```text
dequeued to discord, sample dequeued (long):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left\: sample reason\.
```

```text
dequeued to discord, sample dequeued (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"sample-owner/sample-project#1 left the merge queue","description":"Add a sample left the merge queue at sample left\\: sample reason\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"pull","url":"https://example.org/pull"}]}]}
```

## readiness

### plain

![readiness (plain) on discord](discord/readiness-plain.svg)

```text
readiness to discord, sample readiness (plain):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to discord, sample readiness (plain):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"queue is not ready","description":"1 still hold the release of queue back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"milestone","url":"https://example.org/milestone"}]}]}
```

### long

![readiness (long) on discord](discord/readiness-long.svg)

```text
readiness to discord, sample readiness (long):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to discord, sample readiness (long):
  post:
    POST [REDACTED:HERALD_DISCORD_WEBHOOK]?wait=true&with_components=true
    Content-Type: application/json; charset=utf-8
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    
    {"embeds":[{"title":"queue is not ready","description":"1 still hold the release of queue back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","color":14916134,"timestamp":"2026-10-31T12:00:00Z","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}],"allowed_mentions":{"parse":[]},"components":[{"type":1,"components":[{"type":2,"style":5,"label":"milestone","url":"https://example.org/milestone"}]}]}
```
