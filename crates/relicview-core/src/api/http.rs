//! Shared HTTP setup: every request goes over HTTPS, with timeouts and a cap on how much
//! a response may contain, so a misbehaving server can't make the app hang or exhaust
//! memory.

use std::time::Duration;

use anyhow::{Result, bail};
use reqwest::{Client, redirect};

/// Cap for the full drop-table dump (about 7 MB today).
pub const MAX_DUMP_BYTES: usize = 64 * 1024 * 1024;
/// Cap for every other response (search results, Resurgence data: kilobytes today).
pub const MAX_SMALL_BYTES: usize = 8 * 1024 * 1024;

pub fn client(timeout_secs: u64) -> Result<Client> {
    Ok(Client::builder()
        .user_agent(concat!(
            env!("CARGO_PKG_NAME"),
            "/",
            env!("CARGO_PKG_VERSION")
        ))
        // Refuse plain http, including redirects to it.
        .https_only(true)
        .redirect(redirect::Policy::limited(5))
        .connect_timeout(Duration::from_secs(timeout_secs.min(15)))
        .timeout(Duration::from_secs(timeout_secs))
        .build()?)
}

/// GET `url` and return the body, failing on an error status or a body over `max` bytes.
pub async fn get(http: &Client, url: &str, max: usize) -> Result<Vec<u8>> {
    let mut resp = http.get(url).send().await?.error_for_status()?;
    if resp.content_length().is_some_and(|n| n > max as u64) {
        bail!("response from {url} is too large");
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if body.len() + chunk.len() > max {
            bail!("response from {url} is too large");
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

pub async fn get_text(http: &Client, url: &str, max: usize) -> Result<String> {
    Ok(String::from_utf8(get(http, url, max).await?)?)
}

pub async fn get_json<T: serde::de::DeserializeOwned>(
    http: &Client,
    url: &str,
    max: usize,
) -> Result<T> {
    Ok(serde_json::from_slice(&get(http, url, max).await?)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn refuses_plain_http() {
        // Rejected before any connection is made, so this needs no network.
        let err = get(&client(5).unwrap(), "http://example.invalid/", 10)
            .await
            .unwrap_err();
        assert!(
            format!("{err:#}").to_lowercase().contains("scheme"),
            "{err:#}"
        );
    }
}
