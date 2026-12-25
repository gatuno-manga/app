//! A server that goes away and comes back at the same address.

#![cfg(test)]

use gatuno_testkit::{HttpMock, RefusedPort, block_on};
use tokio::net::TcpStream;

#[test]
fn a_stopped_server_refuses_connections_until_it_starts_again_on_its_port() {
    block_on(async {
        let port = RefusedPort::bind().expect("port");
        let address = port.addr();
        let server = HttpMock::start_on(port).await.expect("start");
        // An open connection does not keep the port.
        let _open = TcpStream::connect(address).await.expect("it listens");
        let port = server.stop().await.expect("stop");
        assert_eq!(port.addr(), address);
        let refused = TcpStream::connect(address).await.expect_err("refused");
        assert_eq!(refused.kind(), std::io::ErrorKind::ConnectionRefused);
        let _again = HttpMock::start_on(port).await.expect("start again");
        TcpStream::connect(address).await.expect("it listens");
    })
    .expect("runtime");
}
