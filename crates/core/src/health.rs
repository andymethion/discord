use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
}

/// Check `GET {base_url}/health` on a local or plain-HTTP server.
pub fn check_health(base_url: &str) -> Result<HealthResponse, String> {
    let (authority, path) = parse_base_url(base_url)?;
    let mut address = authority
        .to_socket_addrs()
        .map_err(|error| format!("invalid server address: {error}"))?
        .next()
        .ok_or_else(|| "server address did not resolve".to_string())?;

    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500))
        .map_err(|error| format!("connect to server: {error}"))?;
    let _ = &mut address;
    stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_millis(500)))
        .map_err(|error| error.to_string())?;

    let request = format!("GET {path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(request.as_bytes())
        .map_err(|error| format!("send health request: {error}"))?;

    let mut raw = String::new();
    stream
        .read_to_string(&mut raw)
        .map_err(|error| format!("read health response: {error}"))?;

    let (head, body) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| "malformed health response".to_string())?;
    if !head.starts_with("HTTP/1.0 200") && !head.starts_with("HTTP/1.1 200") {
        return Err(format!(
            "health endpoint returned: {}",
            head.lines().next().unwrap_or_default()
        ));
    }

    serde_json::from_str(body).map_err(|error| format!("invalid health response: {error}"))
}

fn parse_base_url(base_url: &str) -> Result<(String, String), String> {
    let rest = base_url
        .strip_prefix("http://")
        .ok_or_else(|| "only http:// server URLs are supported for now".to_string())?;
    let rest = rest.trim_end_matches('/');
    match rest.find('/') {
        Some(index) => Ok((
            rest[..index].to_string(),
            format!("{}/health", &rest[index..]),
        )),
        None => Ok((rest.to_string(), "/health".to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::check_health;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn spawn_health_server(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buffer = [0u8; 1024];
                let _ = stream.read(&mut buffer);
                let response = format!(
                    "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn check_health_returns_ok_status() {
        let base_url = spawn_health_server(r#"{"status":"ok"}"#);

        let response = check_health(&base_url).unwrap();

        assert_eq!(response.status, "ok");
    }

    #[test]
    fn check_health_reports_an_unreachable_server() {
        let result = check_health("http://127.0.0.1:1");

        assert!(result.is_err());
    }
}
