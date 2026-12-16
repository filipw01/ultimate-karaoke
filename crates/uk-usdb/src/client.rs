use std::error::Error;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use uk_core::localization::text;
use uk_core::songs::{UsdbCatalogEntry, UsdbClient, UsdbError, UsdbSyncProgress, UsdbWatermark};

use crate::html;

const PAGE_SIZE: usize = 100;
const TIMEOUT: Duration = Duration::from_secs(30);

/// usdb.animux.de: forms posted to a PHP site, which remembers the login with a cookie. When the session has expired, the
/// client logs in again by itself.
pub struct HttpUsdbClient {
    http: reqwest::Client,
    base_url: String,
    session: Mutex<Session>,
    /// Several requests may find the session expired at the same time; one of them logs in.
    renewing: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct Session {
    /// Set while logged in.
    login: Option<Login>,
    /// Counts the logins.
    number: u64,
}

#[derive(Clone)]
struct Login {
    username: String,
    password: String,
}

impl HttpUsdbClient {
    pub fn new() -> Result<Self, UsdbError> {
        Self::at(html::BASE_URL)
    }

    /// Another server with USDB's pages. Tests use this: they must never ask the real site.
    pub fn at(base_url: &str) -> Result<Self, UsdbError> {
        // `ring` lacks post-quantum algorithms, hence "deprecated"; the provider that has them needs cmake to build.
        // An error only says that the app has chosen one already.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::builder()
            .cookie_store(true)
            .timeout(TIMEOUT)
            .user_agent(concat!("UltimateKaraoke/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(request_failed)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            session: Mutex::default(),
            renewing: tokio::sync::Mutex::default(),
        })
    }

    async fn fetch_page(&self, order: &str, direction: &str, start: usize) -> Result<Vec<UsdbCatalogEntry>, UsdbError> {
        let (limit, start) = (PAGE_SIZE.to_string(), start.to_string());
        let form = [("order", order), ("ud", direction), ("limit", &limit), ("start", &start), ("details", "1")];
        Ok(html::parse_song_list(&self.post_logged_in("/index.php?link=list", &form).await?))
    }

    /// Without this, an expired session would look like a short page: the end of the list.
    async fn post_logged_in(&self, path: &str, form: &[(&str, &str)]) -> Result<String, UsdbError> {
        let session = self.session().number;
        let page = self.post(path, form).await?;
        if !html::is_not_logged_in(&page) {
            return Ok(page);
        }

        self.renew(session).await?;
        let page = self.post(path, form).await?;
        if html::is_not_logged_in(&page) {
            self.logout();
            return Err(not_connected());
        }

        Ok(page)
    }

    async fn renew(&self, expired: u64) -> Result<(), UsdbError> {
        let _renewing = self.renewing.lock().await;
        let login = {
            let session = self.session();
            if session.number != expired {
                return Ok(());
            }

            session.login.clone()
        };
        let Login { username, password } = login.ok_or_else(not_connected)?;
        log::info!("The USDB session has expired, logging in again");
        if self.login(&username, &password).await? { Ok(()) } else { Err(login_rejected()) }
    }

    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<String, UsdbError> {
        let response = self.http.post(format!("{}{path}", self.base_url)).form(form).send().await;
        let response = response.and_then(reqwest::Response::error_for_status).map_err(request_failed)?;
        response.text().await.map_err(request_failed)
    }

    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl UsdbClient for HttpUsdbClient {
    fn is_logged_in(&self) -> bool {
        self.session().login.is_some()
    }

    async fn login(&self, username: &str, password: &str) -> Result<bool, UsdbError> {
        let page = self.post("/", &[("user", username), ("pass", password), ("login", "Login")]).await?;
        let accepted = !html::is_login_rejected(&page);
        log::info!("USDB login {}", if accepted { "ok" } else { "rejected" });
        let mut session = self.session();
        session.login = accepted.then(|| Login { username: username.to_owned(), password: password.to_owned() });
        session.number += 1;
        Ok(accepted)
    }

    fn logout(&self) {
        self.session().login = None;
    }

    async fn fetch_all_pages(
        &self,
        mut on_page: impl FnMut(Vec<UsdbCatalogEntry>) -> Result<(), UsdbError> + Send,
    ) -> Result<(), UsdbError> {
        for start in (0..).step_by(PAGE_SIZE) {
            let page = self.fetch_page("id", "asc", start).await?;
            let is_last = page.len() < PAGE_SIZE;
            on_page(page)?;
            if is_last {
                break;
            }
        }

        Ok(())
    }

    async fn fetch_updated(
        &self,
        watermark: &UsdbWatermark,
        mut on_progress: impl FnMut(UsdbSyncProgress) + Send,
    ) -> Result<Vec<UsdbCatalogEntry>, UsdbError> {
        let is_new = |entry: &UsdbCatalogEntry| {
            entry.usdb_mtime > watermark.last_mtime
                || (entry.usdb_mtime == watermark.last_mtime && !watermark.ids.contains(&entry.song_id))
        };
        let mut updated = Vec::new();
        for start in (0..).step_by(PAGE_SIZE) {
            let page = self.fetch_page("lastchange", "desc", start).await?;
            let rows = page.len();
            let known_before = updated.len();
            updated.extend(page.into_iter().filter(is_new));
            on_progress(UsdbSyncProgress { fetched: updated.len() });
            let reached_watermark = updated.len() - known_before < rows;
            if reached_watermark || rows < PAGE_SIZE {
                break;
            }
        }

        Ok(updated)
    }

    async fn song_txt(&self, song_id: i32) -> Result<String, UsdbError> {
        let page = self.post_logged_in(&format!("/index.php?link=gettxt&id={song_id}"), &[("wd", "1")]).await?;
        html::extract_song_txt(&page).ok_or_else(|| {
            let english = "USDB returned no song text for #{0} (deleted, or not logged in)";
            answered(text::format("usdb.no_text", english, &[song_id.into()]))
        })
    }
}

/// An error in what USDB answered. One with a `source` says that there was no (good) answer.
pub(crate) fn answered(message: String) -> UsdbError {
    UsdbError { message, source: None }
}

pub(crate) fn not_connected() -> UsdbError {
    answered(text::get("usdb.not_connected", "Not connected to USDB — connect under Song Sources"))
}

pub(crate) fn login_rejected() -> UsdbError {
    answered(text::get("usdb.login_rejected_sources", "USDB login rejected — check the credentials under Song Sources"))
}

fn request_failed(error: reqwest::Error) -> UsdbError {
    let message = if error.is_timeout() {
        text::get("usdb.timeout", "USDB request timed out")
    } else {
        // "error sending request" only; its innermost cause says what is wrong ("connection refused").
        let mut cause: &dyn Error = &error;
        while let Some(deeper) = cause.source() {
            cause = deeper;
        }

        text::format("usdb.request_failed", "USDB request failed: {0}", &[cause.to_string().as_str().into()])
    };
    UsdbError { message, source: Some(error.into()) }
}
