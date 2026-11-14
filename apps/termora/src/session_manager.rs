//! Session manager: tracks multiple terminal sessions (foundation for tabs/panes).

use crate::config::SessionConfig;
use crate::session::TerminalSession;
use anyhow::Result;
use std::collections::HashMap;

pub type SessionId = u64;

#[derive(Default)]
pub struct SessionManager {
    next_id: SessionId,
    sessions: HashMap<SessionId, TerminalSession>,
}

impl SessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self, config: SessionConfig) -> Result<SessionId> {
        let session = TerminalSession::spawn(config)?;
        let id = self.alloc_id();
        self.sessions.insert(id, session);
        Ok(id)
    }

    pub fn get(&self, id: SessionId) -> Option<&TerminalSession> {
        self.sessions.get(&id)
    }

    pub fn get_mut(&mut self, id: SessionId) -> Option<&mut TerminalSession> {
        self.sessions.get_mut(&id)
    }

    pub fn remove(&mut self, id: SessionId) -> Option<TerminalSession> {
        self.sessions.remove(&id)
    }

    pub fn ids(&self) -> impl Iterator<Item = SessionId> + '_ {
        self.sessions.keys().copied()
    }

    pub fn len(&self) -> usize {
        self.sessions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
    }

    fn alloc_id(&mut self) -> SessionId {
        self.next_id = self.next_id.wrapping_add(1);
        if self.next_id == 0 {
            self.next_id = 1;
        }
        while self.sessions.contains_key(&self.next_id) {
            self.next_id = self.next_id.wrapping_add(1);
            if self.next_id == 0 {
                self.next_id = 1;
            }
        }
        self.next_id
    }
}

#[cfg(test)]
mod tests {
    use super::SessionManager;
    use crate::config::SessionConfig;
    use std::time::Duration;

    #[test]
    fn manages_multiple_sessions() {
        let mut mgr = SessionManager::new();
        let cfg = SessionConfig {
            shell: "sh".to_string(),
            args: vec!["-lc".to_string(), "echo one".to_string()],
            ..SessionConfig::default()
        };
        let id1 = mgr.spawn(cfg).expect("spawn 1");
        let cfg2 = SessionConfig {
            shell: "sh".to_string(),
            args: vec!["-lc".to_string(), "echo two".to_string()],
            ..SessionConfig::default()
        };
        let id2 = mgr.spawn(cfg2).expect("spawn 2");
        assert_ne!(id1, id2);
        assert_eq!(mgr.len(), 2);
        {
            let s1 = mgr.get_mut(id1).expect("session 1");
            s1.run_until_exit(Duration::from_secs(5)).expect("run 1");
            let text = s1.engine.visible_text().join("\n");
            assert!(text.contains("one"));
        }
        let _ = mgr.remove(id1);
        assert_eq!(mgr.len(), 1);
        assert!(mgr.get(id2).is_some());
    }
}
