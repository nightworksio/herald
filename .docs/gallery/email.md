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
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
feed-entry to email, sample feed-entry (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=fb55f905868bb8c0bba0fd8c85d9dbf25252c928444677df99e9d5918d2d4044
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind feed-entry --sample plain --format wire` prints it all
```

### long

![feed-entry (long) on email](email/feed-entry-long.svg)

```text
feed-entry to email, sample feed-entry (long):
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
… cut here; `herald preview --destination email --kind feed-entry --sample long` prints it all
```

```text
feed-entry to email, sample feed-entry (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=149499e19b13db4895a0e3014dc0c4d28979d3281615b0d2f3cd103f63cd9662
    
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
… cut here; `herald preview --destination email --kind feed-entry --sample long --format wire` prints it all
```

## message

### plain

![message (plain) on email](email/message-plain.svg)

```text
message to email, sample message (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
message to email, sample message (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=9ea1a51e1a260908b72ff316eff8342a3a59a0bcd8036408c52306da4e48433e
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind message --sample plain --format wire` prints it all
```

### long

![message (long) on email](email/message-long.svg)

```text
message to email, sample message (long):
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
… cut here; `herald preview --destination email --kind message --sample long` prints it all
```

```text
message to email, sample message (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=36fd104e85cf3c3c1a7bdfe1f82a0c69457527599cb03860cc014a3db8a10d84
    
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
… cut here; `herald preview --destination email --kind message --sample long --format wire` prints it all
```

## run

### plain

![run (plain) on email](email/run-plain.svg)

```text
run to email, sample run (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
run to email, sample run (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=79078463ee3fd043d33fd99635787d31f33417a7db037f77275c0deb07eaabbb
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample plain --format wire` prints it all
```

### long

![run (long) on email](email/run-long.svg)

```text
run to email, sample run (long):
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
… cut here; `herald preview --destination email --kind run --sample long` prints it all
```

```text
run to email, sample run (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=4b29237a4e7aaa2f098929ad689055aa5d9173051ae549fea2d808684a95efa5
    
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
… cut here; `herald preview --destination email --kind run --sample long --format wire` prints it all
```

### no-body

![run (no-body) on email](email/run-no-body.svg)

```text
run to email, sample run (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
run to email, sample run (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=596e59bf1d6d7771ff00bd73a073a696b3f973086bc48747749e1d1961f0af86
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind run --sample no-body --format wire` prints it all
```

## alert

### plain

![alert (plain) on email](email/alert-plain.svg)

```text
alert to email, sample alert (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to email, sample alert (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=c619d01df758b1c9fe52727d53adfe303bfa5574eb2fcd102c954054e0f1ed44
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample plain --format wire` prints it all
```

### long

![alert (long) on email](email/alert-long.svg)

```text
alert to email, sample alert (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to email, sample alert (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=c619d01df758b1c9fe52727d53adfe303bfa5574eb2fcd102c954054e0f1ed44
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample long --format wire` prints it all
```

### no-body

![alert (no-body) on email](email/alert-no-body.svg)

```text
alert to email, sample alert (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    Severity: sample severity.
```

```text
alert to email, sample alert (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=c619d01df758b1c9fe52727d53adfe303bfa5574eb2fcd102c954054e0f1ed44
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind alert --sample no-body --format wire` prints it all
```

## pull-request

### plain

![pull-request (plain) on email](email/pull-request-plain.svg)

```text
pull-request to email, sample pull-request (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to email, sample pull-request (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=4de49a36d93717ad9b84d13a1f8a1e7ab2a366ebd9567bdf56ded1143ae506d2
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample plain --format wire` prints it all
```

### long

![pull-request (long) on email](email/pull-request-long.svg)

```text
pull-request to email, sample pull-request (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to email, sample pull-request (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=4de49a36d93717ad9b84d13a1f8a1e7ab2a366ebd9567bdf56ded1143ae506d2
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample long --format wire` prints it all
```

### no-body

![pull-request (no-body) on email](email/pull-request-no-body.svg)

```text
pull-request to email, sample pull-request (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - sample head into sample base
    - labels: sample labels
```

```text
pull-request to email, sample pull-request (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=4de49a36d93717ad9b84d13a1f8a1e7ab2a366ebd9567bdf56ded1143ae506d2
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind pull-request --sample no-body --format wire` prints it all
```

## issue

### plain

![issue (plain) on email](email/issue-plain.svg)

```text
issue to email, sample issue (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to email, sample issue (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=79cc7ae71e6ef8742957b3a058971fbde0ab5387154527e8180ab515e728dc95
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind issue --sample plain --format wire` prints it all
```

### long

![issue (long) on email](email/issue-long.svg)

```text
issue to email, sample issue (long):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to email, sample issue (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=79cc7ae71e6ef8742957b3a058971fbde0ab5387154527e8180ab515e728dc95
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind issue --sample long --format wire` prints it all
```

### no-body

![issue (no-body) on email](email/issue-no-body.svg)

```text
issue to email, sample issue (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
    - by sample author
    - labels: sample labels
```

```text
issue to email, sample issue (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=79cc7ae71e6ef8742957b3a058971fbde0ab5387154527e8180ab515e728dc95
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind issue --sample no-body --format wire` prints it all
```

## milestone

### plain

![milestone (plain) on email](email/milestone-plain.svg)

```text
milestone to email, sample milestone (plain):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
milestone to email, sample milestone (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5e94f29dde0d1e4cb01a2bade0a230b436f408bee455b458d67fff26da542563
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample plain --format wire` prints it all
```

### pre-release

![milestone (pre-release) on email](email/milestone-pre-release.svg)

```text
milestone to email, sample milestone (pre-release):
  title: sample-project: Sample project 1.2.0
  part 1:
    Added
    
    - a sample change
```

```text
milestone to email, sample milestone (pre-release):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5e94f29dde0d1e4cb01a2bade0a230b436f408bee455b458d67fff26da542563
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind milestone --sample pre-release --format wire` prints it all
```

### long

![milestone (long) on email](email/milestone-long.svg)

```text
milestone to email, sample milestone (long):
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
… cut here; `herald preview --destination email --kind milestone --sample long` prints it all
```

```text
milestone to email, sample milestone (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=5b73ab9a44dbb9403af37af0b57a13c7d4e626f6ce0d7170215b6ea397a83143
    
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
… cut here; `herald preview --destination email --kind milestone --sample long --format wire` prints it all
```

### no-body

![milestone (no-body) on email](email/milestone-no-body.svg)

```text
milestone to email, sample milestone (no-body):
  title: sample-project: Sample project 1.2.0
  part 1:
```

```text
milestone to email, sample milestone (no-body):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=6fa05b2fee091b4841f940b45e94440ac01a63aab74bb515f8f5291d5f42f8b6
    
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
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to email, sample nudge (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=e288b2aee4cd0ed6d1070ad1200e4c97ad7e69c30dcb8707fa84817490e25cc6
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlIHJlcG9zaXRvcnkjMSBoYXMgd2FpdGVkIHNhbXBsZSB3YWl0ZWQNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind nudge --sample plain --format wire` prints it all
```

### long

![nudge (long) on email](email/nudge-long.svg)

```text
nudge to email, sample nudge (long):
  title: sample repository#1 has waited sample waited
  part 1:
    Sample project 1.2.0: sample turn (sample reason), waiting on sample waiting_on.
```

```text
nudge to email, sample nudge (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=e288b2aee4cd0ed6d1070ad1200e4c97ad7e69c30dcb8707fa84817490e25cc6
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"RGF0ZTogU2F0LCAzMSBPY3QgMjAyNiAxMjowMDowMCArMDAwMA0KRnJvbTogImhlcmFsZCIgPHJlbGVhc2VzQGV4YW1wbGUub3JnPg0KVG86IDx0ZWFtQGV4YW1wbGUub3JnPg0KU3ViamVjdDogc2FtcGxlIHJlcG9zaXRvcnkjMSBoYXMgd2FpdGVkIHNhbXBsZSB3YWl0ZWQNCk1lc3NhZ2UtSUQ6DQogPDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDAwMDBAZXhhbXBsZS5vcmc+…
… cut here; `herald preview --destination email --kind nudge --sample long --format wire` prints it all
```

## rerun

### plain

![rerun (plain) on email](email/rerun-plain.svg)

```text
rerun to email, sample rerun (plain):
  title: sample repository#1: sample check looks flaky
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
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=7decf0958854c67c9a8bebb676f6b8f8c5cd92e69d4ad7769a7b1c519946495b
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind rerun --sample plain --format wire` prints it all
```

### long

![rerun (long) on email](email/rerun-long.svg)

```text
rerun to email, sample rerun (long):
  title: sample repository#1: sample check looks flaky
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
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=7decf0958854c67c9a8bebb676f6b8f8c5cd92e69d4ad7769a7b1c519946495b
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind rerun --sample long --format wire` prints it all
```

## dequeued

### plain

![dequeued (plain) on email](email/dequeued-plain.svg)

```text
dequeued to email, sample dequeued (plain):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to email, sample dequeued (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=f10d7830c20617cc8de098ff200981cb21931adc40c148577011f4b920e65012
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind dequeued --sample plain --format wire` prints it all
```

### long

![dequeued (long) on email](email/dequeued-long.svg)

```text
dequeued to email, sample dequeued (long):
  title: sample repository#1 left the merge queue
  part 1:
    Sample project 1.2.0 left the merge queue at sample left: sample reason.
```

```text
dequeued to email, sample dequeued (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=f10d7830c20617cc8de098ff200981cb21931adc40c148577011f4b920e65012
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind dequeued --sample long --format wire` prints it all
```

## readiness

### plain

![readiness (plain) on email](email/readiness-plain.svg)

```text
readiness to email, sample readiness (plain):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to email, sample readiness (plain):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=d6fac5ad39f00173d0821edb5b8a5831d95c742b66f7a58df7632b101c1f2d47
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind readiness --sample plain --format wire` prints it all
```

### long

![readiness (long) on email](email/readiness-long.svg)

```text
readiness to email, sample readiness (long):
  title: sample view is not ready
  part 1:
    1 still hold the release of sample view back; sample milestone_title is due in 1 days, on sample due.
```

```text
readiness to email, sample readiness (long):
  post:
    POST https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails
    User-Agent: herald/«version» (+https://github.com/nightworksio/herald)
    Content-Type: application/json
    X-Amz-Date: 20261031T120000Z
    Authorization: AWS4-HMAC-SHA256 Credential=«secret:AWS_ACCESS_KEY_ID»/20261031/eu-west-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date, Signature=d6fac5ad39f00173d0821edb5b8a5831d95c742b66f7a58df7632b101c1f2d47
    
    {"ConfigurationOverrides":{"Tracking":{"ClickTrackingEnabled":"DISABLED","OpenTrackingEnabled":"DISABLED"}},"Content":{"Raw":{"Data":"…
… cut here; `herald preview --destination email --kind readiness --sample long --format wire` prints it all
```
