//! The status page over a real connection: the proxy's header is read
//! only from the address the connection came from (ADR-0099).

use tokio::sync::Notify;

use super::{Gate, World, asked, config_with, limits, listening};

/// What the server serving the status page through a proxy at `proxy`
/// answers a request for it from this machine.
async fn status_page_through(proxy: &str) -> String {
    let world = World::with(
        config_with(&format!(
            "[status]\nserve = true\naccess = \"proxy\"\n[status.proxy]\nheader = \"X-Forwarded-User\"\nfrom = [\"{proxy}\"]\n"
        )),
        Gate::default(),
    )
    .await;
    let (listener, address) = listening().await;
    let stop = Notify::new();
    let client = async {
        let answer = asked(
            address,
            b"GET /herald/status HTTP/1.1\r\nHost: x\r\nX-Forwarded-User: ada\r\n\r\n",
        )
        .await;
        stop.notify_one();
        answer
    };
    let (answer, ()) = tokio::join!(
        client,
        world.serve(listener, limits(), &|_| {}, stop.notified())
    );
    answer
}

#[tokio::test]
async fn the_status_page_reads_the_proxy_s_header_only_from_the_address_a_connection_came_from() {
    let shown = status_page_through("127.0.0.1").await;
    assert!(shown.starts_with("HTTP/1.1 200 OK\r\n"), "{shown}");
    assert!(shown.contains("<h1>herald status</h1>"), "{shown}");
    let refused = status_page_through("10.0.0.2").await;
    assert!(
        refused.starts_with("HTTP/1.1 403 Forbidden\r\n"),
        "{refused}"
    );
}
