use herald_ports::{Answered as _, Outbound, out_of_reach};
use lunarlight_http::{Method, UnansweredKind};
use lunarlight_secret::SecretText;

use super::*;
use crate::serving::{answer, serve};

fn admitting(scheme: &'static str, admits: fn(IpAddr) -> bool) -> PublicHttp {
    let tls = tls(provider()).unwrap();
    PublicHttp::built(admits, scheme, Some(tls), CONNECT, Some(TOTAL)).unwrap()
}

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

#[tokio::test]
async fn a_url_off_https_with_a_user_or_on_a_private_address_is_refused_unsent() {
    let http = PublicHttp::new(&Outbound::default()).unwrap();
    for url in [
        "http://social.example/users/ana",
        "https://ana@social.example/users/ana",
        "https://ana:pw@social.example/users/ana",
        "https://:pw@social.example/users/ana",
        "https://127.0.0.1/users/ana",
        "https://[::1]/users/ana",
        "https://[fd00::1]/users/ana",
        "https://10.0.0.1/users/ana",
        "file:///etc/passwd",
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
async fn a_request_hung_up_before_its_body_is_complete_is_kept_as_read() {
    use tokio::io::AsyncWriteExt;
    let (base, server) = serve(vec![answer("200 OK", "", b"")]).await;
    let mut stream = tokio::net::TcpStream::connect(base.trim_start_matches("http://"))
        .await
        .unwrap();
    stream.write_all(b"POST /inbox HTTP/1.1\r\n").await.unwrap();
    stream.flush().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    stream
        .write_all(b"Content-Length: 10\r\n\r\nabc")
        .await
        .unwrap();
    drop(stream);
    let requests = server.await.unwrap();
    assert!(
        requests[0].starts_with("POST /inbox") && requests[0].ends_with("\r\n\r\nabc"),
        "{}",
        requests[0]
    );
}

#[tokio::test]
async fn a_request_that_cannot_be_sent_as_written_never_leaves() {
    let broken =
        get("https://social.example/users/ana").header("X-Note", SecretText::plain("a\nb"));
    let refused = PublicHttp::new(&Outbound::default())
        .unwrap()
        .send(broken)
        .await;
    assert!(
        matches!(&refused, Err(error) if error.unanswered() == UnansweredKind::Unsendable),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_url_without_a_host_is_refused_unsent() {
    let url = "data:text/plain,herald";
    assert_eq!(
        admitting("data", |_| true).send(get(url)).await,
        Err(out_of_reach(&SecretText::plain(url)))
    );
}

#[tokio::test]
async fn a_host_is_reached_only_on_the_addresses_it_resolves_to_and_admits() {
    let (base, server) = serve(vec![answer("200 OK", "", b"{\"id\":\"ana\"}")]).await;
    let port = base.rsplit(':').next().unwrap();
    let named = format!("http://localhost:{port}/users/ana");
    let refused = admitting("http", public).send(get(&named)).await;
    let Err(error) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(error.unanswered(), UnansweredKind::Unconnected);
    assert!(
        error
            .reason()
            .contains("localhost resolves to an address that is not public"),
        "{error}"
    );
    let response = admitting("http", |_| true).send(get(&named)).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.whole(), b"{\"id\":\"ana\"}");
    let requests = server.await.unwrap();
    assert!(
        requests[0].starts_with("GET /users/ana HTTP/1.1"),
        "{}",
        requests[0]
    );
}

#[test]
fn a_host_that_resolves_to_nothing_is_refused() {
    let Err(refusal) = vetted("herald.invalid".to_owned(), Vec::new(), |_| true) else {
        panic!("resolved to nothing and was admitted");
    };
    assert_eq!(
        refusal.to_string(),
        "herald.invalid resolves to an address that is not public"
    );
}

#[test]
fn a_host_is_admitted_only_where_it_resolves_and_every_address_is_public() {
    let at = |address: &str| SocketAddr::new(address.parse().unwrap(), 443);
    assert!(admitted(
        &[at("93.184.216.34"), at("2606:4700::1111")],
        public
    ));
    assert!(!admitted(&[at("93.184.216.34"), at("10.0.0.1")], public));
    assert!(!admitted(&[at("10.0.0.1"), at("93.184.216.34")], public));
    assert!(!admitted(&[], public));
}
