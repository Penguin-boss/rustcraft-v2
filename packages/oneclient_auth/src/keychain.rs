//! Credentials live in the OS keychain, never in `auth.json`.
//!
//! Windows uses the Credential Manager through the `keyring` crate. Other
//! targets (not shipped by Rustcraft today) fall back to the crate's in-memory
//! store, so tokens are still never written to disk.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AuthError, AuthResult};

// Changing this invalidates every previously saved session: accounts stored
// under the old service name will show as signed out and must sign in again.
const SERVICE: &str = "org.rustcraft.Rustcraft";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Secrets {
    pub access_token: String,
    pub refresh_token: String,
    pub client_token: String,
}

fn entry(id: Uuid) -> AuthResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, &id.to_string())
        .map_err(|err| AuthError::Keychain(err.to_string()))
}

pub(crate) fn store(id: Uuid, secrets: &Secrets) -> AuthResult<()> {
    let encoded = serde_json::to_string(secrets)
        .map_err(|err| AuthError::Malformed(format!("could not encode keychain entry: {err}")))?;

    entry(id)?
        .set_password(&encoded)
        .map_err(|err| AuthError::Keychain(err.to_string()))
}

pub(crate) fn load(id: Uuid) -> AuthResult<Option<Secrets>> {
    match entry(id)?.get_password() {
        Ok(encoded) => serde_json::from_str(&encoded).map(Some).map_err(|err| {
            AuthError::Malformed(format!("could not decode keychain entry: {err}"))
        }),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AuthError::Keychain(err.to_string())),
    }
}

pub(crate) fn delete(id: Uuid) -> AuthResult<()> {
    match entry(id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(AuthError::Keychain(err.to_string())),
    }
}
