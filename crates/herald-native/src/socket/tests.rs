use futures_util::{SinkExt as _, StreamExt as _};
use herald_ports::out_of_reach;
use lunarlight_secret::Secret;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use super::*;

fn silent_for(silence: Duration) -> NativeSockets {
    NativeSockets::under(["discord.gg", "slack.com"], silence).unwrap()
}

fn sockets() -> NativeSockets {
    silent_for(Duration::from_secs(30))
}

/// How long a test waits for a message before it takes the socket to hang.
const LOST_BY: Duration = Duration::from_secs(3);

async fn heard(socket: &mut Box<dyn DynWebSocket>) -> Result<Received, HttpError> {
    timeout(LOST_BY, socket.receive())
        .await
        .expect("a message or a close within the bound")
}

async fn opened(sockets: &NativeSockets, url: &str) -> Result<Box<dyn DynWebSocket>, HttpError> {
    sockets.open(Handshake::new(SecretText::plain(url))).await
}

#[test]
fn a_url_not_allowed_is_refused_without_its_query() {
    let refused = pollster::block_on(opened(&sockets(), "wss://evil.example/?ticket=secret"));
    assert_eq!(
        refused.err(),
        Some(out_of_reach(&SecretText::plain("wss://evil.example/")))
    );
    let unparsed = pollster::block_on(opened(&sockets(), "not a url"));
    assert!(matches!(unparsed, Err(error) if error.unanswered() == UnansweredKind::Refused));
}

#[tokio::test]
async fn a_connection_dropped_without_a_close_is_broken_and_then_closed() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        drop(tokio_tungstenite::accept_async(stream).await.unwrap());
    });
    let mut socket = opened(&sockets(), &format!("ws://{address}/"))
        .await
        .unwrap();
    server.await.unwrap();
    let dropped = heard(&mut socket).await;
    assert!(
        matches!(&dropped, Err(error) if error.unanswered() == UnansweredKind::Broken),
        "{dropped:?}"
    );
    assert_eq!(heard(&mut socket).await, Ok(Received::Closed(None)));
    assert_eq!(heard(&mut socket).await, Ok(Received::Closed(None)));
}

#[tokio::test]
async fn a_connection_reset_is_broken_once_and_then_closed() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        let stream = socket.into_inner();
        stream.set_zero_linger().unwrap();
        drop(stream);
    });
    let mut socket = opened(&sockets(), &format!("ws://{address}/"))
        .await
        .unwrap();
    server.await.unwrap();
    let reset = heard(&mut socket).await;
    assert!(
        matches!(&reset, Err(error) if error.unanswered() == UnansweredKind::Broken),
        "{reset:?}"
    );
    assert_eq!(heard(&mut socket).await, Ok(Received::Closed(None)));
    assert_eq!(heard(&mut socket).await, Ok(Received::Closed(None)));
}

#[tokio::test]
async fn a_connection_carries_text_frames_both_ways_and_says_how_it_closed() {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        let heard = socket.next().await.unwrap().unwrap();
        let binary = socket.next().await.unwrap().unwrap();
        let pinged = socket.next().await.unwrap().unwrap();
        socket.send(Message::Ping(Vec::new().into())).await.unwrap();
        socket
            .send(Message::text(format!("echo {}", heard.to_text().unwrap())))
            .await
            .unwrap();
        socket
            .send(Message::binary(binary.into_data()))
            .await
            .unwrap();
        socket
            .close(Some(tokio_tungstenite::tungstenite::protocol::CloseFrame {
                code: 4004.into(),
                reason: "".into(),
            }))
            .await
            .unwrap();
        pinged
    });
    let mut socket = opened(&sockets(), &format!("ws://{address}/"))
        .await
        .unwrap();
    socket.send(SecretText::plain("hello")).await.unwrap();
    socket.send_binary(vec![1, 2, 3]).await.unwrap();
    assert_eq!(socket.ping().await, Ok(true));
    let mut received = Vec::new();
    loop {
        let next = heard(&mut socket).await.unwrap();
        received.push(next.clone());
        if matches!(next, Received::Closed(_)) {
            break;
        }
    }
    assert!(received.contains(&Received::Heard));
    let said: Vec<_> = received
        .into_iter()
        .filter(|received| *received != Received::Heard)
        .collect();
    assert_eq!(
        said,
        [
            Received::Text("echo hello".to_owned()),
            Received::Binary(vec![1, 2, 3]),
            Received::Closed(Some(4004))
        ]
    );
    assert_eq!(heard(&mut socket).await, Ok(Received::Closed(None)));
    assert!(socket.send(SecretText::plain("late")).await.is_err());
    assert!(matches!(server.await.unwrap(), Message::Ping(_)));
    let raw = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let raw_address = raw.local_addr().unwrap();
    let refusing = tokio::spawn(async move {
        let (mut stream, _) = raw.accept().await.unwrap();
        let mut buffer = [0_u8; 512];
        let _ = stream.read(&mut buffer).await;
        stream
            .write_all(b"HTTP/1.1 403 Forbidden\r\n\r\n")
            .await
            .unwrap();
    });
    let unopened = opened(&sockets(), &format!("ws://{raw_address}/")).await;
    assert!(
        matches!(&unopened, Err(error) if error.unanswered() == UnansweredKind::Refused && error.reason() == "it answered the handshake with 403"),
        "{:?}",
        unopened.err()
    );
    refusing.await.unwrap();
}

#[tokio::test]
async fn a_silent_connection_is_pinged_then_lost_and_one_that_never_opens_is_not_opened() {
    let silence = Duration::from_millis(100);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        socket.send(Message::Pong(Vec::new().into())).await.unwrap();
        let pinged = socket.next().await.unwrap().unwrap();
        assert!(matches!(pinged, Message::Ping(_)), "{pinged:?}");
        tokio::time::sleep(Duration::from_secs(5)).await;
    });
    let mut socket = opened(&silent_for(silence), &format!("ws://{address}/"))
        .await
        .unwrap();
    let started = Instant::now();
    assert_eq!(heard(&mut socket).await, Ok(Received::Heard));
    let lost = heard(&mut socket).await;
    assert!(
        matches!(&lost, Err(error) if error.unanswered() == UnansweredKind::Broken && error.reason() == format!("nothing was heard within {silence:?} of a ping")),
        "{lost:?}"
    );
    let lost = started.elapsed();
    assert!(lost >= silence * 2 && lost < LOST_BY, "{lost:?}");
    server.abort();
    let mute = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mute_address = mute.local_addr().unwrap();
    let unopened = timeout(
        LOST_BY,
        opened(&silent_for(silence), &format!("ws://{mute_address}/")),
    )
    .await
    .expect("an answer within the bound");
    assert!(
        matches!(&unopened, Err(error) if error.unanswered() == UnansweredKind::TimedOut && error.reason() == "it did not open in time"),
        "{:?}",
        unopened.err()
    );
    drop(mute);
}

#[tokio::test]
async fn a_socket_closed_with_a_code_sends_that_close_and_one_broken_off_says_why() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        socket.next().await.unwrap().unwrap()
    });
    let mut socket = opened(&sockets(), &format!("ws://{address}/"))
        .await
        .unwrap();
    socket.close(4000).await;
    let closed = timeout(LOST_BY, server)
        .await
        .expect("the close within the bound");
    let Message::Close(Some(close)) = closed.unwrap() else {
        panic!("no close with a code");
    };
    assert_eq!(u16::from(close.code), 4000);
    let raw = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let raw_address = raw.local_addr().unwrap();
    let dropping = tokio::spawn(async move {
        let (stream, _) = raw.accept().await.unwrap();
        let socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        drop(socket.into_inner());
    });
    let mut socket = opened(&sockets(), &format!("ws://{raw_address}/"))
        .await
        .unwrap();
    dropping.await.unwrap();
    let broken = heard(&mut socket).await;
    assert!(
        matches!(&broken, Err(error) if error.unanswered() == UnansweredKind::Broken),
        "{broken:?}"
    );
}

#[tokio::test]
async fn a_plain_socket_writes_a_secret_only_where_its_handshake_allows_cleartext_and_reads_no_message_past_its_most()
 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut heard = Vec::new();
        for _ in 0..2 {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
            let message = socket.next().await.unwrap().unwrap();
            heard.push(message.to_text().unwrap().to_owned());
            socket.send(Message::text("hello")).await.unwrap();
            drop(socket.next().await);
        }
        heard
    });
    let url = format!("ws://{address}/");
    let token = || SecretText::plain("token ").and_secret(Secret::named("TOKEN", "value"));
    let mut guarded = sockets()
        .open(Handshake::new(SecretText::plain(url.as_str())).at_most(4))
        .await
        .unwrap();
    assert_eq!(
        guarded.send(token()).await,
        Err(HttpError::new(
            UnansweredKind::Refused,
            &SecretText::plain(url.as_str()),
            "the connection is not secured yet, so no secret is written over it"
        ))
    );
    guarded.send(SecretText::plain("plain")).await.unwrap();
    assert_eq!(heard(&mut guarded).await, Ok(Received::Closed(Some(1009))));
    drop(guarded);
    let mut allowed = sockets()
        .open(Handshake::new(SecretText::plain(url.as_str())).cleartext_allowed())
        .await
        .unwrap();
    allowed.send(token()).await.unwrap();
    assert_eq!(
        heard(&mut allowed).await,
        Ok(Received::Text("hello".to_owned()))
    );
    drop(allowed);
    assert_eq!(server.await.unwrap(), ["plain", "token value"]);
}
