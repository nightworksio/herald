use super::*;

const PINS: Call = Call {
    method: "PUT",
    path: "/api/v10/channels/{}/messages/pins/{}",
};

const SECRET: Call = Call {
    method: "POST",
    path: SECRET_URL,
};

#[test]
fn a_call_takes_its_method_and_each_segment_its_shape_names() {
    assert!(PINS.matches("PUT", "/api/v10/channels/1/messages/pins/2"));
    assert!(!PINS.matches("DELETE", "/api/v10/channels/1/messages/pins/2"));
    assert!(!PINS.matches("PUT", "/api/v10/channels/1/messages/pins"));
    assert!(!PINS.matches("PUT", "/api/v10/channels/1/messages/pins/2/x"));
    assert!(!PINS.matches("PUT", "/api/v10/channels//messages/pins/2"));
    assert!(!PINS.matches("PUT", "/api/v9/channels/1/messages/pins/2"));
    let rest = Call {
        method: "GET",
        path: "/_matrix/client/v3/rooms/{}/state/*",
    };
    assert!(rest.matches(
        "GET",
        "/_matrix/client/v3/rooms/r/state/m.room.power_levels/"
    ));
    assert!(!rest.matches("GET", "/_matrix/client/v3/rooms/r"));
    assert!(SECRET.matches("POST", "«secret:WEBHOOK»"));
    assert!(!SECRET.matches("POST", "/api/webhooks/1/x"));
    assert!(!PINS.matches("PUT", "«secret:WEBHOOK»"));
    let permits = [Permit {
        feature: "pin each announcement",
        platform_permission: &["Pin Messages"],
        why: "Discord asks it to pin a message",
        when: When::Set("pin"),
        calls: &[PINS, SECRET],
    }];
    assert!(declares(
        &permits,
        "PUT",
        "/api/v10/channels/1/messages/pins/2"
    ));
    assert!(declares(&permits, "POST", "«secret:W»"));
    assert!(!declares(&permits, "GET", "/api/v10/channels/1"));
    assert!(!declares(&[], "POST", "«secret:W»"));
}

#[test]
fn when_reads_the_config_s_keys() {
    let read = |key: &str| match key {
        "pin" => Some("markers".to_owned()),
        "thread" => Some("true".to_owned()),
        "crosspost" => Some("false".to_owned()),
        _ => None,
    };
    assert!(When::Always.holds(&read));
    assert!(When::Set("thread").holds(&read));
    assert!(When::Set("pin").holds(&read));
    assert!(!When::Set("crosspost").holds(&read));
    assert!(!When::Set("forum").holds(&read));
    assert!(When::Is("pin", "markers").holds(&read));
    assert!(!When::Is("pin", "posts").holds(&read));
    assert!(!When::Is("forum", "true").holds(&read));
    assert!(When::All(&[When::Set("pin"), When::Is("pin", "markers")]).holds(&read));
    assert!(!When::All(&[When::Set("pin"), When::Set("forum")]).holds(&read));
    assert!(!When::All(&[When::Set("forum"), When::Set("pin")]).holds(&read));
    assert!(When::All(&[]).holds(&read));
}
