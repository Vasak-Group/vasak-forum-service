//! Cache abstraction with in-memory implementation (Redis optional via feature)

use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// In-memory cache implementation
pub struct MemoryCache {
    data: Arc<RwLock<HashMap<String, CacheEntry>>>,
}

struct CacheEntry {
    value: Vec<u8>,
    expires_at: Option<std::time::Instant>,
}

impl MemoryCache {
    pub fn new() -> Self {
        Self {
            data: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    fn is_expired(&self, entry: &CacheEntry) -> bool {
        entry
            .expires_at
            .map_or(false, |exp| std::time::Instant::now() > exp)
    }

    /// Get a value from cache
    pub async fn get<T: DeserializeOwned + Send>(&self, key: &str) -> anyhow::Result<Option<T>> {
        let data = self.data.read().await;
        if let Some(entry) = data.get(key) {
            if self.is_expired(entry) {
                return Ok(None);
            }
            let value = serde_json::from_slice(&entry.value)?;
            return Ok(Some(value));
        }
        Ok(None)
    }

    /// Set a value in cache
    pub async fn set<T: Serialize + Send>(
        &self,
        key: &str,
        value: &T,
        ttl: Duration,
    ) -> anyhow::Result<()> {
        let bytes = serde_json::to_vec(value)?;
        let expires_at = if ttl.as_secs() > 0 {
            Some(std::time::Instant::now() + ttl)
        } else {
            None
        };
        let mut data = self.data.write().await;
        data.insert(
            key.to_string(),
            CacheEntry {
                value: bytes,
                expires_at,
            },
        );
        Ok(())
    }

    /// Delete a key from cache
    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let mut data = self.data.write().await;
        data.remove(key);
        Ok(())
    }

    /// Check if key exists and is not expired
    pub async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        let data = self.data.read().await;
        if let Some(entry) = data.get(key) {
            if self.is_expired(entry) {
                return Ok(false);
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Clear all cache
    pub async fn clear(&self) -> anyhow::Result<()> {
        let mut data = self.data.write().await;
        data.clear();
        Ok(())
    }
}

impl Default for MemoryCache {
    fn default() -> Self {
        Self::new()
    }
}

/// Redis cache implementation (enabled with `redis-cache` feature)
#[cfg(feature = "redis-cache")]
pub mod redis_cache {
    use super::*;
    use redis::{aio::MultiplexedConnection, Client, Commands};
    use std::time::Duration;

    pub struct RedisCache {
        conn: MultiplexedConnection,
    }

    impl RedisCache {
        pub async fn new(url: &str, max_connections: u32) -> anyhow::Result<Self> {
            let client = Client::open(url)?;
            let conn = client.get_multiplexed_async_connection().await?;
            Ok(Self { conn })
        }

        pub async fn get<T: DeserializeOwned + Send>(
            &self,
            key: &str,
        ) -> anyhow::Result<Option<T>> {
            let mut conn = self.conn.clone();
            let value: Option<Vec<u8>> = conn.get(key).await?;
            if let Some(bytes) = value {
                Ok(Some(serde_json::from_slice(&bytes)?))
            } else {
                Ok(None)
            }
        }

        pub async fn set<T: Serialize + Send>(
            &self,
            key: &str,
            value: &T,
            ttl: Duration,
        ) -> anyhow::Result<()> {
            let mut conn = self.conn.clone();
            let json = serde_json::to_vec(value)?;
            if ttl.as_secs() > 0 {
                conn.set_ex(key, json, ttl.as_secs() as usize).await?;
            } else {
                conn.set(key, json).await?;
            }
            Ok(())
        }

        pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
            let mut conn = self.conn.clone();
            conn.del(key).await?;
            Ok(())
        }

        pub async fn exists(&self, key: &str) -> anyhow::Result<bool> {
            let mut conn = self.conn.clone();
            let exists: bool = conn.exists(key).await?;
            Ok(exists)
        }

        pub async fn clear(&self) -> anyhow::Result<()> {
            Ok(())
        }
    }
}

/// Cache factory - creates the appropriate backend based on configuration
pub async fn create_cache(redis_url: Option<String>) -> anyhow::Result<Arc<MemoryCache>> {
    if let Some(url) = redis_url {
        if !url.trim().is_empty() {
            #[cfg(feature = "redis-cache")]
            {
                let cache = redis_cache::RedisCache::new(&url, 10).await?;
                // Note: RedisCache doesn't implement the same trait, so we'd need a wrapper
                // For now, fall back to memory cache
                tracing::warn!(
                    "Redis URL provided but RedisCache not fully integrated, using memory cache"
                );
            }
            #[cfg(not(feature = "redis-cache"))]
            {
                tracing::warn!(
                    "Redis URL provided but redis-cache feature not enabled, using memory cache"
                );
            }
        }
    }

    Ok(Arc::new(MemoryCache::new()))
}
