use dashmap::DashMap;
use std::{collections::VecDeque, sync::Arc};

use crate::config::MAX_SESSIONS;

#[derive(Clone)]
pub struct SessionManager {
    sessions: Arc<DashMap<String, VecDeque<String>>>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(DashMap::new()),
        }
    }

    pub fn create_tab_id() -> String {
        let bytes: [u8; 16] = rand::random();
        hex::encode(bytes)
    }

    pub fn create_session(&self, tab_id: String) {
        if self.sessions.len() >= MAX_SESSIONS && !self.sessions.contains_key(&tab_id) {
            let evict = self.sessions.iter().next().map(|entry| entry.key().clone());
            if let Some(evict) = evict {
                self.sessions.remove(&evict);
            }
        }
        self.sessions.entry(tab_id).or_default();
    }

    pub fn get_session_mut(
        &self,
        tab_id: &str,
    ) -> Option<dashmap::mapref::one::RefMut<'_, String, VecDeque<String>>> {
        self.sessions.get_mut(tab_id)
    }

    pub fn push_message(&self, tab_id: &str, message: String) -> bool {
        if let Some(mut queue) = self.sessions.get_mut(tab_id) {
            queue.push_back(message);
            true
        } else {
            false
        }
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}
