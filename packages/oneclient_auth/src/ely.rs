//! Ely.by's Yggdrasil-compatible auth server.
//!
//! Ely.by has no separate refresh token: the value returned as `accessToken`
//! is refreshed by presenting it to `/auth/refresh`. We keep it in both token
//! slots so a rejected session can be retried without re-entering a password.
//!
//! Two-factor accounts append the one-time code to the password, separated by
//! a colon (`password:123456`), as documented by Ely.by.

use std::time::Duration;

use serde::Deserialize;
use uuid::Uuid;

use crate::error::{AuthError, AuthResult};

pub const AUTH_BASE: &str = "https://authserver.ely.by/auth";
/// Passed to authlib-injector so the game resolves sessions against Ely.by.
pub const AUTHLIB_INJECTOR_API: &str = "https://authserver.ely.by/api/authlib-injector";
pub const SKIN_BASE: &str = "https://skinsystem.ely.by/skin";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

/// A signed-in Ely.by session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElySession {
    pub id: Uuid,
    pub username: String,
    pub access_token: String,
    pub client_token: String,
}

#[derive(Debug, Deserialize)]
struct Profile {
    id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthenticateResponse {
    access_token: String,
    #[serde(default)]
    client_token: Option<String>,
    #[serde(default)]
    selected_profile: Option<Profile>,
    #[serde(default)]
    available_profiles: Vec<Profile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorResponse {
    error: String,
    #[serde(default)]
    error_message: Option<String>,
    #[serde(default)]
    cause: Option<String>,
}

/// The skin texture Ely.by serves for a profile.
#[must_use]
pub fn skin_url(id: Uuid) -> String {
    format!("{SKIN_BASE}/{}.png", id.simple())
}

/// Turns an Ely.by authenticate/refresh body into a session.
///
/// Pure so the response shape is unit-tested without a network.
pub fn parse_authenticate_response(
    raw: &str,
    fallback_client_token: &str,
) -> AuthResult<ElySession> {
    let response: AuthenticateResponse = serde_json::from_str(raw)
        .map_err(|err| AuthError::Malformed(format!("Ely.by authenticate response: {err}")))?;

    let AuthenticateResponse {
        access_token,
        client_token,
        selected_profile,
        available_profiles,
    } = response;

    if access_token.trim().is_empty() {
        return Err(AuthError::Malformed(
            "Ely.by authenticate response has no accessToken".to_string(),
        ));
    }

    let profile = selected_profile
        .or_else(|| available_profiles.into_iter().next())
        .ok_or(AuthError::NoMinecraftProfile)?;

    let id = Uuid::try_parse(&profile.id).map_err(|err| {
        AuthError::Malformed(format!(
            "Ely.by profile id {:?} is not a UUID: {err}",
            profile.id
        ))
    })?;

    Ok(ElySession {
        id,
        username: profile.name,
        access_token,
        client_token: client_token.unwrap_or_else(|| fallback_client_token.to_string()),
    })
}

pub async fn authenticate(
    client: &reqwest::Client,
    username: &str,
    password: &str,
    client_token: &str,
) -> AuthResult<ElySession> {
    let response = client
        .post(format!("{AUTH_BASE}/authenticate"))
        .timeout(REQUEST_TIMEOUT)
        .json(&serde_json::json!({
            "agent": { "name": "Minecraft", "version": 1 },
            "username": username,
            "password": password,
            "clientToken": client_token,
            "requestUser": true,
        }))
        .send()
        .await?;

    finish(response, client_token, false).await
}

pub async fn refresh(
    client: &reqwest::Client,
    access_token: &str,
    client_token: &str,
) -> AuthResult<ElySession> {
    let response = client
        .post(format!("{AUTH_BASE}/refresh"))
        .timeout(REQUEST_TIMEOUT)
        .json(&serde_json::json!({
            "accessToken": access_token,
            "clientToken": client_token,
            "requestUser": true,
        }))
        .send()
        .await?;

    finish(response, client_token, true).await
}

async fn finish(
    response: reqwest::Response,
    client_token: &str,
    refreshing: bool,
) -> AuthResult<ElySession> {
    let status = response.status();
    let body = response.text().await?;

    if status.is_success() {
        return parse_authenticate_response(&body, client_token);
    }

    let err = error_from_response(status.as_u16(), &body);
    if refreshing {
        // A rejected refresh token is an outcome for the account, not a
        // temporary server failure the launcher should surface as a crash.
        return Err(match err {
            AuthError::InvalidCredentials { message } => AuthError::RefreshRejected { message },
            other => other,
        });
    }
    Err(err)
}

/// `Ok(true)` when the token is live, `Ok(false)` when Ely.by rejects it.
pub async fn validate(
    client: &reqwest::Client,
    access_token: &str,
    client_token: &str,
) -> AuthResult<bool> {
    let response = client
        .post(format!("{AUTH_BASE}/validate"))
        .timeout(REQUEST_TIMEOUT)
        .json(&serde_json::json!({
            "accessToken": access_token,
            "clientToken": client_token,
        }))
        .send()
        .await?;

    match response.status().as_u16() {
        200 | 204 => Ok(true),
        401 | 403 => Ok(false),
        status => {
            let body = response.text().await.unwrap_or_default();
            Err(error_from_response(status, &body))
        }
    }
}

pub async fn invalidate(
    client: &reqwest::Client,
    access_token: &str,
    client_token: &str,
) -> AuthResult<()> {
    let response = client
        .post(format!("{AUTH_BASE}/invalidate"))
        .timeout(REQUEST_TIMEOUT)
        .json(&serde_json::json!({
            "accessToken": access_token,
            "clientToken": client_token,
        }))
        .send()
        .await?;

    if response.status().is_success() {
        Ok(())
    } else {
        let status = response.status().as_u16();
        let body = response.text().await.unwrap_or_default();
        Err(error_from_response(status, &body))
    }
}

/// Invalidates every token for the account. Needs the password, so it is only
/// used when the caller actually has it.
pub async fn signout(
    client: &reqwest::Client,
    username: &str,
    password: &str,
) -> AuthResult<()> {
    let response = client
        .post(format!("{AUTH_BASE}/signout"))
        .timeout(REQUEST_TIMEOUT)
        .json(&serde_json::json!({
            "username": username,
            "password": password,
        }))
        .send()
        .await?;

    if response.status().is_success() {
        Ok(())
    } else {
        let status = response.status().as_u16();
        let body = response.text().await.unwrap_or_default();
        Err(error_from_response(status, &body))
    }
}

fn error_from_response(status: u16, body: &str) -> AuthError {
    let parsed: Option<ErrorResponse> = serde_json::from_str(body).ok();
    let (code, message) = match parsed {
        Some(parsed) => (
            parsed.error,
            parsed.error_message.or(parsed.cause).unwrap_or_default(),
        ),
        None => (String::new(), body.trim().to_string()),
    };

    let lower = format!("{code} {message}").to_ascii_lowercase();
    let message = if message.trim().is_empty() {
        format!("HTTP {status}")
    } else {
        message
    };

    if lower.contains("two-factor")
        || lower.contains("two factor")
        || lower.contains("2fa")
        || lower.contains("otp")
    {
        AuthError::TwoFactorRequired
    } else if lower.contains("invalid credentials") || lower.contains("invalid password") {
        AuthError::InvalidCredentials { message }
    } else {
        AuthError::ElyServer { status, message }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_an_ely_authenticate_response() {
        let raw = r#"{
            "accessToken": "eyJhbGciOiJIUzI1NiJ9.ely-access",
            "clientToken": "client-token-from-server",
            "availableProfiles": [
                { "id": "069a79f444e94726a5befca90e38aaf5", "name": "Notch" }
            ],
            "selectedProfile": {
                "id": "069a79f444e94726a5befca90e38aaf5",
                "name": "Notch"
            },
            "user": { "id": "069a79f444e94726a5befca90e38aaf5" }
        }"#;

        let session = parse_authenticate_response(raw, "fallback-client")
            .expect("a valid Ely.by authenticate response must parse");

        assert_eq!(
            session.id.to_string(),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert_eq!(session.username, "Notch");
        assert_eq!(session.access_token, "eyJhbGciOiJIUzI1NiJ9.ely-access");
        assert_eq!(session.client_token, "client-token-from-server");
    }

    #[test]
    fn falls_back_to_available_profiles_and_the_local_client_token() {
        let raw = r#"{
            "accessToken": "token",
            "availableProfiles": [
                { "id": "0123456789abcdef0123456789abcdef", "name": "First" },
                { "id": "fedcba9876543210fedcba9876543210", "name": "Second" }
            ]
        }"#;

        let session = parse_authenticate_response(raw, "local-client").expect("parse");
        assert_eq!(session.username, "First");
        assert_eq!(session.client_token, "local-client");
    }

    #[test]
    fn two_factor_errors_ask_for_the_code() {
        let err = error_from_response(
            403,
            r#"{"error":"ForbiddenOperationException","errorMessage":"Account is protected by two-factor authentication."}"#,
        );

        assert!(matches!(err, AuthError::TwoFactorRequired), "{err}");
    }
}
