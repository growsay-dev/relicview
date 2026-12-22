use std::time::Duration;

use anyhow::Result;
use reqwest::Client;

use crate::config::ApiConfig;
use crate::models::DropEntry;

/// Client for the public, keyless warframestat.us API.
/// `reqwest::Client` holds a connection pool, so build one and clone it (clones are cheap).
#[derive(Clone)]
pub struct WarframeStatClient {
    http: Client,
    base_url: String,
    resurgence_path: String,
}

impl WarframeStatClient {
    pub fn new(cfg: &ApiConfig) -> Result<Self> {
        let http = Client::builder()
            .user_agent(concat!(
                env!("CARGO_PKG_NAME"),
                "/",
                env!("CARGO_PKG_VERSION")
            ))
            .timeout(Duration::from_secs(cfg.timeout_secs))
            .build()?;
        Ok(Self {
            http,
            base_url: cfg.base_url.trim_end_matches('/').to_owned(),
            resurgence_path: cfg.resurgence_path.clone(),
        })
    }

    /// Varzia's Prime Resurgence stock and schedule, as raw JSON (parsed by
    /// [`crate::resurgence::parse`]; kept raw so it can be cached as-is).
    pub async fn vault_trader(&self) -> Result<String> {
        let url = format!("{}{}", self.base_url, self.resurgence_path);
        Ok(self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?)
    }

    /// Items whose internal name (`uniqueName`) contains `term`, as raw JSON. Used to find
    /// which real relics Varzia's Resurgence relics are.
    pub async fn items_by_unique_name(&self, term: &str) -> Result<String> {
        // Terms come from internal names (letters and digits), so no URL escaping needed.
        anyhow::ensure!(
            !term.is_empty() && term.chars().all(|c| c.is_ascii_alphanumeric()),
            "unexpected item search term `{term}`"
        );
        let url = format!("{}/items/search/{term}?by=uniqueName", self.base_url);
        Ok(self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?)
    }

    /// Search drop tables by relic, item or mission name, e.g. "Axi A6".
    pub async fn search_drops(&self, query: &str) -> Result<Vec<DropEntry>> {
        let url = format!("{}/drops/search/{}", self.base_url, urlencode(query));
        let drops = self
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .json::<Vec<DropEntry>>()
            .await?;
        Ok(drops)
    }
}

/// Minimal percent-encoding for a single path segment.
fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_spaces_and_symbols() {
        assert_eq!(urlencode("Axi A6"), "Axi%20A6");
        assert_eq!(urlencode("a/b"), "a%2Fb");
    }

    /// Hits the real API, so it's skipped by default. Run with `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn live_search() -> Result<()> {
        let cfg = ApiConfig {
            base_url: "https://api.warframestat.us".into(),
            timeout_secs: 15,
            drops_base_url: String::new(),
            download_timeout_secs: 0,
            resurgence_path: String::new(),
        };
        let drops = WarframeStatClient::new(&cfg)?
            .search_drops("Axi A6")
            .await?;
        assert!(drops.iter().any(|d| d.place == "Axi A6 Relic"));
        Ok(())
    }
}
