use std::collections::HashMap;
use std::net::{SocketAddr, ToSocketAddrs};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid {name} '{value}': {error}")]
    InvalidNumber {
        name: &'static str,
        value: String,
        #[source]
        error: std::num::ParseIntError,
    },
    #[error("invalid SERVER_HOST '{host}' with SERVER_PORT {port}: {error}")]
    InvalidServerAddress {
        host: String,
        port: u16,
        #[source]
        error: std::io::Error,
    },
    #[error("SCYLLA_HOSTS must contain at least one host")]
    EmptyScyllaHosts,
}

/// Server settings, loaded from the environment with local defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub valkey_url: String,
    pub scylla_hosts: Vec<String>,
    pub s3_endpoint: String,
    pub s3_region: String,
    pub s3_bucket: String,
    pub s3_access_key_id: Option<String>,
    pub s3_secret_access_key: Option<String>,
    pub jwt_secret: String,
    pub livekit_api_key: String,
    pub livekit_api_secret: String,
    pub livekit_ws_url: String,
    pub access_token_ttl_seconds: u64,
    pub refresh_token_ttl_seconds: u64,
}

pub fn load_env_file(path: &std::path::Path) {
    let _ = dotenvy::from_path(path);
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        Self::from_vars(std::env::vars().collect())
    }

    pub fn from_vars(vars: HashMap<String, String>) -> Result<Self, ConfigError> {
        let server_host = string(&vars, "SERVER_HOST", "127.0.0.1");
        let server_port = port(&vars, "SERVER_PORT", 8080)?;
        let bind_addr = (server_host.as_str(), server_port)
            .to_socket_addrs()
            .and_then(|mut addrs| {
                addrs.next().ok_or_else(|| {
                    std::io::Error::new(std::io::ErrorKind::AddrNotAvailable, "empty")
                })
            })
            .map_err(|error| ConfigError::InvalidServerAddress {
                host: server_host.clone(),
                port: server_port,
                error,
            })?;

        let postgres_host = string(&vars, "POSTGRES_HOST", "127.0.0.1");
        let postgres_port = port(&vars, "POSTGRES_PORT", 5432)?;
        let postgres_user = string(&vars, "POSTGRES_USER", "discord");
        let postgres_password = string(&vars, "POSTGRES_PASSWORD", "discord");
        let postgres_db = string(&vars, "POSTGRES_DB", "discord");

        let valkey_host = string(&vars, "VALKEY_HOST", "127.0.0.1");
        let valkey_port = port(&vars, "VALKEY_PORT", 6379)?;
        let valkey_db: u32 = number(&vars, "VALKEY_DB", 0)?;

        let scylla_hosts: Vec<String> = vars
            .get("SCYLLA_HOSTS")
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|host| !host.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_else(|| vec!["127.0.0.1:9042".to_string()]);
        if scylla_hosts.is_empty() {
            return Err(ConfigError::EmptyScyllaHosts);
        }

        let s3_scheme = string(&vars, "S3_SCHEME", "http");
        let s3_host = string(&vars, "S3_HOST", "127.0.0.1");
        let s3_port = port(&vars, "S3_PORT", 3900)?;

        Ok(Self {
            bind_addr,
            database_url: format!(
                "postgres://{postgres_user}:{postgres_password}@{postgres_host}:{postgres_port}/{postgres_db}"
            ),
            valkey_url: format!("redis://{valkey_host}:{valkey_port}/{valkey_db}"),
            scylla_hosts,
            s3_endpoint: format!("{s3_scheme}://{s3_host}:{s3_port}"),
            s3_region: string(&vars, "S3_REGION", "garage"),
            s3_bucket: string(&vars, "S3_BUCKET", "attachments"),
            s3_access_key_id: vars
                .get("S3_ACCESS_KEY_ID")
                .filter(|value| !value.is_empty())
                .cloned(),
            s3_secret_access_key: vars
                .get("S3_SECRET_ACCESS_KEY")
                .filter(|value| !value.is_empty())
                .cloned(),
            jwt_secret: string(&vars, "JWT_SECRET", "local-development-secret-change-me"),
            livekit_api_key: string(&vars, "LIVEKIT_API_KEY", "devkey"),
            livekit_api_secret: string(
                &vars,
                "LIVEKIT_API_SECRET",
                "local-development-secret-change-me",
            ),
            livekit_ws_url: string(&vars, "LIVEKIT_WS_URL", "ws://127.0.0.1:7880"),
            access_token_ttl_seconds: number(&vars, "ACCESS_TOKEN_TTL_SECONDS", 900)?,
            refresh_token_ttl_seconds: number(&vars, "REFRESH_TOKEN_TTL_SECONDS", 2_592_000)?,
        })
    }
}

fn string(vars: &HashMap<String, String>, name: &str, default: &str) -> String {
    vars.get(name)
        .cloned()
        .unwrap_or_else(|| default.to_string())
}

fn port(
    vars: &HashMap<String, String>,
    name: &'static str,
    default: u16,
) -> Result<u16, ConfigError> {
    number(vars, name, default)
}

fn number<T>(
    vars: &HashMap<String, String>,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError>
where
    T: std::str::FromStr<Err = std::num::ParseIntError>,
{
    match vars.get(name) {
        Some(value) => value.parse().map_err(|error| ConfigError::InvalidNumber {
            name,
            value: value.clone(),
            error,
        }),
        None => Ok(default),
    }
}

#[cfg(test)]
mod tests {
    use super::Config;
    use std::collections::HashMap;
    use std::net::SocketAddr;

    fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn defaults_match_local_development_services() {
        let config = Config::from_vars(vars(&[])).unwrap();

        assert_eq!(config.bind_addr, SocketAddr::from(([127, 0, 0, 1], 8080)));
        assert_eq!(
            config.database_url,
            "postgres://discord:discord@127.0.0.1:5432/discord"
        );
        assert_eq!(config.valkey_url, "redis://127.0.0.1:6379/0");
        assert_eq!(config.scylla_hosts, vec!["127.0.0.1:9042"]);
        assert_eq!(config.s3_endpoint, "http://127.0.0.1:3900");
        assert_eq!(config.s3_region, "garage");
        assert_eq!(config.s3_bucket, "attachments");
        assert_eq!(config.s3_access_key_id, None);
        assert_eq!(config.s3_secret_access_key, None);
    }

    #[test]
    fn parses_environment_overrides() {
        let config = Config::from_vars(vars(&[
            ("SERVER_HOST", "0.0.0.0"),
            ("SERVER_PORT", "9000"),
            ("POSTGRES_HOST", "db.example.com"),
            ("POSTGRES_PORT", "5433"),
            ("POSTGRES_USER", "app"),
            ("POSTGRES_PASSWORD", "secret"),
            ("POSTGRES_DB", "appdb"),
            ("VALKEY_HOST", "cache.example.com"),
            ("VALKEY_PORT", "6380"),
            ("VALKEY_DB", "2"),
            ("SCYLLA_HOSTS", "scylla1:9042, scylla2:9042"),
            ("S3_SCHEME", "https"),
            ("S3_HOST", "s3.example.com"),
            ("S3_PORT", "8443"),
            ("S3_REGION", "eu-west-3"),
            ("S3_BUCKET", "my-files"),
            ("S3_ACCESS_KEY_ID", "test-key"),
            ("S3_SECRET_ACCESS_KEY", "test-secret"),
        ]))
        .unwrap();

        assert_eq!(config.bind_addr, SocketAddr::from(([0, 0, 0, 0], 9000)));
        assert_eq!(
            config.database_url,
            "postgres://app:secret@db.example.com:5433/appdb"
        );
        assert_eq!(config.valkey_url, "redis://cache.example.com:6380/2");
        assert_eq!(config.scylla_hosts, vec!["scylla1:9042", "scylla2:9042"]);
        assert_eq!(config.s3_endpoint, "https://s3.example.com:8443");
        assert_eq!(config.s3_region, "eu-west-3");
        assert_eq!(config.s3_bucket, "my-files");
        assert_eq!(config.s3_access_key_id.as_deref(), Some("test-key"));
        assert_eq!(config.s3_secret_access_key.as_deref(), Some("test-secret"));
    }

    #[test]
    fn rejects_an_invalid_server_port() {
        let result = Config::from_vars(vars(&[("SERVER_PORT", "not-a-port")]));

        assert!(result.is_err());
    }

    #[test]
    fn loads_variables_from_a_dotenv_file() {
        let path =
            std::env::temp_dir().join(format!("discord-dotenvy-test-{}.env", std::process::id()));
        std::fs::write(&path, "DISCORD_TEST_DOTENVY=from-file\n").unwrap();
        std::env::remove_var("DISCORD_TEST_DOTENVY");

        super::load_env_file(&path);

        assert_eq!(std::env::var("DISCORD_TEST_DOTENVY").unwrap(), "from-file");
        std::env::remove_var("DISCORD_TEST_DOTENVY");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn rejects_empty_scylla_hosts() {
        let result = Config::from_vars(vars(&[("SCYLLA_HOSTS", " , ")]));

        assert!(result.is_err());
    }
}
