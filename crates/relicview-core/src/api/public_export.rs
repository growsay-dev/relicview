//! Digital Extremes' "Public Export": official game data files, such as every crafting
//! recipe (`ExportRecipes`) and the in-game names of resources (`ExportResources`).
//!
//! The files are found through an index, `index_en.txt.lzma`: an LZMA-compressed list of
//! file names with a version hash ("ExportRecipes_en.json!00_pMwi..."), which is also the
//! file's address under the base URL.

use std::io::Cursor;

use anyhow::{Context, Result, bail};
use reqwest::Client;

use super::http;
use crate::config::ApiConfig;

/// The index is under a kilobyte today; refuse to unpack one that claims to be huge.
const MAX_INDEX_BYTES: u64 = 1024 * 1024;

#[derive(Clone)]
pub struct PublicExportClient {
    http: Client,
    index_url: String,
    base_url: String,
}

/// The current file names (with their version hashes) from the index.
pub struct ExportIndex {
    files: Vec<String>,
}

impl PublicExportClient {
    pub fn new(cfg: &ApiConfig) -> Result<Self> {
        Ok(Self {
            http: http::client(cfg.download_timeout_secs)?,
            index_url: cfg.public_export_index_url.clone(),
            base_url: cfg.public_export_base_url.trim_end_matches('/').to_owned(),
        })
    }

    pub async fn index(&self) -> Result<ExportIndex> {
        let compressed = http::get(&self.http, &self.index_url, 64 * 1024).await?;
        let text = String::from_utf8(unpack_lzma(&compressed)?)?;
        let files = text.lines().map(|line| line.trim().to_owned()).collect();
        Ok(ExportIndex { files })
    }

    /// Download one export file, e.g. "ExportRecipes_en.json", as text.
    pub async fn file(&self, index: &ExportIndex, name: &str) -> Result<String> {
        let versioned = index
            .files
            .iter()
            .find(|f| f.split('!').next() == Some(name))
            .with_context(|| format!("the export index doesn't list {name}"))?;
        let url = format!("{}/{versioned}", self.base_url);
        http::get_text(&self.http, &url, http::MAX_SMALL_BYTES).await
    }
}

/// Unpack an LZMA ("lzma-alone") file. Its header gives the unpacked size, which is
/// checked first, so a damaged or hostile file can't fill memory.
fn unpack_lzma(compressed: &[u8]) -> Result<Vec<u8>> {
    // Header: 5 bytes of settings, then the unpacked size as 8 little-endian bytes.
    let Some(size_bytes) = compressed.get(5..13) else {
        bail!("the export index is too short");
    };
    let unpacked_size = u64::from_le_bytes(size_bytes.try_into()?);
    if unpacked_size > MAX_INDEX_BYTES {
        bail!("the export index is too large ({unpacked_size} bytes, or of unknown size)");
    }
    let mut unpacked = Vec::new();
    lzma_rs::lzma_decompress(&mut Cursor::new(compressed), &mut unpacked)
        .map_err(|e| anyhow::anyhow!("couldn't unpack the export index: {e:?}"))?;
    Ok(unpacked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_lzma_and_refuses_huge_sizes() {
        let text = b"ExportRecipes_en.json!00_abc\r\nExportResources_en.json!00_def\r\n";
        // Like Digital Extremes' index, with the unpacked size in the header.
        let options = lzma_rs::compress::Options {
            unpacked_size: lzma_rs::compress::UnpackedSize::WriteToHeader(Some(text.len() as u64)),
        };
        let mut compressed = Vec::new();
        lzma_rs::lzma_compress_with_options(&mut Cursor::new(&text[..]), &mut compressed, &options)
            .unwrap();
        assert_eq!(unpack_lzma(&compressed).unwrap(), text);

        // An "unknown" size (all ones) is refused before unpacking.
        compressed[5..13].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(unpack_lzma(&compressed).is_err());
    }
}
