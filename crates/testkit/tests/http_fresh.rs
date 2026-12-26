//! A server is of one test: a request of an earlier test cannot reach it.
//!
//! One test alone in its binary, so that no other one takes the server in between.

#![cfg(test)]

use gatuno_testkit::{HttpMock, block_on};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[test]
fn a_late_request_to_a_dropped_server_is_not_in_the_record_of_the_next_one() {
    block_on(async {
        let earlier = HttpMock::start().await;
        let mut client = TcpStream::connect(earlier.server().address())
            .await
            .expect("it listens");
        drop(earlier);
        let next = HttpMock::start().await;
        let request = b"GET /late HTTP/1.1\r\nhost: mock\r\nconnection: close\r\n\r\n";
        // The dropped server may have closed the connection already.
        client.write_all(request).await.ok();
        // Until the answer, or the end of the connection.
        client.read_to_end(&mut Vec::new()).await.ok();
        assert_eq!(next.request_count("/late").await, 0);
    })
    .expect("runtime");
}
