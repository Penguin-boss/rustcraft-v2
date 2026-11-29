use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A Minecraft account backed by an Ely.by session.
///
/// The account record persists to `auth.json`; the access and refresh tokens
/// move to the OS keychain in the Ely.by step, at which point they become
/// `#[serde(skip)]` so they can never be written to a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinecraftAccount {
    pub id: Uuid,
    pub username: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires: DateTime<Utc>,
    /// The server rejected the saved session the entry stays listed but cannot
    /// launch until the user signs in to it again
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed_out: bool,
}

impl MinecraftAccount {
    pub fn needs_sign_in(&self) -> bool {
        self.signed_out
    }

    pub fn is_expired(&self) -> bool {
        self.expires <= Utc::now() + chrono::TimeDelta::seconds(60)
    }
}
