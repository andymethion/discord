use std::collections::HashMap;
use std::net::SocketAddr;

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
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_vars(std::env::vars().collect())
    }

    pub fn from_vars(vars: HashMap<String, String>) -> Result<Self, String> {
        let bind_addr: SocketAddr = vars
            .get("BIND_ADDR")
            .map(|value| value.parse())
            .transpose()
            .map_err(|error| format!("invalid BIND_ADDR: {error}"))?
            .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 8080)));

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
            .unwrap_or_else(|| vec!["127.0.0.1:19042".to_string()]);
        if scylla_hosts.is_empty() {
            return Err("SCYLLA_HOSTS must contain at least one host".to_string());
        }

        Ok(Self {
            bind_addr,
            database_url: vars.get("DATABASE_URL").cloned().unwrap_or_else(|| {
                "postgres://discord:discord@127.0.0.1:15432/discord".to_string()
            }),
            valkey_url: vars
                .get("VALKEY_URL")
                .cloned()
                .unwrap_or_else(|| "redis://127.0.0.1:16379/0".to_string()),
            scylla_hosts,
            s3_endpoint: vars
                .get("S3_ENDPOINT")
                .cloned()
                .unwrap_or_else(|| "http://127.0.0.1:13900".to_string()),
            s3_region: vars
                .get("S3_REGION")
                .cloned()
                .unwrap_or_else(|| "garage".to_string()),
            s3_bucket: vars
                .get("S3_BUCKET")
                .cloned()
                .unwrap_or_else(|| "attachments".to_string()),
        })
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
            "postgres://discord:discord@127.0.0.1:15432/discord"
        );
        assert_eq!(config.valkey_url, "redis://127.0.0.1:16379/0");
        assert_eq!(config.scylla_hosts, vec!["127.0.0.1:19042"]);
        assert_eq!(config.s3_endpoint, "http://127.0.0.1:13900");
        assert_eq!(config.s3_region, "garage");
        assert_eq!(config.s3_bucket, "attachments");
    }

    #[test]
    fn parses_environment_overrides() {
        let config = Config::from_vars(vars(&[
            ("BIND_ADDR", "0.0.0.0:9000"),
            ("DATABASE_URL", "postgres://db.example.com:5432/app"),
            ("VALKEY_URL", "redis://cache.example.com:6379/2"),
            ("SCYLLA_HOSTS", "scylla1:9042, scylla2:9042"),
            ("S3_ENDPOINT", "https://s3.example.com"),
            ("S3_REGION", "eu-west-3"),
            ("S3_BUCKET", "my-files"),
        ]))
        .unwrap();

        assert_eq!(config.bind_addr, SocketAddr::from(([0, 0, 0, 0], 9000)));
        assert_eq!(config.database_url, "postgres://db.example.com:5432/app");
        assert_eq!(config.valkey_url, "redis://cache.example.com:6379/2");
        assert_eq!(config.scylla_hosts, vec!["scylla1:9042", "scylla2:9042"]);
        assert_eq!(config.s3_endpoint, "https://s3.example.com");
        assert_eq!(config.s3_region, "eu-west-3");
        assert_eq!(config.s3_bucket, "my-files");
    }

    #[test]
    fn rejects_an_invalid_bind_address() {
        let result = Config::from_vars(vars(&[("BIND_ADDR", "not-an-address")]));

        assert!(result.is_err());
    }

    #[test]
    fn rejects_empty_scylla_hosts() {
        let result = Config::from_vars(vars(&[("SCYLLA_HOSTS", " , ")]));

        assert!(result.is_err());
    }
}
