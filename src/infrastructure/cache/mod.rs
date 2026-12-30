//! Cache abstraction - in-memory implementation with stats

use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// Statistics for cache operations
#[derive(Debug, Clone, Default)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
    pub sets: u64,
    pub deletes: u64,
    pub clears: u64,
}

/// In-memory cache implementation with statistics
pub struct MemoryCache {
    data: Arc<RwLock<HashMap<String, CacheEntry>>>,
    stats: Arc<RwLock<CacheStats>>,
}

struct CacheEntry {
    value: Vec<u8>,
    expires_at: Option<std::time::Instant>,
}

/// Default cache stats (all zeros)
const DEFAULT_STATS: CacheStats = CacheStats {
    hits: 0,
    misses: 0,
    sets: 0,
    deletes: 0,
    clears: 0,
};

impl MemoryCache {
    pub fn new() -> Self {
        Self {
            data: Arc::new(RwLock::new(HashMap::new())),
            stats: Arc::new(RwLock::new(DEFAULT_STATS)),
        }
    }

    fn is_expired(&self, entry: &CacheEntry) -> bool {
        entry
            .expires_at
            .is_some_and(|exp| std::time::Instant::now() > exp)
    }

    /// Get a value from cache (updates stats)
    pub async fn get<T: DeserializeOwned + Send>(&self, key: &str) -> anyhow::Result<Option<T>> {
        let mut data = self.data.write().await;
        let mut stats = self.stats.write().await;

        if let Some(entry) = data.get(key) {
            if self.is_expired(entry) {
                // Entry expired, remove it and count as miss
                data.remove(key);
                stats.misses += 1;
                return Ok(None);
            }
            stats.hits += 1;
            let value = serde_json::from_slice(&entry.value)?;
            return Ok(Some(value));
        }
        stats.misses += 1;
        Ok(None)
    }

    /// Set a value in cache (updates stats)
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
        let mut stats = self.stats.write().await;
        stats.sets += 1;
        Ok(())
    }

    /// Delete a key from cache (updates stats)
    pub async fn delete(&self, key: &str) -> anyhow::Result<()> {
        let mut data = self.data.write().await;
        let mut stats = self.stats.write().await;
        data.remove(key);
        stats.deletes += 1;
        Ok(())
    }

    /// Check if key exists and is not expired (updates stats)
    pub async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        let mut data = self.data.write().await;
        let mut stats = self.stats.write().await;

        if let Some(entry) = data.get(key) {
            if self.is_expired(entry) {
                data.remove(key);
                stats.misses += 1;
                return Ok(false);
            }
            return Ok(true);
        }
        stats.misses += 1;
        Ok(false)
    }

    /// Clear all cache (updates stats)
    pub async fn clear(&self) -> anyhow::Result<()> {
        let mut data = self.data.write().await;
        let mut stats = self.stats.write().await;
        data.clear();
        stats.clears += 1;
        Ok(())
    }

    /// Get current statistics
    pub async fn get_stats(&self) -> CacheStats {
        self.stats.read().await.clone()
    }

    /// Reset statistics
    pub async fn reset_stats(&self) {
        *self.stats.write().await = DEFAULT_STATS;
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
