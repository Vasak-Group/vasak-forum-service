//! Configuration loading for the authentication module.

use crate::domain::{DatabaseConfig, JwtConfig, RedisConfig, ServerConfig};
use anyhow::Result;
use config::{Config, Environment, File};
use std::path::Path;

const DEFAULT_AUTH_TOML_STR: &str = include_str!("default_auth.toml");

/// Load authentication configuration from files and environment
pub fn load_auth_config(
    config_dir: Option<&Path>,
) -> Result<(JwtConfig, DatabaseConfig, RedisConfig, ServerConfig)> {
    let mut builder = Config::builder();

    // Default config
    builder = builder.add_source(File::from_str(
        DEFAULT_AUTH_TOML_STR,
        config::FileFormat::Toml,
    ));

    // External config directory (for production overrides)
    if let Some(dir) = config_dir {
        let auth_file = dir.join("auth.toml");
        if auth_file.exists() {
            builder = builder.add_source(File::from(auth_file));
        }
    }

    // Environment variables with APP_AUTH__ prefix
    builder = builder.add_source(
        Environment::with_prefix("APP_AUTH")
            .separator("__")
            .try_parsing(true),
    );

    let config = builder.build()?;

    let jwt: JwtConfig = config.get("jwt")?;
    let database: DatabaseConfig = config.get("database")?;
    let redis: RedisConfig = config.get("redis")?;
    let server: ServerConfig = config.get("server")?;

    Ok((jwt, database, redis, server))
}

/// Default authentication configuration as TOML string
pub const DEFAULT_AUTH_TOML: &str = r#"
[jwt]
secret = "change-me-in-production-use-a-secure-random-string"
issuer = "vasakos"
audience = "vasakos-forum"
access_token_ttl_minutes = 30
refresh_token_ttl_days = 30

[database]
url = "postgres://postgres:changeme@localhost:5432/vasak_forum"
max_connections = 20
min_connections = 5
acquire_timeout = 30
idle_timeout = 600
max_lifetime = 1800

[redis]
url = "redis://localhost:6379"

[server]
host = "0.0.0.0"
port = 3000
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_load_default_config() {
        let (jwt, database, redis, server) =
            load_auth_config(None).expect("Failed to load default config");
        assert_eq!(jwt.issuer, "vasakos");
        assert_eq!(
            database.url,
            "postgres://postgres:changeme@localhost:5432/vasak_forum"
        );
        assert_eq!(redis.url, "redis://localhost:6379");
        assert_eq!(server.host, "0.0.0.0");
        assert_eq!(server.port, 3000);
    }

    #[test]
    fn test_load_from_file() {
        let dir = tempdir().unwrap();
        let config_path = dir.path().join("auth.toml");
        fs::write(
            &config_path,
            r#"
[jwt]
secret = "custom-secret"
"#,
        )
        .unwrap();

        let (jwt, database, _redis, _server) =
            load_auth_config(Some(dir.path())).expect("Failed to load config from file");
        assert_eq!(jwt.secret, "custom-secret"); // Overridden
        assert_eq!(
            database.url,
            "postgres://postgres:changeme@localhost:5432/vasak_forum"
        ); // From defaults
    }
}
