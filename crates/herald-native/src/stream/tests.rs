use herald_ports::Secret;
use jiff::SignedDuration;
use tokio::net::TcpListener;

use super::*;

fn streams(total: SignedDuration) -> NativeStreams {
    NativeStreams::new(&Outbound {
        total,
        ..Outbound::default()
    })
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
        heard.truncate(read);
        heard
    });
    let streams = streams(Outbound::TOTAL);
    let mut stream = streams
        .open("127.0.0.1", port, Opening::Plain)
        .await
        .unwrap();
    assert_eq!(stream.read().await.unwrap(), b"220 hello\r\n");
    let line =
        SecretText::plain("AUTH PLAIN ").then_secret(Secret::new("SMTP_PASSWORD", "dmFsdWU="));
    stream.write(line).await.unwrap();
    assert_eq!(server.await.unwrap(), b"AUTH PLAIN dmFsdWU=");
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
        matches!(&opened, Err(HttpError::Unconnected { reason }) if reason.starts_with("TLS with localhost failed")),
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
    assert_eq!(stream.read().await, Err(HttpError::TimedOut));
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
    assert!(matches!(opened, Err(HttpError::Unconnected { .. })));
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
        if let Err(error) = stream.read().await {
            break error;
        }
    };
    assert_eq!(ended, HttpError::TimedOut);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
    drop(stream);
    server.abort();
}
