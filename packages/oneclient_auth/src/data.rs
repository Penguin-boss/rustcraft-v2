use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A Minecraft account backed by an Ely.by session.
///
/// The account record persists to `auth.json`; the access token, refresh token
/// and client token live in the OS keychain and are deliberately skipped by
/// serde so they can never be written to a file.
#[derive(Clone, Serialize, Deserialize)]
pub struct MinecraftAccount {
    pub id: Uuid,
    pub username: String,
    #[serde(skip)]
    pub access_token: String,
    /// Ely.by has no distinct refresh token; this mirrors `access_token` and is
    /// kept after a sign-out so the next renewal can retry it.
    #[serde(skip)]
    pub refresh_token: String,
    #[serde(skip)]
    pub client_token: String,
    pub expires: DateTime<Utc>,
    /// The server rejected the saved session; the entry stays listed but cannot
    /// launch until the user signs in to it again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_out: bool,
}

/// Tokens must never reach a log line, so the debug form only names the
/// non-secret fields.
impl std::fmt::Debug for MinecraftAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MinecraftAccount")
            .field("id", &self.id)
            .field("username", &self.username)
            .field("expires", &self.expires)
            .field("signed_out", &self.signed_out)
            .finish_non_exhaustive()
    }
}

impl MinecraftAccount {
    pub fn needs_sign_in(&self) -> bool {
        self.signed_out
    }

    pub fn is_expired(&self) -> bool {
        self.expires <= Utc::now() + chrono::TimeDelta::seconds(60)
    }
}
