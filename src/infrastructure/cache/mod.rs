//! Cache abstraction - in-memory implementation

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

/// Cache factory - always uses memory cache
pub async fn create_cache(_redis_url: Option<String>) -> anyhow::Result<Arc<MemoryCache>> {
    Ok(Arc::new(MemoryCache::new()))
}