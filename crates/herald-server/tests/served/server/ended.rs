//! A request that ends before it is whole, and one whose connection ends
//! before its answer.

use std::cell::RefCell;
use std::time::Duration;

use herald_server::{Heard, Limits};
use lunarlight_secret::Secret;
use tokio::sync::Notify;

use super::{Gate, World, asked, limits, listening, named, posted, said};

#[tokio::test]
async fn a_body_that_breaks_off_is_refused() {
    let world = World::new(Gate::default()).await;
    let (listener, address) = listening().await;
    let stop = Notify::new();
    let client = async {
        let answer = asked(
            address,
            b"POST /inbox HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\nno length\r\n",
        )
        .await;
        stop.notify_one();
        answer
    };
    let (answer, ()) = tokio::join!(
        client,
        world.serve(listener, limits(), &|_| {}, stop.notified())
    );
    assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
}

#[tokio::test]
async fn a_round_whose_connection_ends_is_given_up_and_the_next_one_runs() {
    let gate = Gate {
        open: std::sync::Arc::new(Notify::new()),
        gated: true,
    };
    let world = World::new(gate.clone()).await;
    let (listener, address) = listening().await;
    let heard = RefCell::new(Vec::new());
    let stop = Notify::new();
    let secret = Secret::named("HERALD_ROUND_SECRET", "s3cret");
    let brief = Limits {
        held: Duration::from_millis(500),
        secret: Some(&secret),
        ..limits()
    };
    let poll = posted("/round/poll", &[("Authorization", "Bearer s3cret")], b"");
    let client = async {
        let given_up = asked(address, &poll).await;
        let opening = async {
            loop {
                tokio::time::sleep(Duration::from_millis(10)).await;
                gate.open.notify_waiters();
            }
        };
        let ran = tokio::select! {
            ran = asked(address, &poll) => ran,
            () = opening => unreachable!(),
        };
        stop.notify_one();
        (given_up, ran)
    };
    let hear = |told: Heard| heard.borrow_mut().push(named(&told));
    let ((given_up, ran), ()) =
        tokio::join!(client, world.serve(listener, brief, &hear, stop.notified()));
    assert_eq!(given_up, "");
    assert!(ran.starts_with("HTTP/1.1 200 "), "{ran}");
    assert_eq!(said(&heard), ["listening", "polled"]);
}
