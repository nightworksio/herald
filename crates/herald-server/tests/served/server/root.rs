//! `/` and herald's mark over a real connection, with every header herald
//! names (ADR-0141).

use std::net::SocketAddr;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use tokio::sync::Notify;

use super::{Gate, World, limits, listening};

/// The raw answer the server gives `request`.
async fn answered(request: &'static [u8]) -> Vec<u8> {
    let world = World::new(Gate::default()).await;
    let (listener, address) = listening().await;
    let stop = Notify::new();
    let client = async {
        let answer = read(address, request).await;
        stop.notify_one();
        answer
    };
    let (answer, ()) = tokio::join!(
        client,
        world.serve(listener, limits(), &|_| {}, stop.notified())
    );
    answer
}

async fn read(address: SocketAddr, request: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(request).await.unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.unwrap();
    answer
}

#[tokio::test]
async fn the_root_is_herald_s_page_with_its_policy_and_the_mark_is_a_png() {
    let page = String::from_utf8(answered(b"GET / HTTP/1.1\r\nHost: herald.example\r\n\r\n").await)
        .unwrap();
    assert!(page.starts_with("HTTP/1.1 200 OK\r\n"), "{page}");
    assert!(
        page.contains("content-type: text/html; charset=utf-8\r\n"),
        "{page}"
    );
    for (name, value) in herald_pages::FRONT_HEADERS {
        assert!(
            page.contains(&format!("{name}: {value}\r\n")),
            "{name}: {page}"
        );
    }
    assert!(page.contains("href=\"/herald/mark.png\""), "{page}");
    let mark = answered(b"GET /herald/mark.png HTTP/1.1\r\nHost: x\r\n\r\n").await;
    let head = String::from_utf8_lossy(&mark[..mark.len() - herald_pages::MARK_PNG.len()]);
    assert!(head.starts_with("HTTP/1.1 200 OK\r\n"), "{head}");
    assert!(head.contains("content-type: image/png\r\n"), "{head}");
    assert!(
        head.contains("cache-control: public, max-age=86400\r\n"),
        "{head}"
    );
    assert!(mark.ends_with(herald_pages::MARK_PNG));
}
