use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

/// Smoke test for the local LiveKit media server (task 12a): the HTTP
/// signaling port must answer. Run with `podman compose up -d livekit` first.
#[test]
#[ignore = "requires a running LiveKit server (podman compose up -d livekit)"]
fn livekit_http_port_answers() {
    let host_port = std::env::var("TEST_LIVEKIT_HTTP_PORT").unwrap_or_else(|_| "7880".to_string());
    let address = format!("127.0.0.1:{host_port}");
    let mut stream = TcpStream::connect(&address)
        .unwrap_or_else(|error| panic!("cannot connect to LiveKit at {address}: {error}"));
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(
        response.starts_with("HTTP/"),
        "expected an HTTP response from LiveKit, got: {response:.80}"
    );
}
