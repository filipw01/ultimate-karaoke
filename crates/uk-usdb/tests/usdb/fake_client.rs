use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use uk_core::songs::{UsdbCatalogEntry, UsdbClient, UsdbError, UsdbSyncProgress, UsdbWatermark};

/// USDB without HTTP, for the tests of what the app does with it.
#[derive(Clone, Default)]
pub struct FakeClient(Arc<Mutex<Usdb>>);

#[derive(Default)]
pub struct Usdb {
    pub logged_in: bool,
    pub rejects_login: bool,
    pub unreachable: bool,
    pub pages: Vec<Vec<UsdbCatalogEntry>>,
    /// The page that never arrives.
    pub stuck_at: Option<usize>,
    pub updated: Vec<UsdbCatalogEntry>,
    pub texts: HashMap<i32, String>,
    /// What was asked: "login host", "all", "updated 20", "text 7".
    pub asked: Vec<String>,
}

impl FakeClient {
    pub fn usdb(&self) -> MutexGuard<'_, Usdb> {
        self.0.lock().unwrap()
    }

    pub fn take_asked(&self) -> Vec<String> {
        std::mem::take(&mut self.usdb().asked)
    }

    fn ask(&self, what: String) -> Result<MutexGuard<'_, Usdb>, UsdbError> {
        let mut usdb = self.usdb();
        usdb.asked.push(what);
        if usdb.unreachable {
            return Err(UsdbError { message: "no route".into(), source: Some("no route".into()) });
        }

        Ok(usdb)
    }
}

impl UsdbClient for FakeClient {
    fn is_logged_in(&self) -> bool {
        self.usdb().logged_in
    }

    async fn login(&self, username: &str, _password: &str) -> Result<bool, UsdbError> {
        let mut usdb = self.ask(format!("login {username}"))?;
        usdb.logged_in = !usdb.rejects_login;
        Ok(usdb.logged_in)
    }

    fn logout(&self) {
        self.usdb().logged_in = false;
    }

    async fn fetch_all_pages(
        &self,
        mut on_page: impl FnMut(Vec<UsdbCatalogEntry>) -> Result<(), UsdbError> + Send,
    ) -> Result<(), UsdbError> {
        let (pages, stuck_at) = {
            let usdb = self.ask("all".into())?;
            (usdb.pages.clone(), usdb.stuck_at)
        };
        for (i, page) in pages.into_iter().enumerate() {
            if stuck_at == Some(i) {
                std::future::pending::<()>().await;
            }

            on_page(page)?;
        }

        Ok(())
    }

    async fn fetch_updated(
        &self,
        watermark: &UsdbWatermark,
        _on_progress: impl FnMut(UsdbSyncProgress) + Send,
    ) -> Result<Vec<UsdbCatalogEntry>, UsdbError> {
        Ok(self.ask(format!("updated {}", watermark.last_mtime))?.updated.clone())
    }

    async fn song_txt(&self, song_id: i32) -> Result<String, UsdbError> {
        let usdb = self.ask(format!("text {song_id}"))?;
        usdb.texts.get(&song_id).cloned().ok_or_else(|| UsdbError { message: "no text".into(), source: None })
    }
}
