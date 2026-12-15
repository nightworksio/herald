use jiff::SignedDuration;
use lunarlight_egress::Roots;
use lunarlight_secret::Secret;
use tokio::net::TcpListener;

use super::*;

fn streams(total: SignedDuration) -> NativeStreams {
    NativeStreams::new(&Outbound {
        total,
        ..Outbound::default()
    })
    .unwrap()
}

/// What `server` heard, failing where it heard nothing within seconds.
async fn heard<T>(server: tokio::task::JoinHandle<T>) -> T {
    timeout(Duration::from_secs(5), server)
        .await
        .expect("the server heard nothing")
        .unwrap()
}

#[tokio::test]
async fn a_plain_connection_carries_bytes_both_ways_and_reads_none_once_closed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(b"220 hello\r\n").await.unwrap();
        let mut heard = vec![0; 64];
        let read = socket.read(&mut heard).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        socket.write_all(b"250 ok\r\n").await.unwrap();
        heard.truncate(read);
        heard
    });
    let streams = streams(SignedDuration::from_secs(2));
    let mut stream = streams
        .open("127.0.0.1", port, Opening::Plain)
        .await
        .unwrap();
    assert_eq!(stream.read().await.unwrap(), b"220 hello\r\n");
    let line =
        SecretText::plain("AUTH PLAIN ").and_secret(Secret::named("SMTP_PASSWORD", "dmFsdWU="));
    stream.write(line).await.unwrap();
    assert_eq!(stream.read().await.unwrap(), b"250 ok\r\n");
    assert_eq!(heard(server).await, b"AUTH PLAIN dmFsdWU=");
    assert_eq!(stream.read().await.unwrap(), Vec::<u8>::new());
}

#[tokio::test]
async fn tls_with_a_server_that_speaks_none_is_no_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(b"220 plain\r\n").await.unwrap();
    });
    let opened = streams(Outbound::TOTAL)
        .open("localhost", port, Opening::Tls)
        .await;
    assert!(
        matches!(&opened, Err(error) if error.unanswered() == UnansweredKind::Unconnected && error.reason().starts_with("TLS with localhost failed")),
        "{:?}",
        opened.err()
    );
    server.await.unwrap();
}

#[tokio::test]
async fn a_silent_server_is_given_up_on_after_the_bound() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let held = tokio::spawn(async move { listener.accept().await.unwrap() });
    let mut stream = streams(SignedDuration::from_millis(50))
        .open("127.0.0.1", port, Opening::StartTls)
        .await
        .unwrap();
    assert_eq!(
        stream.read().await.map_err(|error| error.unanswered()),
        Err(UnansweredKind::TimedOut)
    );
    drop(held.await.unwrap());
}

#[tokio::test]
async fn tls_that_a_server_never_begins_is_given_up_on_after_the_connect_bound() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let held = tokio::spawn(async move { listener.accept().await.unwrap() });
    let streams = NativeStreams::new(&Outbound {
        connect: SignedDuration::from_millis(50),
        ..Outbound::default()
    })
    .unwrap();
    let opened = streams.open("localhost", port, Opening::Tls).await;
    assert!(
        matches!(&opened, Err(error) if error.unanswered() == UnansweredKind::TimedOut && error.reason() == "TLS did not begin in time"),
        "{:?}",
        opened.err()
    );
    drop(held.await.unwrap());
}

#[tokio::test]
async fn an_upgrade_a_server_never_answers_is_given_up_on_after_the_bound() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let held = tokio::spawn(async move { listener.accept().await.unwrap() });
    let mut stream = streams(SignedDuration::from_millis(50))
        .open("localhost", port, Opening::StartTls)
        .await
        .unwrap();
    let upgraded = stream.start_tls().await;
    assert!(
        matches!(&upgraded, Err(error) if error.unanswered() == UnansweredKind::TimedOut && error.reason() == "TLS did not begin in time"),
        "{upgraded:?}"
    );
    drop(held.await.unwrap());
}

#[tokio::test]
async fn a_write_a_server_never_reads_is_given_up_on_after_the_bound() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let held = tokio::spawn(async move { listener.accept().await.unwrap() });
    let mut stream = streams(SignedDuration::from_millis(100))
        .open("127.0.0.1", port, Opening::StartTls)
        .await
        .unwrap();
    let written = stream.write(SecretText::plain("x".repeat(64 << 20))).await;
    assert!(
        matches!(&written, Err(error) if error.unanswered() == UnansweredKind::TimedOut),
        "{written:?}"
    );
    drop(held.await.unwrap());
}

#[tokio::test]
async fn nothing_listening_is_no_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let opened = streams(Outbound::TOTAL)
        .open("127.0.0.1", port, Opening::Tls)
        .await;
    assert!(matches!(opened, Err(error) if error.unanswered() == UnansweredKind::Unconnected));
}

#[tokio::test]
async fn a_reply_trickled_a_byte_at_a_time_ends_its_bound_after_the_last_write() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        while socket.write_all(b"2").await.is_ok() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    });
    let mut stream = streams(SignedDuration::from_millis(100))
        .open("127.0.0.1", port, Opening::Plain)
        .await
        .unwrap();
    let started = Instant::now();
    let ended = loop {
        match stream.read().await {
            Ok(read) => assert!(!read.is_empty(), "the server closed"),
            Err(error) => break error,
        }
    };
    assert_eq!(ended.unanswered(), UnansweredKind::TimedOut);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    drop(stream);
    server.abort();
}

/// A certificate authority and a certificate for `localhost` it signed,
/// made for this run alone: the authority as the roots a config names, and
/// a server holding the certificate.
fn certified() -> (Roots, tokio_rustls::TlsAcceptor) {
    let authority_key = rcgen::KeyPair::generate().unwrap();
    let mut params = rcgen::CertificateParams::new(Vec::<String>::new()).unwrap();
    params.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let authority = params.self_signed(&authority_key).unwrap();
    let issuer = rcgen::Issuer::new(params, authority_key);
    let key = rcgen::KeyPair::generate().unwrap();
    let certificate = rcgen::CertificateParams::new(vec!["localhost".to_owned()])
        .unwrap()
        .signed_by(&key, &issuer)
        .unwrap();
    let served = rustls::ServerConfig::builder_with_provider(Arc::new(provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![certificate.der().clone()],
            rustls::pki_types::PrivateKeyDer::Pkcs8(key.serialize_der().into()),
        )
        .unwrap();
    let roots = Roots {
        origin: "authority.pem".to_owned(),
        pem: authority.pem(),
    };
    (roots, tokio_rustls::TlsAcceptor::from(Arc::new(served)))
}

fn trusting(roots: Roots) -> NativeStreams {
    NativeStreams::new(&Outbound {
        roots: Some(roots),
        ..Outbound::default()
    })
    .unwrap()
}

#[tokio::test]
async fn tls_from_the_first_byte_agrees_a_hybrid_key_and_carries_bytes_under_the_config_s_roots() {
    let (roots, acceptor) = certified();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        let mut secured = acceptor.accept(socket).await.unwrap();
        let group = secured
            .get_ref()
            .1
            .negotiated_key_exchange_group()
            .map(rustls::crypto::SupportedKxGroup::name);
        secured.write_all(b"220 secured\r\n").await.unwrap();
        let mut heard = vec![0; 64];
        let read = secured.read(&mut heard).await.unwrap();
        heard.truncate(read);
        (group, heard)
    });
    let mut stream = trusting(roots)
        .open("localhost", port, Opening::Tls)
        .await
        .unwrap();
    assert_eq!(stream.read().await.unwrap(), b"220 secured\r\n");
    stream
        .write(SecretText::plain("EHLO example.org"))
        .await
        .unwrap();
    assert_eq!(
        heard(server).await,
        (
            Some(rustls::NamedGroup::X25519MLKEM768),
            b"EHLO example.org".to_vec()
        )
    );
}

#[tokio::test]
async fn a_plain_connection_is_upgraded_in_place_once_and_is_no_connection_after_a_second_try() {
    let (roots, acceptor) = certified();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(b"220 go\r\n").await.unwrap();
        let mut secured = acceptor.accept(socket).await.unwrap();
        let mut heard = vec![0; 64];
        let read = secured.read(&mut heard).await.unwrap();
        secured.write_all(b"250 ok\r\n").await.unwrap();
        heard.truncate(read);
        heard
    });
    let mut stream = trusting(roots)
        .open("localhost", port, Opening::StartTls)
        .await
        .unwrap();
    assert_eq!(stream.read().await.unwrap(), b"220 go\r\n");
    stream.start_tls().await.unwrap();
    stream
        .write(SecretText::plain("EHLO example.org"))
        .await
        .unwrap();
    assert_eq!(heard(server).await, b"EHLO example.org");
    assert_eq!(stream.read().await.unwrap(), b"250 ok\r\n");
    assert_eq!(
        stream.start_tls().await,
        Err(HttpError::new(
            UnansweredKind::Broken,
            &dialled("localhost", port),
            "the connection is not plain, so it is not upgraded"
        ))
    );
    assert!(
        matches!(stream.write(SecretText::plain("QUIT")).await, Err(error) if error.unanswered() == UnansweredKind::Broken)
    );
    assert!(
        matches!(stream.read().await, Err(error) if error.unanswered() == UnansweredKind::Broken)
    );
}

#[tokio::test]
async fn a_host_that_is_no_certificate_name_is_not_connected_to_and_unreadable_roots_build_nothing()
{
    let opened = streams(Outbound::TOTAL)
        .open("bad host", 25, Opening::Plain)
        .await;
    assert_eq!(
        opened.err(),
        Some(HttpError::new(
            UnansweredKind::Unconnected,
            &dialled("bad host", 25),
            "bad host is no name a certificate is verified against"
        ))
    );
    let broken = NativeStreams::new(&Outbound {
        roots: Some(Roots {
            origin: "broken.pem".to_owned(),
            pem: "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n".to_owned(),
        }),
        ..Outbound::default()
    });
    let why = broken.err().unwrap_or_default();
    assert!(
        why.starts_with("TLS for outbound connections could not be set up: broken.pem: "),
        "{why}"
    );
}
