# teams

## release

### plain

![release (plain) on teams](teams/release-plain.svg)

```text
release to teams, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
release to teams, sample release (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project v1\\.2\\.0","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"**Added**\n\n- a sample change","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://example.org/changelog"}]}}]}
```

### pre-release

![release (pre-release) on teams](teams/release-pre-release.svg)

```text
release to teams, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    **Added**
    
    - a sample change
```

```text
release to teams, sample release (pre-release):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project v1\\.2\\.0\\-rc\\.1 · pre\\-release","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"**Added**\n\n- a sample change","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://example.org/…
… cut here; `herald preview --destination teams --kind release --sample pre-release --format wire` prints it all
```

### long

![release (long) on teams](teams/release-long.svg)

```text
release to teams, sample release (long):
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
… cut here; `herald preview --destination teams --kind release --sample long` prints it all
```

```text
release to teams, sample release (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project v1\\.2\\.0","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on teams](teams/release-no-body.svg)

```text
release to teams, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to teams, sample release (no-body):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project v1\\.2\\.0","size":"Large","weight":"Bolder","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://example.org/changelog"}]}}]}
```

## package-version

### plain

![package-version (plain) on teams](teams/package-version-plain.svg)

```text
package-version to teams, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    **Added**
    
    - a sample change
```

```text
package-version to teams, sample package-version (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project sample package v1\\.2\\.0","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"**Added**\n\n- a sample change","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://example.org/changelog"}]}…
… cut here; `herald preview --destination teams --kind package-version --sample plain --format wire` prints it all
```

### pre-release

![package-version (pre-release) on teams](teams/package-version-pre-release.svg)

```text
package-version to teams, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    **Added**
    
    - a sample change
```

```text
package-version to teams, sample package-version (pre-release):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project sample package v1\\.2\\.0\\-rc\\.1 · pre\\-release","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"**Added**\n\n- a sample change","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://…
… cut here; `herald preview --destination teams --kind package-version --sample pre-release --format wire` prints it all
```

### long

![package-version (long) on teams](teams/package-version-long.svg)

```text
package-version to teams, sample package-version (long):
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
… cut here; `herald preview --destination teams --kind package-version --sample long` prints it all
```

```text
package-version to teams, sample package-version (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project sample package v1\\.2\\.0","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on teams](teams/package-version-no-body.svg)

```text
package-version to teams, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to teams, sample package-version (no-body):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project sample package v1\\.2\\.0","size":"Large","weight":"Bolder","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://example.org/changelog"}]}}]}
```

## feed-entry

### plain

![feed-entry (plain) on teams](teams/feed-entry-plain.svg)

```text
feed-entry to teams, sample feed-entry (plain):
  title: sample-project: A sample entry
  part 1:
    The sample entry\'s text\.
```

```text
feed-entry to teams, sample feed-entry (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: A sample entry","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"The sample entry\\'s text\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Read","url":"https://example.org/entry"}]}}]}
```

### long

![feed-entry (long) on teams](teams/feed-entry-long.svg)

```text
feed-entry to teams, sample feed-entry (long):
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
… cut here; `herald preview --destination teams --kind feed-entry --sample long` prints it all
```

```text
feed-entry to teams, sample feed-entry (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: A sample entry","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- …
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on teams](teams/message-plain.svg)

```text
message to teams, sample message (plain):
  title: sample-project: A sample message
  part 1:
    What the sample app says\.
```

```text
message to teams, sample message (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: A sample message","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"What the sample app says\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"Release","url":"https://example.org/release"},{"type":"Action.OpenUrl","title":"Changelog","url":"https://example.org/changelog"}]}}]}
```

### long

![message (long) on teams](teams/message-long.svg)

```text
message to teams, sample message (long):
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
… cut here; `herald preview --destination teams --kind message --sample long` prints it all
```

```text
message to teams, sample message (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: A sample message","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\…
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on teams](teams/run-plain.svg)

```text
run to teams, sample run (plain):
  title: sample-project: CI failed on main
  part 1:
    Add a sample
```

```text
run to teams, sample run (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: CI failed on main","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Add a sample","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"run","url":"https://example.org/run"}]}}]}
```

### long

![run (long) on teams](teams/run-long.svg)

```text
run to teams, sample run (long):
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
… cut here; `herald preview --destination teams --kind run --sample long` prints it all
```

```text
run to teams, sample run (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: CI failed on main","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\…
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on teams](teams/run-no-body.svg)

```text
run to teams, sample run (no-body):
  title: sample-project: CI failed on main
  part 1:
```

```text
run to teams, sample run (no-body):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: CI failed on main","size":"Large","weight":"Bolder","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"run","url":"https://example.org/run"}]}}]}
```

## alert

### plain

![alert (plain) on teams](teams/alert-plain.svg)

```text
alert to teams, sample alert (plain):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity\: high\.
```

```text
alert to teams, sample alert (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Code scanning alert \\#​1 opened\\: A sample finding","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Severity\\: high\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"alert","url":"https://example.org/alert"}]}}]}
```

### long

![alert (long) on teams](teams/alert-long.svg)

```text
alert to teams, sample alert (long):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity\: high\.
```

```text
alert to teams, sample alert (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Code scanning alert \\#​1 opened\\: A sample finding","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Severity\\: high\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"alert","url":"https://example.org/alert"}]}}]}
```

## pull-request

### plain

![pull-request (plain) on teams](teams/pull-request-plain.svg)

```text
pull-request to teams, sample pull-request (plain):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample\-author
    - add\-a\-sample into main
    - labels\: enhancement
```

```text
pull-request to teams, sample pull-request (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Pull request \\#​1 merged\\: Add a sample","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- by sample\\-author\n- add\\-a\\-sample into main\n- labels\\: enhancement","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"pull","url":"https://example.org/pull"}]}}]}
```

### long

![pull-request (long) on teams](teams/pull-request-long.svg)

```text
pull-request to teams, sample pull-request (long):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample\-author
    - add\-a\-sample into main
    - labels\: enhancement
```

```text
pull-request to teams, sample pull-request (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Pull request \\#​1 merged\\: Add a sample","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- by sample\\-author\n- add\\-a\\-sample into main\n- labels\\: enhancement","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"pull","url":"https://example.org/pull"}]}}]}
```

## issue

### plain

![issue (plain) on teams](teams/issue-plain.svg)

```text
issue to teams, sample issue (plain):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample\-author
    - labels\: bug
```

```text
issue to teams, sample issue (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Issue \\#​3 closed\\: A sample issue","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- by sample\\-author\n- labels\\: bug","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"issue","url":"https://example.org/issue"}]}}]}
```

### long

![issue (long) on teams](teams/issue-long.svg)

```text
issue to teams, sample issue (long):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample\-author
    - labels\: bug
```

```text
issue to teams, sample issue (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Issue \\#​3 closed\\: A sample issue","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- by sample\\-author\n- labels\\: bug","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"issue","url":"https://example.org/issue"}]}}]}
```

## milestone

### plain

![milestone (plain) on teams](teams/milestone-plain.svg)

```text
milestone to teams, sample milestone (plain):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone\'s description\.
```

```text
milestone to teams, sample milestone (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Milestone v1\\.2\\.0 closed\\: 3 of 3 closed\\, due 2026\\-12\\-01","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"The sample milestone\\'s description\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"milestone","url":"https://example.org/milestone"}]}}]}
```

### pre-release

![milestone (pre-release) on teams](teams/milestone-pre-release.svg)

```text
milestone to teams, sample milestone (pre-release):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone\'s description\.
```

```text
milestone to teams, sample milestone (pre-release):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Milestone v1\\.2\\.0 closed\\: 3 of 3 closed\\, due 2026\\-12\\-01","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"The sample milestone\\'s description\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"milestone","url":"https://example.org/milestone"}]}}]}
```

### long

![milestone (long) on teams](teams/milestone-long.svg)

```text
milestone to teams, sample milestone (long):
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
… cut here; `herald preview --destination teams --kind milestone --sample long` prints it all
```

```text
milestone to teams, sample milestone (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Milestone v1\\.2\\.0 closed\\: 3 of 3 closed\\, due 2026\\-12\\-01","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on teams](teams/milestone-no-body.svg)

```text
milestone to teams, sample milestone (no-body):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
```

```text
milestone to teams, sample milestone (no-body):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Milestone v1\\.2\\.0 closed\\: 3 of 3 closed\\, due 2026\\-12\\-01","size":"Large","weight":"Bolder","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"milestone","url":"https://example.org/milestone"}]}}]}
```

## deployment

### plain

![deployment (plain) on teams](teams/deployment-plain.svg)

```text
deployment to teams, sample deployment (plain):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    Deployment finished successfully\.
    
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample\-author
```

```text
deployment to teams, sample deployment (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Deployment of v1\\.2\\.0 to production succeeded","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Deployment finished successfully\\.\n\n- commit 0123456789abcdef0123456789abcdef01234567\n- by sample\\-author","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"environment","url":"…
… cut here; `herald preview --destination teams --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on teams](teams/deployment-long.svg)

```text
deployment to teams, sample deployment (long):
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
… cut here; `herald preview --destination teams --kind deployment --sample long` prints it all
```

```text
deployment to teams, sample deployment (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Deployment of v1\\.2\\.0 to production succeeded","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a …
  chunk 1:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 2:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 3:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
  chunk 4:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample change\n- a sample …
… cut here; `herald preview --destination teams --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on teams](teams/deployment-no-body.svg)

```text
deployment to teams, sample deployment (no-body):
  title: sample-project: Deployment of v1.2.0 to production succeeded
  part 1:
    - commit 0123456789abcdef0123456789abcdef01234567
    - by sample\-author
```

```text
deployment to teams, sample deployment (no-body):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-project\\: Deployment of v1\\.2\\.0 to production succeeded","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"- commit 0123456789abcdef0123456789abcdef01234567\n- by sample\\-author","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"environment","url":"https://example.org/environment"},{"type":"…
… cut here; `herald preview --destination teams --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on teams](teams/report-daily.svg)

```text
report to teams, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    **release\: not ready**
    
    - sample\-owner\/sample\-project\#​1 ([https://github.com/sample-owner/sample-project/pull/1](https://github.com/sample-owner/sample-project/pull/1)) failed\: sample\-check and 1 more
    - base branch main of sample\-owner\/sample\-project failed\: sample\-check
    - \(private\)
    - and 1 more
    
    **waiting\-on\-review**
    
    - sample\-owner\/sample\-project\#​1 ([https://github.com/sample-owner/sample-project/pull/1](https://github.com/sample-owner/sample-project/pull/1)) Add a sample\: review\-requested\, 15d\, stale
    
    **bumps**
    
    - sample\-package to 1\.1\.0\: 1 open\, 1 green\, 0 failing
    **load**
    - team sample\-team\: 1 requested\, 1 reviewed
    - sample\-area \(paths\)\: 1 requested\, 1 reviewed
    - other\: 1 requested\, 1 reviewed
    **advisories**\: 1 open
    - sample\-owner\/sample\-project ([https://github.com/sample-owner/sample-project/security/dependabot/1](https://github.com/sample-owner/sample-project/security/dependabot/1)) dependency\-scanning high\: A sample advisory\, open\, 0m old
```

```text
report to teams, report daily (sample view):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"queue\\: 2 open pull requests\\, 2 stale","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"**release\\: not ready**\n\n- sample\\-owner\\/sample\\-project\\#​1 ([https://github.com/sample-owner/sample-project/pull/1](https://github.com/sample-owner/sample-project/pull/1)) failed\\: sample\\-check and 1 more\n- …
… cut here; `herald preview --destination teams --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on teams](teams/nudge-plain.svg)

```text
nudge to teams, sample nudge (plain):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to teams, sample nudge (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-owner\\/sample\\-project\\#​1 has waited sample waited","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Add a sample\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"pull","url":"https://example.org/pull"}]}}]}
```

### long

![nudge (long) on teams](teams/nudge-long.svg)

```text
nudge to teams, sample nudge (long):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample\: sample turn \(sample reason\)\, waiting on sample waiting\_on\.
```

```text
nudge to teams, sample nudge (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-owner\\/sample\\-project\\#​1 has waited sample waited","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Add a sample\\: sample turn \\(sample reason\\)\\, waiting on sample waiting\\_on\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"pull","url":"https://example.org/pull"}]}}]}
```

## rerun

### plain

![rerun (plain) on teams](teams/rerun-plain.svg)

```text
rerun to teams, sample rerun (plain):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to teams, sample rerun (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-owner\\/sample\\-project\\#​1\\: sample check looks flaky","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","…
… cut here; `herald preview --destination teams --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on teams](teams/rerun-long.svg)

```text
rerun to teams, sample rerun (long):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times\; it fails on sample head\. A re\-run of run sample run\_id would call sample call\.
```

```text
rerun to teams, sample rerun (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-owner\\/sample\\-project\\#​1\\: sample check looks flaky","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"sample check failed then passed on one head 1 times\\; it fails on sample head\\. A re\\-run of run sample run\\_id would call sample call\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","…
… cut here; `herald preview --destination teams --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on teams](teams/dequeued-plain.svg)

```text
dequeued to teams, sample dequeued (plain):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left\: sample reason\.
```

```text
dequeued to teams, sample dequeued (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-owner\\/sample\\-project\\#​1 left the merge queue","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Add a sample left the merge queue at sample left\\: sample reason\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"pull","url":"https://example.org/pull"}]}}]}
```

### long

![dequeued (long) on teams](teams/dequeued-long.svg)

```text
dequeued to teams, sample dequeued (long):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left\: sample reason\.
```

```text
dequeued to teams, sample dequeued (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"sample\\-owner\\/sample\\-project\\#​1 left the merge queue","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"Add a sample left the merge queue at sample left\\: sample reason\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"pull","url":"https://example.org/pull"}]}}]}
```

## readiness

### plain

![readiness (plain) on teams](teams/readiness-plain.svg)

```text
readiness to teams, sample readiness (plain):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to teams, sample readiness (plain):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"queue is not ready","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"1 still hold the release of queue back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"milestone","url":"https://example.org/milestone"}]}}]}
```

### long

![readiness (long) on teams](teams/readiness-long.svg)

```text
readiness to teams, sample readiness (long):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back\; sample milestone\_title is due in 1 days\, on sample due\.
```

```text
readiness to teams, sample readiness (long):
  post:
    POST [REDACTED:HERALD_TEAMS_WEBHOOK]
    Content-Type: application/json; charset=utf-8
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    
    {"type":"message","attachments":[{"contentType":"application/vnd.microsoft.card.adaptive","contentUrl":null,"content":{"$schema":"http://adaptivecards.io/schemas/adaptive-card.json","type":"AdaptiveCard","version":"1.0","body":[{"type":"TextBlock","text":"queue is not ready","size":"Large","weight":"Bolder","wrap":true},{"type":"TextBlock","text":"1 still hold the release of queue back\\; sample milestone\\_title is due in 1 days\\, on sample due\\.","wrap":true}],"actions":[{"type":"Action.OpenUrl","title":"milestone","url":"https://example.org/milestone"}]}}]}
```
