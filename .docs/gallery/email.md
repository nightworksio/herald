# email

## release

### plain

![release (plain) on email](email/release-plain.svg)

```text
release to email, sample release (plain):
  title: sample-project v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
release to email, sample release (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=a85c43584fbeef299aa7c97ae0ffb55850bdd3f062ba17efd4615e9f184035b0
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample plain --format wire` prints it all
```

### pre-release

![release (pre-release) on email](email/release-pre-release.svg)

```text
release to email, sample release (pre-release):
  title: sample-project v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
release to email, sample release (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=9f306227276abe7f0b346deabca17f2572a7d08fc5e1e41d6e7ebe9286957721
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample pre-release --format wire` prints it all
```

### long

![release (long) on email](email/release-long.svg)

```text
release to email, sample release (long):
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
… cut here; `herald preview --destination email --kind release --sample long` prints it all
```

```text
release to email, sample release (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=09c9e48c1efe785d3b9f00211e3813f0953d89c677323ce75b7f38a8956a9f13
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=de89bec9b3cdfdb6f9ea12ba900929352dc3f1e02b6b9d7a4a82358689566239
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3QgdjEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjFAZXhhbXBsZS5vcmc+…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=293dc6518b9f004c4d84f4f67dd31577b496461807731e53886c725e80871a49
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3QgdjEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjJAZXhhbXBsZS5vcmc+…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=259b6f61feb0bc94168f00aa74b9d24f11b77c06fac6c1dfec189dcd3a92882f
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3QgdjEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjNAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind release --sample long --format wire` prints it all
```

### no-body

![release (no-body) on email](email/release-no-body.svg)

```text
release to email, sample release (no-body):
  title: sample-project v1.2.0
  part 1:
```

```text
release to email, sample release (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=8156192dd1f81f45e2b3a2a05312e80040833e9a56ce3ec87804167210489ee5
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind release --sample no-body --format wire` prints it all
```

## package-version

### plain

![package-version (plain) on email](email/package-version-plain.svg)

```text
package-version to email, sample package-version (plain):
  title: sample-project sample package v1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
package-version to email, sample package-version (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=11c5cd6f4a8d35df16b76f7446e6b26e059ab2c8242d1fb2e9ff0aac7bbf1757
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind package-version --sample plain --format wire` prints it all
```

### pre-release

![package-version (pre-release) on email](email/package-version-pre-release.svg)

```text
package-version to email, sample package-version (pre-release):
  title: sample-project sample package v1.2.0-rc.1 · pre-release
  part 1:
    Added
    
    - a sample change
```

```text
package-version to email, sample package-version (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=279f34ef4b43f29da7fca1e6d9bc884ddb7a08f817336607abfcfbc5d590ff67
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogPT9VVEYtOD9RP3NhbXBsZS1wcm9qZWN0X3NhbXBsZV9wYWNrYWdlX3YxPTJFMj0yRTAtcmM9MkUxXz1DMj1CN18/PQ0KID0/VVRGLTg/…
… cut here; `herald preview --destination email --kind package-version --sample pre-release --format wire` prints it all
```

### long

![package-version (long) on email](email/package-version-long.svg)

```text
package-version to email, sample package-version (long):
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
… cut here; `herald preview --destination email --kind package-version --sample long` prints it all
```

```text
package-version to email, sample package-version (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=e54d03304e8b2d66f941c56dcb9cfe00c1a478e59b554a027881c69444c547ba
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=58437626eb71238a5723ac8ced1f693feb5ca397048b38d73deed1475398d075
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Qgc2FtcGxlIHBhY2thZ2UgdjEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjFAZXhhbXBsZS5vcmc+…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=64d3945feb50f1103a3210bb9a80d7256a0a6b589effd6646e0c08301fad7fbd
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Qgc2FtcGxlIHBhY2thZ2UgdjEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjJAZXhhbXBsZS5vcmc+…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=7c1aa23d8ecdec7c8a336db7cd6213520249b1a40f510cdce06b1a2329148898
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Qgc2FtcGxlIHBhY2thZ2UgdjEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjNAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind package-version --sample long --format wire` prints it all
```

### no-body

![package-version (no-body) on email](email/package-version-no-body.svg)

```text
package-version to email, sample package-version (no-body):
  title: sample-project sample package v1.2.0
  part 1:
```

```text
package-version to email, sample package-version (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=aabcbed8a5a66b0988d2c73cd368115bb6fbee706a9a359037ee14d0b38d03e1
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind package-version --sample no-body --format wire` prints it all
```

## feed-entry

### plain

![feed-entry (plain) on email](email/feed-entry-plain.svg)

```text
feed-entry to email, sample feed-entry (plain):
  title: sample-project: A sample entry
  part 1:
    The sample entry's text.
```

```text
feed-entry to email, sample feed-entry (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=bc251c6b4a5e97ef655b5927d9b3e5b2b872360f939f5e055e4d18a1c6141721
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind feed-entry --sample plain --format wire` prints it all
```

### long

![feed-entry (long) on email](email/feed-entry-long.svg)

```text
feed-entry to email, sample feed-entry (long):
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
… cut here; `herald preview --destination email --kind feed-entry --sample long` prints it all
```

```text
feed-entry to email, sample feed-entry (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=ecc6712b6f1add8bb72434cf7206e21445ab143f10e0110fbc13e68a138d8290
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=0127988810223d34d4e31b7edfbac7879878122f30f2720d8c6f2291cb4c9373
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIGVudHJ5DQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjFAZXhhbXBsZS5vcmc+…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=7098f2d9036c5d5be8dc965fc02085fc31e56fefd9af1590bf9e5dc154b7d55f
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIGVudHJ5DQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjJAZXhhbXBsZS5vcmc+…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=40a834c1691080a4787f39a52bdafe31c074d9c5e378d0436141596113bbe505
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIGVudHJ5DQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjNAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on email](email/message-plain.svg)

```text
message to email, sample message (plain):
  title: sample-project: A sample message
  part 1:
    What the sample app says.
```

```text
message to email, sample message (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=fda1209e0ab3c3319820b82b3cb5a35f070e23c021f3ecd87266835269c82a0c
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIG1lc3NhZ2UNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind message --sample plain --format wire` prints it all
```

### long

![message (long) on email](email/message-long.svg)

```text
message to email, sample message (long):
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
… cut here; `herald preview --destination email --kind message --sample long` prints it all
```

```text
message to email, sample message (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=54335b5f5fc1e1f969da685be84c950f4e08137e3a2c60743865124b20c22d09
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IEEgc2FtcGxlIG1lc3NhZ2UNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=e9b08bce9383bbe5932e5e1edf257b24f83bcbae6eefebf1a28e544a1d823fec
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=c680176e8e14d857faa8661685088672354dd22d3f18b3562f1323904e9c9f3f
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=0876392f3923ce78b33f6bc35dae639c38f2102d2ec8c85311b1289d788052c2
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on email](email/run-plain.svg)

```text
run to email, sample run (plain):
  title: sample-project: CI failed on main
  part 1:
    Add a sample
```

```text
run to email, sample run (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=76b9191444d52e45663d8ffe1df68a1c4121b737c3294a332519fc06c44469bb
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample plain --format wire` prints it all
```

### long

![run (long) on email](email/run-long.svg)

```text
run to email, sample run (long):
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
… cut here; `herald preview --destination email --kind run --sample long` prints it all
```

```text
run to email, sample run (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=df45ff9e8ee3fc61a4b0b5ffafaf0554788d8542eec5fb89f34fa720ffbde56e
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=66425e04c23a1caf856ace267425528263cb82c8028c5a052d6f89ded5852c0e
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IENJIGZhaWxlZCBvbiBtYWluDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjFAZXhhbXBsZS5vcmc+…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=d3fcee8ac4911b991547975ca5b514ded5bb20c3cf3f5f645bff7fe9d8d33820
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IENJIGZhaWxlZCBvbiBtYWluDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjJAZXhhbXBsZS5vcmc+…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=0d07519fb7a1cf6baca427235a803e9e254cc3c0ba004c4e1b4df1d9fd5408d4
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IENJIGZhaWxlZCBvbiBtYWluDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjNAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on email](email/run-no-body.svg)

```text
run to email, sample run (no-body):
  title: sample-project: CI failed on main
  part 1:
```

```text
run to email, sample run (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=c04899545192fa2f27015b35c790d8f9c6c3ba4019b591f58e1d5de16f50f07a
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample no-body --format wire` prints it all
```

## alert

### plain

![alert (plain) on email](email/alert-plain.svg)

```text
alert to email, sample alert (plain):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to email, sample alert (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=e642db40e7e58fca34c4fd09a10e36e1709466abf61b07961c2c2dc768e03e32
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample plain --format wire` prints it all
```

### long

![alert (long) on email](email/alert-long.svg)

```text
alert to email, sample alert (long):
  title: sample-project: Code scanning alert #1 opened: A sample finding
  part 1:
    Severity: high.
```

```text
alert to email, sample alert (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=e642db40e7e58fca34c4fd09a10e36e1709466abf61b07961c2c2dc768e03e32
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample long --format wire` prints it all
```

## pull-request

### plain

![pull-request (plain) on email](email/pull-request-plain.svg)

```text
pull-request to email, sample pull-request (plain):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample-author
    - add-a-sample into main
    - labels: enhancement
```

```text
pull-request to email, sample pull-request (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=1ca85f124fe3ab57244247e0da549664ced254df4a156dc0f99e0658761a685c
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample plain --format wire` prints it all
```

### long

![pull-request (long) on email](email/pull-request-long.svg)

```text
pull-request to email, sample pull-request (long):
  title: sample-project: Pull request #1 merged: Add a sample
  part 1:
    - by sample-author
    - add-a-sample into main
    - labels: enhancement
```

```text
pull-request to email, sample pull-request (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=1ca85f124fe3ab57244247e0da549664ced254df4a156dc0f99e0658761a685c
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample long --format wire` prints it all
```

## issue

### plain

![issue (plain) on email](email/issue-plain.svg)

```text
issue to email, sample issue (plain):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample-author
    - labels: bug
```

```text
issue to email, sample issue (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5153c2ed703966939841119c6c277cfc7b72eda062ded1a595e267f757b3f07e
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IElzc3VlICMzIGNsb3NlZDogQSBzYW1wbGUgaXNzdWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind issue --sample plain --format wire` prints it all
```

### long

![issue (long) on email](email/issue-long.svg)

```text
issue to email, sample issue (long):
  title: sample-project: Issue #3 closed: A sample issue
  part 1:
    - by sample-author
    - labels: bug
```

```text
issue to email, sample issue (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5153c2ed703966939841119c6c277cfc7b72eda062ded1a595e267f757b3f07e
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IElzc3VlICMzIGNsb3NlZDogQSBzYW1wbGUgaXNzdWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind issue --sample long --format wire` prints it all
```

## milestone

### plain

![milestone (plain) on email](email/milestone-plain.svg)

```text
milestone to email, sample milestone (plain):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to email, sample milestone (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=868db6837218a684314cd48bac6a72fc4f533e0ba5b68a8796cbd5799eac76a7
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample plain --format wire` prints it all
```

### pre-release

![milestone (pre-release) on email](email/milestone-pre-release.svg)

```text
milestone to email, sample milestone (pre-release):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
    The sample milestone's description.
```

```text
milestone to email, sample milestone (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=868db6837218a684314cd48bac6a72fc4f533e0ba5b68a8796cbd5799eac76a7
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample pre-release --format wire` prints it all
```

### long

![milestone (long) on email](email/milestone-long.svg)

```text
milestone to email, sample milestone (long):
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
… cut here; `herald preview --destination email --kind milestone --sample long` prints it all
```

```text
milestone to email, sample milestone (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=82f2fdf8939319700d228a580c4c6ba9fd734bdd31d5caf42915d6519a2a7215
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=06b3275a2fecbe908ae283d5d1573741c94862ff67ef74213353217125495ad4
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IE1pbGVzdG9uZSB2MS4yLjAgY2xvc2VkOiAzIG9mIDMgY2xvc2VkLCBkdWUNCiAyMDI2LTEyLTAxDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjFAZXhhbXBsZS5vcmc+…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=0d742343cf9be93fce1aa50fae01b87e11eb6ee1af881175aa1cafb2c7b104a2
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IE1pbGVzdG9uZSB2MS4yLjAgY2xvc2VkOiAzIG9mIDMgY2xvc2VkLCBkdWUNCiAyMDI2LTEyLTAxDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjJAZXhhbXBsZS5vcmc+…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=261a38c85458f7639ad68f5e29fc6cd1294ad31368bba33834a7165f966525d7
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IE1pbGVzdG9uZSB2MS4yLjAgY2xvc2VkOiAzIG9mIDMgY2xvc2VkLCBkdWUNCiAyMDI2LTEyLTAxDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjNAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on email](email/milestone-no-body.svg)

```text
milestone to email, sample milestone (no-body):
  title: sample-project: Milestone v1.2.0 closed: 3 of 3 closed, due 2026-12-01
  part 1:
```

```text
milestone to email, sample milestone (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5ecf4c013417506a6777c9e1ed5bf287fc2a32436f5880a9d916fe87b14d8ac9
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample no-body --format wire` prints it all
```

## deployment

### plain

![deployment (plain) on email](email/deployment-plain.svg)

```text
deployment to email, sample deployment (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
    - commit sample commit
    - by sample creator
```

```text
deployment to email, sample deployment (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=cf7c033269ac8e3aebc13df29561af1e9707a2b9cad66501f8e4f68da8513543
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind deployment --sample plain --format wire` prints it all
```

### long

![deployment (long) on email](email/deployment-long.svg)

```text
deployment to email, sample deployment (long):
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
… cut here; `herald preview --destination email --kind deployment --sample long` prints it all
```

```text
deployment to email, sample deployment (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=1bb3cfb60c7e9313692dec34918090bdf50f72e418eeefa1677096429617fec1
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
  chunk 1:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=d42fe4ae3bbc0d671ba3cafb25ad93d503b9ca1c3b0369e1fac1957a1b5a063a
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IFNhbXBsZSBwcm9qZWN0IDEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjFAZXhhbXBsZS5vcmc+…
  chunk 2:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=99d857e1e10c9447080f7d3d1fd12bc1f3aa32b7ec7e0910d27bf0aea4d4cbdb
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IFNhbXBsZSBwcm9qZWN0IDEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjJAZXhhbXBsZS5vcmc+…
  chunk 3:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=b9e7095000d7c94c58be2f7bd0b3cb448f64ae50d37f39b5a58229cd38b0729f
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLXByb2plY3Q6IFNhbXBsZSBwcm9qZWN0IDEuMi4wDQpNZXNzYWdlLUlEOg0KIDwwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwLjNAZXhhbXBsZS5vcmc+…
  chunk 4:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=91e5a9764e4c5d42c8084c8d17eb11d6f5956f88d37abb7577c1e8c8d18ddfb3
    
… cut here; `herald preview --destination email --kind deployment --sample long --format wire` prints it all
```

### no-body

![deployment (no-body) on email](email/deployment-no-body.svg)

```text
deployment to email, sample deployment (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - commit sample commit
    - by sample creator
```

```text
deployment to email, sample deployment (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=740d6cd43f31c9a8948c606ab9afeb921a196ed7d8d04a9c94419b31033288da
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind deployment --sample no-body --format wire` prints it all
```

## report

### daily

![report (daily) on email](email/report-daily.svg)

```text
report to email, report daily (sample view):
  title: queue: 2 open pull requests, 2 stale
  part 1:
    release: not ready
    
    - sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) failed: sample-check and 1 more
    - base branch main of sample-owner/sample-project failed: sample-check
    - (private)
    - and 1 more
    
    waiting-on-review
    
    - sample-owner/sample-project#​1 (https://github.com/sample-owner/sample-project/pull/1) Add a sample: review-requested, 15d, stale
    
    bumps
    
    - sample-package to 1.1.0: 1 open, 1 green, 0 failing
    load
    - team sample-team: 1 requested, 1 reviewed
    - sample-area (paths): 1 requested, 1 reviewed
    - other: 1 requested, 1 reviewed
    advisories: 1 open
    - sample-owner/sample-project (https://github.com/sample-owner/sample-project/security/dependabot/1) dependency-scanning high: A sample advisory, open, 0m old
```

```text
report to email, report daily (sample view):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=929662d6dec74273473bc384e2b45a199bdc4114f6c2113843670026c61294e6
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --report daily --format wire` prints it all
```

## nudge

### plain

![nudge (plain) on email](email/nudge-plain.svg)

```text
nudge to email, sample nudge (plain):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to email, sample nudge (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=067abd4dd352f8c60d225cd2cba644ade9da38422a2fe120c9736dc9396e5d05
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind nudge --sample plain --format wire` prints it all
```

### long

![nudge (long) on email](email/nudge-long.svg)

```text
nudge to email, sample nudge (long):
  title: sample-owner/sample-project#1 has waited sample waited
  part 1:
    Add a sample: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to email, sample nudge (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=067abd4dd352f8c60d225cd2cba644ade9da38422a2fe120c9736dc9396e5d05
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind nudge --sample long --format wire` prints it all
```

## rerun

### plain

![rerun (plain) on email](email/rerun-plain.svg)

```text
rerun to email, sample rerun (plain):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to email, sample rerun (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=12284a04e5a8a65578bd46b36e58cd645ec688b1444e0ba049e53d01db56a4a0
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on email](email/rerun-long.svg)

```text
rerun to email, sample rerun (long):
  title: sample-owner/sample-project#1: sample check looks flaky
  part 1:
    sample check failed then passed on one head 1 times; it fails on sample head. A re-run of run sample run_id would call sample call.
```

```text
rerun to email, sample rerun (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=12284a04e5a8a65578bd46b36e58cd645ec688b1444e0ba049e53d01db56a4a0
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on email](email/dequeued-plain.svg)

```text
dequeued to email, sample dequeued (plain):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to email, sample dequeued (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=09dd8ccef1f42cbede25ad0825ad5776537cc6583ec1eff90105aa7526748c32
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLW93bmVyL3NhbXBsZS1wcm9qZWN0IzEgbGVmdCB0aGUgbWVyZ2UgcXVldWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind dequeued --sample plain --format wire` prints it all
```

### long

![dequeued (long) on email](email/dequeued-long.svg)

```text
dequeued to email, sample dequeued (long):
  title: sample-owner/sample-project#1 left the merge queue
  part 1:
    Add a sample left the merge queue at sample left: sample reason.
```

```text
dequeued to email, sample dequeued (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=09dd8ccef1f42cbede25ad0825ad5776537cc6583ec1eff90105aa7526748c32
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlLW93bmVyL3NhbXBsZS1wcm9qZWN0IzEgbGVmdCB0aGUgbWVyZ2UgcXVldWUNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind dequeued --sample long --format wire` prints it all
```

## readiness

### plain

![readiness (plain) on email](email/readiness-plain.svg)

```text
readiness to email, sample readiness (plain):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to email, sample readiness (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=9e53f540e00beac1df0b71b1e0fa764d1e10eca1efd8da4533f07a0dadeacd06
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind readiness --sample plain --format wire` prints it all
```

### long

![readiness (long) on email](email/readiness-long.svg)

```text
readiness to email, sample readiness (long):
  title: queue is not ready
  part 1:
    1 still hold the release of queue back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to email, sample readiness (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=9e53f540e00beac1df0b71b1e0fa764d1e10eca1efd8da4533f07a0dadeacd06
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind readiness --sample long --format wire` prints it all
```
