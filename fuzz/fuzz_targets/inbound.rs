//! Whatever headers and body an ActivityPub activity carries, and wherever
//! it was sent, herald's inbox answers a signed delivery or a refusal: a
//! delivery it takes names its signer and carries a signature that is not
//! empty.

#![no_main]

use herald_core::Inbound;
use herald_dest_fediverse::inbox;
use jiff::Timestamp;
use libfuzzer_sys::fuzz_target;
use lunarlight_activitypub::Delivery;
use lunarlight_clock::Clock;
use lunarlight_http::Headers;

struct At(Timestamp);

impl Clock for At {
    fn now(&self) -> Timestamp {
        self.0
    }
}

const HEADERS: [&str; 4] = ["Host", "Date", "Digest", "Signature"];

fuzz_target!(|input: (Vec<String>, Vec<u8>, i64, String, String)| {
    let (values, body, now, path, audience) = input;
    let Ok(now) = Timestamp::from_second(now) else {
        return;
    };
    let headers = Headers::received(
        HEADERS
            .iter()
            .zip(values.iter())
            .map(|(header, value)| (*header, value.as_str())),
    );
    let delivery = Delivery {
        method: "POST",
        path: &path,
        headers: &headers,
        body: &body,
    };
    if let Ok(signed) = inbox(&audience, &Inbound::DEFAULT).check(delivery, &At(now)) {
        assert!(!signed.key_id().is_empty());
        assert!(!signed.presented().signature().is_empty());
    }
});
