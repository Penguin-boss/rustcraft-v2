//! authlib-injector is the JVM agent that points Minecraft's session service at
//! Ely.by. It is downloaded once, cached next to the launcher data, and then
//! passed as `-javaagent:<path>=<api>` on every launch.

use std::path::{Path, PathBuf};

use oneclient_common::paths;
use oneclient_net::RequestClient;

/// Pinned so a moved release cannot silently change what the launcher runs.
const DOWNLOAD_URL: &str =
    "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
const MIN_BYTES: u64 = 100 * 1024;

#[must_use]
pub fn javaagent(agent: &Path) -> String {
    let api = oneclient_auth::AUTHLIB_INJECTOR_API;
    format!("-javaagent:{agent}={api}", agent = agent.display())
}

/// Returns the cached agent, downloading it on first use.
///
/// A failure is logged and yields `None` so the game still launches; only
/// online authentication is unavailable until the next successful download.
pub async fn ensure(requester: &RequestClient) -> Option<PathBuf> {
    let path = match paths::authlib_injector_file() {
        Ok(path) => path,
        Err(err) => {
            tracing::warn!("could not resolve the authlib-injector path: {err}");
            return None;
        }
    };

    if is_cached(&path) {
        return Some(path);
    }

    match download(requester, &path).await {
        Ok(()) => {
            tracing::info!(path = %path.display(), "downloaded authlib-injector");
            Some(path)
        }
        Err(err) => {
            tracing::warn!("could not download authlib-injector: {err}");
            None
        }
    }
}

fn is_cached(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.len() >= MIN_BYTES)
        .unwrap_or(false)
}

async fn download(requester: &RequestClient, path: &Path) -> Result<(), String> {
    let response = requester
        .http()
        .get(DOWNLOAD_URL)
        .send()
        .await
        .map_err(|err| err.to_string())?;

    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }

    let bytes = response.bytes().await.map_err(|err| err.to_string())?;
    if (bytes.len() as u64) < MIN_BYTES {
        return Err(format!("downloaded only {} bytes", bytes.len()));
    }

    if let Some(parent) = path.parent() {
        polyio::create_dir_all(parent)
            .await
            .map_err(|err| err.to_string())?;
    }
    polyio::write_atomic(path, &bytes)
        .await
        .map_err(|err| err.to_string())
}
