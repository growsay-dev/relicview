use anyhow::Result;
use reqwest::Client;

use super::http;

use crate::config::ApiConfig;
use crate::models::DropEntry;

/// Client for the public, keyless warframestat.us API.
/// `reqwest::Client` holds a connection pool, so build one and clone it (clones are cheap).
#[derive(Clone)]
pub struct WarframeStatClient {
    http: Client,
    base_url: String,
    resurgence_path: String,
    world_state_path: String,
    warframes_path: String,
    items_path: String,
    images_base_url: String,
}

impl WarframeStatClient {
    pub fn new(cfg: &ApiConfig) -> Result<Self> {
        Ok(Self {
            http: http::client(cfg.timeout_secs)?,
            base_url: cfg.base_url.trim_end_matches('/').to_owned(),
            resurgence_path: cfg.resurgence_path.clone(),
            world_state_path: cfg.world_state_path.clone(),
            warframes_path: cfg.warframes_path.clone(),
            items_path: cfg.items_path.clone(),
            images_base_url: cfg.images_base_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Varzia's Prime Resurgence stock and schedule, as raw JSON (parsed by
    /// [`crate::resurgence::parse`]; kept raw so it can be cached as-is).
    pub async fn vault_trader(&self) -> Result<String> {
        let url = format!("{}{}", self.base_url, self.resurgence_path);
        http::get_text(&self.http, &url, http::MAX_SMALL_BYTES).await
    }

    /// The live game state, as raw JSON (parsed by
    /// [`crate::worldstate::WorldState::parse`]).
    pub async fn world_state_json(&self) -> Result<String> {
        let url = format!("{}{}", self.base_url, self.world_state_path);
        http::get_text(&self.http, &url, http::MAX_SMALL_BYTES).await
    }

    /// Every warframe with its picture names, as raw JSON (about 2 MB; parsed by
    /// [`crate::images::ItemImages::parse`]).
    pub async fn warframes_json(&self) -> Result<String> {
        let url = format!("{}{}", self.base_url, self.warframes_path);
        http::get_text(&self.http, &url, http::MAX_SMALL_BYTES).await
    }

    /// Every item's name, category and picture name, as raw JSON (about 1.5 MB).
    pub async fn items_json(&self) -> Result<String> {
        let url = format!("{}{}", self.base_url, self.items_path);
        http::get_text(&self.http, &url, http::MAX_SMALL_BYTES).await
    }

    /// Download one item picture, e.g. "VoltPrime.png".
    pub async fn image(&self, name: &str) -> Result<Vec<u8>> {
        anyhow::ensure!(
            crate::images::is_safe_image_name(name),
            "unexpected image name `{name}`"
        );
        let url = format!("{}/{name}", self.images_base_url);
        http::get(&self.http, &url, http::MAX_SMALL_BYTES).await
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
        http::get_text(&self.http, &url, http::MAX_SMALL_BYTES).await
    }

    /// Search drop tables by relic, item or mission name, e.g. "Axi A6".
    pub async fn search_drops(&self, query: &str) -> Result<Vec<DropEntry>> {
        let url = format!("{}/drops/search/{}", self.base_url, urlencode(query));
        http::get_json(&self.http, &url, http::MAX_SMALL_BYTES).await
    }
}

/// Minimal percent-encoding for a single path segment.
fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            // '.' is encoded too, so a query of ".." can't become a "go up" path segment.
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'~' => (b as char).to_string(),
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
        assert_eq!(urlencode(".."), "%2E%2E");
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
            world_state_path: String::new(),
            warframes_path: String::new(),
            items_path: String::new(),
            images_base_url: String::new(),
            public_export_index_url: String::new(),
            public_export_base_url: String::new(),
        };
        let drops = WarframeStatClient::new(&cfg)?
            .search_drops("Axi A6")
            .await?;
        assert!(drops.iter().any(|d| d.place == "Axi A6 Relic"));
        Ok(())
    }
}
