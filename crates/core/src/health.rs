use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
}

#[derive(Debug, Error)]
pub enum HealthError {
    #[error("only http:// server URLs are supported for now")]
    UnsupportedScheme,
    #[error("server address '{0}' did not resolve")]
    UnresolvedAddress(String),
    #[error("health check io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("malformed health response")]
    MalformedResponse,
    #[error("health endpoint returned: {0}")]
    UnexpectedStatus(String),
    #[error("invalid health response: {0}")]
    InvalidBody(#[from] serde_json::Error),
}

/// Check `GET {base_url}/health` on a local or plain-HTTP server.
pub fn check_health(base_url: &str) -> Result<HealthResponse, HealthError> {
    let (authority, path) = parse_base_url(base_url)?;
    let address = authority
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| HealthError::UnresolvedAddress(authority.clone()))?;

    let mut stream = TcpStream::connect_timeout(&address, Duration::from_millis(500))?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    stream.set_write_timeout(Some(Duration::from_millis(500)))?;

    let request = format!("GET {path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes())?;

    let mut raw = String::new();
    stream.read_to_string(&mut raw)?;

    let (head, body) = raw
        .split_once("\r\n\r\n")
        .ok_or(HealthError::MalformedResponse)?;
    if !head.starts_with("HTTP/1.0 200") && !head.starts_with("HTTP/1.1 200") {
        return Err(HealthError::UnexpectedStatus(
            head.lines().next().unwrap_or_default().to_string(),
        ));
    }

    Ok(serde_json::from_str(body)?)
}

fn parse_base_url(base_url: &str) -> Result<(String, String), HealthError> {
    let rest = base_url
        .strip_prefix("http://")
        .ok_or(HealthError::UnsupportedScheme)?;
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
