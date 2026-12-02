//! A destination naming an option its kind lacks is refused, naming it.

use herald_config::load;

#[test]
fn a_destination_naming_an_option_its_kind_lacks_is_refused_by_name() {
    let nothing = |_: &str| Err("no file".to_owned());
    let kinds = crate::common::kinds();
    let refused: Vec<(&str, String)> = kinds
        .destination_kinds()
        .into_iter()
        .map(|kind| {
            let text = format!(
                "version = 1\n\n[store]\nkind = \"sqlite\"\n\n[destinations.team]\nkind = \"{kind}\"\nbogus = 1\n\n[federation]\ndomain = \"herald.example\"\nactor_key = {{ secret = \"HERALD_ACTOR_KEY\" }}\n"
            );
            let error = load("herald.toml", &text, &nothing, &kinds)
                .unwrap_err()
                .to_string();
            (kind, error)
        })
        .collect();
    let unknown = |kind, expected| {
        (
            kind,
            format!(
                "herald.toml:8:1 destinations.team.bogus: unknown field `bogus`, expected one of {expected}"
            ),
        )
    };
    assert_eq!(
        refused,
        [
            unknown(
                "discord",
                "`token`, `webhook`, `api`, `interactions`, `read_back`, `pin_lookups`, `colours`, `archive_after`, `symbols`, `waits`"
            ),
            unknown(
                "mastodon",
                "`server`, `token`, `read_back`, `symbols`, `waits`"
            ),
            unknown(
                "matrix",
                "`homeserver`, `token`, `interactions`, `read_back`, `pin_lookups`, `symbols`, `waits`"
            ),
            unknown(
                "slack",
                "`token`, `webhook`, `api`, `domain`, `team`, `enterprise`, `interactions`, `read_back`, `pin_lookups`, `symbols`, `waits`, `org_shared`"
            ),
            unknown(
                "teams",
                "`webhook`, `app_id`, `app_password`, `tenant`, `registration`, `cloud`, `login`, `scope`, `service`, `openid`, `issuer`, `interactions`, `symbols`, `waits`"
            ),
            unknown(
                "email",
                "`transport`, `host`, `port`, `tls`, `auth`, `username`, `password`, `oauth`, `resource`, `hello`, `from`, `reply_to`, `max_bytes`, `region`, `fips`, `dual_stack`, `endpoint`, `access_key_id`, `secret_access_key`, `session_token`, `configuration_set`, `domain`, `api_key`, `require_tls`, `server_token`, `message_stream`, `client_id`, `client_secret`, `refresh_token`, `service_account`, `private_key`, `user`, `tenant`, `cloud`, `request_bytes`, `blind_copies`, `utf8_addresses`, `symbols`, `waits`"
            ),
            unknown(
                "activitypub",
                "`domain`, `key`, `symbols`, `waits`, `outbox_page`, `deliveries`, `mode`, `block`, `allow`, `followers`, `approve`, `lists`"
            ),
            unknown("herald", "`keep`, `page`, `envelope`"),
            unknown(
                "herald-push",
                "`peer`, `inbox`, `envelope`, `waits`, `credential`, `id_token`, `id_tokens`, `audience`",
            ),
        ]
    );
}
