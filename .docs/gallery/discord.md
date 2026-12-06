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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project v1.2.0","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":9406663,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project v1.2.0-rc.1 · pre-release","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"","timestamp":"2026-10-31T12:00:00Z","title":"sample-project v1.2.0","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project sample package v1.2.0","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":9406663,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project sample package v1.2.0-rc.1 · pre-release","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination discord --kind package-version --sample pre-release --format wire` prints it all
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"","timestamp":"2026-10-31T12:00:00Z","title":"sample-project sample package v1.2.0","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## feed-entry

### plain

![feed-entry (plain) on discord](discord/feed-entry-plain.svg)

```text
feed-entry to discord, sample feed-entry (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
feed-entry to discord, sample feed-entry (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Read","style":5,"type":2,"url":"https://example.org/entry"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/entry#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![feed-entry (long) on discord](discord/feed-entry-long.svg)

```text
feed-entry to discord, sample feed-entry (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Read","style":5,"type":2,"url":"https://example.org/entry"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
… cut here; `herald preview --destination discord --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on discord](discord/message-plain.svg)

```text
message to discord, sample message (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
message to discord, sample message (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/release#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![message (long) on discord](discord/message-long.svg)

```text
message to discord, sample message (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"Release","style":5,"type":2,"url":"https://example.org/release"},{"label":"Changelog","style":5,"type":2,"url":"https://example.org/changelog"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
… cut here; `herald preview --destination discord --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on discord](discord/run-plain.svg)

```text
run to discord, sample run (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
run to discord, sample run (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"run","style":5,"type":2,"url":"https://example.org/run"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![run (long) on discord](discord/run-long.svg)

```text
run to discord, sample run (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"run","style":5,"type":2,"url":"https://example.org/run"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
… cut here; `herald preview --destination discord --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on discord](discord/run-no-body.svg)

```text
run to discord, sample run (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
run to discord, sample run (no-body):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"run","style":5,"type":2,"url":"https://example.org/run"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/run#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## alert

### plain

![alert (plain) on discord](discord/alert-plain.svg)

```text
alert to discord, sample alert (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity\: sample severity\.
```

```text
alert to discord, sample alert (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"alert","style":5,"type":2,"url":"https://example.org/alert"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Severity\\: sample severity\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![alert (long) on discord](discord/alert-long.svg)

```text
alert to discord, sample alert (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity\: sample severity\.
```

```text
alert to discord, sample alert (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"alert","style":5,"type":2,"url":"https://example.org/alert"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Severity\\: sample severity\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### no-body

![alert (no-body) on discord](discord/alert-no-body.svg)

```text
alert to discord, sample alert (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity\: sample severity\.
```

```text
alert to discord, sample alert (no-body):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"alert","style":5,"type":2,"url":"https://example.org/alert"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Severity\\: sample severity\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/alert#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## pull-request

### plain

![pull-request (plain) on discord](discord/pull-request-plain.svg)

```text
pull-request to discord, sample pull-request (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels\: sample labels
```

```text
pull-request to discord, sample pull-request (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- by sample author\n- sample head into sample base\n- labels\\: sample labels","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![pull-request (long) on discord](discord/pull-request-long.svg)

```text
pull-request to discord, sample pull-request (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels\: sample labels
```

```text
pull-request to discord, sample pull-request (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- by sample author\n- sample head into sample base\n- labels\\: sample labels","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### no-body

![pull-request (no-body) on discord](discord/pull-request-no-body.svg)

```text
pull-request to discord, sample pull-request (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels\: sample labels
```

```text
pull-request to discord, sample pull-request (no-body):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- by sample author\n- sample head into sample base\n- labels\\: sample labels","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## issue

### plain

![issue (plain) on discord](discord/issue-plain.svg)

```text
issue to discord, sample issue (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels\: sample labels
```

```text
issue to discord, sample issue (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"issue","style":5,"type":2,"url":"https://example.org/issue"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- by sample author\n- labels\\: sample labels","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![issue (long) on discord](discord/issue-long.svg)

```text
issue to discord, sample issue (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels\: sample labels
```

```text
issue to discord, sample issue (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"issue","style":5,"type":2,"url":"https://example.org/issue"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- by sample author\n- labels\\: sample labels","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### no-body

![issue (no-body) on discord](discord/issue-no-body.svg)

```text
issue to discord, sample issue (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels\: sample labels
```

```text
issue to discord, sample issue (no-body):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"issue","style":5,"type":2,"url":"https://example.org/issue"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- by sample author\n- labels\\: sample labels","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/issue#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## milestone

### plain

![milestone (plain) on discord](discord/milestone-plain.svg)

```text
milestone to discord, sample milestone (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
milestone to discord, sample milestone (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"milestone","style":5,"type":2,"url":"https://example.org/milestone"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### pre-release

![milestone (pre-release) on discord](discord/milestone-pre-release.svg)

```text
milestone to discord, sample milestone (pre-release):
  title: sample-project: Sample project 1.2.0
  part 1:
    ## Added
    
    - a sample change
```

```text
milestone to discord, sample milestone (pre-release):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"milestone","style":5,"type":2,"url":"https://example.org/milestone"}],"type":1}],"content":"","embeds":[{"color":9406663,"description":"## Added\n\n- a sample change","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![milestone (long) on discord](discord/milestone-long.svg)

```text
milestone to discord, sample milestone (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"milestone","style":5,"type":2,"url":"https://example.org/milestone"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
… cut here; `herald preview --destination discord --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on discord](discord/milestone-no-body.svg)

```text
milestone to discord, sample milestone (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
milestone to discord, sample milestone (no-body):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"milestone","style":5,"type":2,"url":"https://example.org/milestone"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## deployment

### plain

![deployment (plain) on discord](discord/deployment-plain.svg)

```text
deployment to discord, sample deployment (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    ## Added
    
    - a sample change
    - commit sample commit
    - by sample creator
```

```text
deployment to discord, sample deployment (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"environment","style":5,"type":2,"url":"https://example.org/environment"},{"label":"log","style":5,"type":2,"url":"https://example.org/log"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"## Added\n\n- a sample change\n- commit sample commit\n- by sample creator","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.…
… cut here; `herald preview --destination discord --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on discord](discord/deployment-long.svg)

```text
deployment to discord, sample deployment (long):
  title: sample-project: Sample project 1.2.0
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"environment","style":5,"type":2,"url":"https://example.org/environment"},{"label":"log","style":5,"type":2,"url":"https://example.org/log"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 1:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 2:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 3:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 4:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 5:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[]},"content":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n-…
  chunk 6:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&thread_id=0
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
… cut here; `herald preview --destination discord --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on discord](discord/deployment-no-body.svg)

```text
deployment to discord, sample deployment (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - commit sample commit
    - by sample creator
```

```text
deployment to discord, sample deployment (no-body):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"environment","style":5,"type":2,"url":"https://example.org/environment"},{"label":"log","style":5,"type":2,"url":"https://example.org/log"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"- commit sample commit\n- by sample creator","timestamp":"2026-10-31T12:00:00Z","title":"sample-project: Sample project 1.2.0","url":"https://example.org/environment#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]…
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
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"content":"","embeds":[{"color":14916134,"description":"**release\\: not ready**\n\n- sample\\-owner\\/sample\\-project\\#​1 (<https://github.com/sample-owner/sample-project/pull/1>) failed\\: sample\\-check and 1 more\n- base branch main of sample\\-owner\\/sample\\-project failed\\: sample\\-check\n- \\(private\\)\n- and 1 more\n\n**waiting\\-on\\-review**\n\n- sample\\-owner\\/sample\\-project\\#​1 (<https://github.com/sample-owner/sample-project/pull/1>) Add a sample\\: review\\-requested\\, 15d\\, stale\n\n**bumps**\n\n- sample\\-package to …
… cut here; `herald preview --destination discord --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on discord](discord/nudge-plain.svg)

```text
nudge to discord, sample nudge (plain):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1\.2\.0\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to discord, sample nudge (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Sample project 1\\.2\\.0\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample repository#1 has waited sample waited","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![nudge (long) on discord](discord/nudge-long.svg)

```text
nudge to discord, sample nudge (long):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1\.2\.0\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to discord, sample nudge (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Sample project 1\\.2\\.0\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample repository#1 has waited sample waited","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## rerun

### plain

![rerun (plain) on discord](discord/rerun-plain.svg)

```text
rerun to discord, sample rerun (plain):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to discord, sample rerun (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"},{"label":"run","style":5,"type":2,"url":"https://example.org/run"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample repository#1: sample check looks flaky","url":"https://example.org/pull#herald-…
… cut here; `herald preview --destination discord --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on discord](discord/rerun-long.svg)

```text
rerun to discord, sample rerun (long):
  title: sample repository#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to discord, sample rerun (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"},{"label":"run","style":5,"type":2,"url":"https://example.org/run"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample repository#1: sample check looks flaky","url":"https://example.org/pull#herald-…
… cut here; `herald preview --destination discord --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on discord](discord/dequeued-plain.svg)

```text
dequeued to discord, sample dequeued (plain):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1\.2\.0 left the merge queue at sample left\: sample reason\.
```

```text
dequeued to discord, sample dequeued (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Sample project 1\\.2\\.0 left the merge queue at sample left\\: sample reason\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample repository#1 left the merge queue","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![dequeued (long) on discord](discord/dequeued-long.svg)

```text
dequeued to discord, sample dequeued (long):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1\.2\.0 left the merge queue at sample left\: sample reason\.
```

```text
dequeued to discord, sample dequeued (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"pull","style":5,"type":2,"url":"https://example.org/pull"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"Sample project 1\\.2\\.0 left the merge queue at sample left\\: sample reason\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample repository#1 left the merge queue","url":"https://example.org/pull#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

## readiness

### plain

![readiness (plain) on discord](discord/readiness-plain.svg)

```text
readiness to discord, sample readiness (plain):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to discord, sample readiness (plain):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"milestone","style":5,"type":2,"url":"https://example.org/milestone"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"1 still hold the release of sample view back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample view is not ready","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```

### long

![readiness (long) on discord](discord/readiness-long.svg)

```text
readiness to discord, sample readiness (long):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to discord, sample readiness (long):
  post:
    POST «secret:HERALD_DISCORD_WEBHOOK»?wait=true&with_components=true
    User-Agent: DiscordBot (https://github.com/nightworksio/herald, «version»)
    Content-Type: application/json
    
    {"allowed_mentions":{"parse":[],"roles":[]},"components":[{"components":[{"label":"milestone","style":5,"type":2,"url":"https://example.org/milestone"}],"type":1}],"content":"","embeds":[{"color":14916134,"description":"1 still hold the release of sample view back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","timestamp":"2026-10-31T12:00:00Z","title":"sample view is not ready","url":"https://example.org/milestone#herald-0000000000000000000000000000000000000000000000000000000000000000.0000000000000000000000000000000000000000000000000000000000000000"}]}
```
