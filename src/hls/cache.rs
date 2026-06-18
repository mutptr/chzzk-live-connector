use dashmap::DashMap;
use std::sync::Arc;

use crate::config::MAX_CDN_CACHE;

#[derive(Clone)]
pub struct CdnCache {
    cache: Arc<DashMap<String, String>>,
}

impl CdnCache {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(DashMap::new()),
        }
    }

    pub fn insert(&self, key: String, value: String) {
        if self.cache.len() >= MAX_CDN_CACHE && !self.cache.contains_key(&key) {
            let evict = self.cache.iter().next().map(|entry| entry.key().clone());
            if let Some(evict) = evict {
                self.cache.remove(&evict);
            }
        }
        self.cache.insert(key, value);
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.cache.get(key).map(|entry| entry.value().clone())
    }
}

impl Default for CdnCache {
    fn default() -> Self {
        Self::new()
    }
}
