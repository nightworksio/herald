use herald_ports::out_of_reach;
use lunarlight_http::{Http as _, Method, Request, UnansweredKind};
use lunarlight_secret::SecretText;

use super::*;
use crate::serving::{answer, serve};

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

fn http() -> PublicHttp {
    public_http(&Outbound::default()).unwrap()
}

#[tokio::test]
async fn a_url_off_https_with_a_user_or_on_a_private_address_is_refused_unsent() {
    let http = http();
    for url in [
        "http://social.example/users/ana",
        "https://ana@social.example/users/ana",
        "https://ana:pw@social.example/users/ana",
        "https://:pw@social.example/users/ana",
        "https://127.0.0.1/users/ana",
        "https://[::1]/users/ana",
        "https://[fd00::1]/users/ana",
        "https://[::93.184.216.34]/users/ana",
        "https://10.0.0.1/users/ana",
        "file:///etc/passwd",
        "data:text/plain,herald",
        "not a url",
    ] {
        assert_eq!(
            http.send(get(url)).await,
            Err(out_of_reach(&SecretText::plain(url))),
            "{url}"
        );
    }
}

#[tokio::test]
async fn a_request_that_cannot_be_sent_as_written_never_leaves() {
    let broken =
        get("https://social.example/users/ana").header("X-Note", SecretText::plain("a\nb"));
    let refused = http().send(broken).await;
    assert!(
        matches!(&refused, Err(error) if error.unanswered() == UnansweredKind::Unsendable),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_name_that_stands_for_an_address_not_on_the_internet_is_refused_unsent() {
    let (base, server) = serve(vec![answer("200 OK", "", b"{\"id\":\"ana\"}")]).await;
    let port = base.rsplit(':').next().unwrap();
    let named = format!("https://localhost:{port}/users/ana");
    let refused = http().send(get(&named)).await.unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Refused);
    assert_eq!(
        refused.to_string(),
        format!(
            "{named} may not be reached: its host stands for an address that is not on the internet"
        )
    );
    server.abort();
}

#[tokio::test]
async fn a_special_use_name_is_looked_up_as_any_other_name_is() {
    let invalid = "https://herald.invalid/users/ana";
    let unfound = http().send(get(invalid)).await.unwrap_err();
    assert_eq!(
        unfound.unanswered(),
        UnansweredKind::Unconnected,
        "{unfound}"
    );
}

#[test]
fn a_public_client_takes_neither_the_proxy_nor_the_roots_a_config_names() {
    let outbound = Outbound {
        proxy: lunarlight_egress::Proxy::At(SecretText::plain("http://user:pw@proxy.example")),
        roots: Some(lunarlight_egress::Roots {
            origin: "broken.pem".to_owned(),
            pem: "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_owned(),
        }),
        ..Outbound::default()
    };
    assert!(public_http(&outbound).is_ok());
}

#[test]
fn the_tls_of_lunarlight_s_native_adapters_offers_the_post_quantum_hybrid_first() {
    let config = lunarlight_native::client(&lunarlight_native::Accepting::PUBLIC).unwrap();
    let first = config.crypto_provider().kx_groups.first();
    assert_eq!(
        first.map(|group| group.name()),
        Some(rustls::NamedGroup::X25519MLKEM768)
    );
}
