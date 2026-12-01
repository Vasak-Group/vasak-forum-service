use figment::providers::{Env, Format, Toml};
use figment::Figment;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub database: DatabaseConfig,
    pub jwt: JwtConfig,
    pub redis: RedisConfig,
    pub cors: CorsConfig,
    pub rate_limit: RateLimitConfig,
    pub email: EmailConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub workers: usize,
}

impl ServerConfig {
    pub fn address(&self) -> SocketAddr {
        format!("{}:{}", self.host, self.port)
            .parse()
            .expect("Invalid socket address")
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout: u64,
    pub idle_timeout: u64,
    pub max_lifetime: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct JwtConfig {
    pub secret: String,
    pub access_token_ttl_minutes: i64,
    pub refresh_token_ttl_days: i64,
    pub issuer: String,
    pub audience: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct RedisConfig {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default = "default_max_connections")]
    pub max_connections: u32,
}

fn default_max_connections() -> u32 {
    10
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
    pub allowed_methods: Vec<String>,
    pub allowed_headers: Vec<String>,
    pub allow_credentials: bool,
    pub max_age: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RateLimitConfig {
    pub requests_per_minute: u32,
    pub burst: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EmailConfig {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub from_address: String,
    pub from_name: String,
    pub base_url: String,
}

impl AppConfig {
    pub fn load() -> anyhow::Result<Self> {
        dotenvy::dotenv().ok();
        let config_dir = std::env::var("CONFIG_DIR").unwrap_or_else(|_| "./config".to_string());
        let env = std::env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());

        // split: APP_DATABASE__URL pisa database.url, no un campo database__url
        let figment = Figment::new()
            .merge(Toml::file(PathBuf::from(&config_dir).join("default.toml")))
            .merge(Toml::file(
                PathBuf::from(&config_dir).join(format!("{}.toml", env)),
            ))
            .merge(Env::prefixed("APP_").global().split("__"));

        Ok(figment.extract()?)
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 3000,
                workers: num_cpus::get(),
            },
            database: DatabaseConfig {
                url: "postgres://postgres:postgres@localhost:5432/vasak_forum".to_string(),
                max_connections: 20,
                min_connections: 5,
                acquire_timeout: 30,
                idle_timeout: 600,
                max_lifetime: 3600,
            },
            jwt: JwtConfig {
                secret: "change-me-in-production".to_string(),
                access_token_ttl_minutes: 15,
                refresh_token_ttl_days: 30,
                issuer: "vasak-forum-service".to_string(),
                audience: "vasak-forum-web".to_string(),
            },
            redis: RedisConfig::default(),
            cors: CorsConfig {
                allowed_origins: vec!["http://localhost:5173".to_string()],
                allowed_methods: vec!["GET", "POST", "PUT", "DELETE", "OPTIONS"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                allowed_headers: vec!["Authorization", "Content-Type", "X-Requested-With"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                allow_credentials: true,
                max_age: 86400,
            },
            rate_limit: RateLimitConfig {
                requests_per_minute: 60,
                burst: 10,
            },
            email: EmailConfig {
                smtp_host: "localhost".to_string(),
                smtp_port: 1025,
                smtp_username: "".to_string(),
                smtp_password: "".to_string(),
                from_address: "noreply@vasakos.org".to_string(),
                from_name: "VasakOS Forum".to_string(),
                base_url: "http://localhost:5173".to_string(),
            },
        }
    }
}
