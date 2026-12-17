//! Хранилище состояния приложения (JSON, атомарная запись) и операции над ним.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::model::{AppState, Server, Subscription};

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Читает состояние. Битый файл откладывается в `.bak`, чтобы не потерять данные.
    pub fn load(&self) -> AppState {
        let Ok(text) = fs::read_to_string(&self.path) else {
            return AppState::default();
        };
        match serde_json::from_str(&text) {
            Ok(state) => state,
            Err(_) => {
                let _ = fs::rename(&self.path, self.path.with_extension("json.bak"));
                AppState::default()
            }
        }
    }

    pub fn save(&self, state: &AppState) -> Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(state)?)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}

impl AppState {
    pub fn server(&self, id: &str) -> Result<&Server> {
        self.servers
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| Error::ServerNotFound(id.to_string()))
    }

    pub fn selected_server(&self) -> Option<&Server> {
        self.selected.as_deref().and_then(|id| self.server(id).ok())
    }

    /// Добавляет серверы, пропуская дубликаты. Возвращает число добавленных.
    pub fn add_servers(&mut self, servers: Vec<Server>) -> usize {
        let mut added = 0;
        for s in servers {
            if !self.servers.iter().any(|x| x.id == s.id) {
                self.servers.push(s);
                added += 1;
            }
        }
        self.ensure_selection();
        added
    }

    /// Заменяет серверы подписки новым списком. Ручные серверы не трогает.
    pub fn replace_subscription_servers(&mut self, sub_id: &str, servers: Vec<Server>) {
        self.servers.retain(|s| s.sub_id.as_deref() != Some(sub_id));
        self.servers.extend(servers);
        self.ensure_selection();
    }

    pub fn remove_server(&mut self, id: &str) {
        self.servers.retain(|s| s.id != id);
        self.ensure_selection();
    }

    pub fn remove_subscription(&mut self, sub_id: &str) {
        self.subscriptions.retain(|s| s.id != sub_id);
        self.servers.retain(|s| s.sub_id.as_deref() != Some(sub_id));
        self.ensure_selection();
    }

    pub fn upsert_subscription(&mut self, sub: Subscription) {
        match self.subscriptions.iter_mut().find(|s| s.id == sub.id) {
            Some(existing) => *existing = sub,
            None => self.subscriptions.push(sub),
        }
    }

    pub fn select(&mut self, id: &str) -> Result<()> {
        self.server(id)?;
        self.selected = Some(id.to_string());
        Ok(())
    }

    fn ensure_selection(&mut self) {
        let valid = self
            .selected
            .as_deref()
            .is_some_and(|id| self.servers.iter().any(|s| s.id == id));
        if !valid {
            self.selected = self.servers.first().map(|s| s.id.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::parse_link;

    fn srv(host: &str, sub: Option<&str>) -> Server {
        parse_link(&format!("trojan://pw@{host}:443#{host}"), sub.map(String::from)).unwrap()
    }

    #[test]
    fn selection_follows_changes() {
        let mut st = AppState::default();
        assert_eq!(st.add_servers(vec![srv("a.com", None), srv("a.com", None), srv("b.com", Some("s"))]), 2);
        assert_eq!(st.selected_server().unwrap().host, "a.com");
        st.remove_server(&st.servers[0].id.clone());
        assert_eq!(st.selected_server().unwrap().host, "b.com");
        st.replace_subscription_servers("s", vec![srv("c.com", Some("s"))]);
        assert_eq!(st.servers.len(), 1);
        assert_eq!(st.selected_server().unwrap().host, "c.com");
        st.remove_subscription("s");
        assert!(st.selected.is_none());
        assert!(st.select("nope").is_err());
    }

    #[test]
    fn save_load_and_corruption() {
        let dir = std::env::temp_dir().join(format!("aegis-test-{}", crate::singbox::random_secret()));
        let store = Store::new(dir.join("state.json"));
        let mut st = AppState::default();
        st.add_servers(vec![srv("a.com", None)]);
        st.killswitch_engaged = true;
        store.save(&st).unwrap();
        assert_eq!(store.load(), st);

        fs::write(store.path(), "{ broken").unwrap();
        assert_eq!(store.load(), AppState::default());
        assert!(dir.join("state.json.bak").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
