use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use chrono::{TimeDelta, Utc};
use oneclient_events::EventBus;
use oneclient_net::RequestClient;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::data::MinecraftAccount;
use crate::ely;
use crate::error::{AuthError, AuthResult};
use crate::keychain::{self, Secrets};
use crate::store::CredentialsStore;

const SESSION_HOURS: i64 = 24;
const INVALIDATE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

pub struct AuthService {
    store: Mutex<CredentialsStore>,
    /// Serialises token renewal per account so concurrent renewals cannot race.
    refresh_guards: StdMutex<HashMap<Uuid, Arc<Mutex<()>>>>,
    net: RequestClient,
    events: EventBus,
}

fn secrets(account: &MinecraftAccount) -> Secrets {
    Secrets {
        access_token: account.access_token.clone(),
        refresh_token: account.refresh_token.clone(),
        client_token: account.client_token.clone(),
    }
}

impl AuthService {
    /// A missing or unreadable `auth.json` yields an empty store rather than
    /// failing so a corrupt file means "sign in again" not "will not start".
    /// Tokens are then hydrated from the OS keychain.
    pub async fn load(net: RequestClient, events: EventBus) -> AuthResult<Self> {
        let mut store = CredentialsStore::load().await?;

        for account in store.users.values_mut() {
            match keychain::load(account.id) {
                Ok(Some(saved)) => {
                    account.access_token = saved.access_token;
                    account.refresh_token = saved.refresh_token;
                    account.client_token = saved.client_token;
                }
                Ok(None) => {}
                Err(err) => {
                    tracing::warn!(account = %account.id, "could not read the OS keychain: {err}");
                }
            }
        }

        Ok(Self::with_store(store, net, events))
    }

    #[must_use]
    pub fn with_store(store: CredentialsStore, net: RequestClient, events: EventBus) -> Self {
        Self {
            store: Mutex::new(store),
            refresh_guards: StdMutex::new(HashMap::new()),
            net,
            events,
        }
    }

    /// Signs in to Ely.by and commits the account.
    ///
    /// Two-factor accounts pass `password:code`; Ely.by answers with the
    /// matching error and [`AuthError::TwoFactorRequired`] when the code is
    /// missing.
    #[tracing::instrument(skip(self, password), fields(username = %username))]
    pub async fn add_ely_account(
        &self,
        username: String,
        password: String,
    ) -> AuthResult<MinecraftAccount> {
        let client_token = Uuid::new_v4().simple().to_string();
        let session = ely::authenticate(self.net.http(), &username, &password, &client_token).await?;

        let account = MinecraftAccount {
            id: session.id,
            username: session.username,
            access_token: session.access_token.clone(),
            refresh_token: session.access_token,
            client_token: session.client_token,
            expires: Utc::now() + TimeDelta::hours(SESSION_HOURS),
            signed_out: false,
        };

        keychain::store(account.id, &secrets(&account))?;

        self.store
            .lock()
            .await
            .commit_account(account, &self.events)
            .await
    }

    pub async fn list_accounts(&self) -> Vec<MinecraftAccount> {
        self.store.lock().await.list_accounts()
    }

    pub async fn get_account(&self, id: Uuid) -> Option<MinecraftAccount> {
        self.store.lock().await.get_account(id).cloned()
    }

    #[tracing::instrument(level = "debug", skip_all)]
    pub async fn default_account(&self) -> AuthResult<Option<MinecraftAccount>> {
        self.store.lock().await.default_account().await
    }

    #[tracing::instrument(level = "debug", skip(self), fields(?id))]
    pub async fn set_default_account(&self, id: Option<Uuid>) -> AuthResult<()> {
        self.store.lock().await.set_default_user(id).await
    }

    /// Best effort: revoke the token remotely, then drop the keychain entry and
    /// the account record.
    #[tracing::instrument(skip(self), fields(%id))]
    pub async fn remove_account(&self, id: Uuid) -> AuthResult<()> {
        let account = self.store.lock().await.get_account(id).cloned();

        if let Some(account) = account
            && !account.access_token.is_empty()
        {
            let _ = tokio::time::timeout(
                INVALIDATE_TIMEOUT,
                ely::invalidate(self.net.http(), &account.access_token, &account.client_token),
            )
            .await;
        }

        keychain::delete(id)?;
        self.store.lock().await.remove_account(id).await?;
        Ok(())
    }

    /// Debug aid puts the account straight into the state a rejected session
    /// leaves behind
    #[tracing::instrument(skip(self), fields(%id))]
    pub async fn mark_signed_out(&self, id: Uuid) -> AuthResult<()> {
        let guard = self.refresh_guard(id);
        let _serialised = guard.lock().await;
        self.store.lock().await.mark_signed_out(id).await
    }

    /// Invalidates every token for an account. Needs the password, so it is an
    /// explicit API rather than part of the normal sign-out path.
    #[tracing::instrument(skip(self, password), fields(username = %username))]
    pub async fn sign_out(&self, username: &str, password: &str) -> AuthResult<()> {
        ely::signout(self.net.http(), username, password).await
    }

    fn refresh_guard(&self, id: Uuid) -> Arc<Mutex<()>> {
        Arc::clone(
            self.refresh_guards
                .lock()
                .expect("refresh guard registry poisoned")
                .entry(id)
                .or_default(),
        )
    }

    async fn account_snapshot(&self, id: Uuid) -> AuthResult<MinecraftAccount> {
        self.store
            .lock()
            .await
            .get_account(id)
            .cloned()
            .ok_or(AuthError::AccountNotFound(id))
    }

    /// The store lock is never held across the network only around the reads
    /// and the final write.
    #[tracing::instrument(level = "debug", skip(self), fields(%id))]
    async fn renew_token(&self, id: Uuid, force: bool) -> AuthResult<MinecraftAccount> {
        let snapshot = self.account_snapshot(id).await?;

        // A signed-out entry is only retried by an explicit refresh.
        if snapshot.needs_sign_in() && !force {
            return Err(AuthError::SessionExpired {
                username: snapshot.username,
            });
        }

        let before = snapshot.access_token.clone();

        if !force && !before.is_empty() {
            match ely::validate(self.net.http(), &before, &snapshot.client_token).await {
                Ok(true) => return Ok(snapshot),
                Ok(false) => {}
                Err(err) if err.is_network_down() => {
                    tracing::warn!(
                        username = %snapshot.username,
                        "Ely.by is unreachable, keeping the saved session so the game can still launch"
                    );
                    return Ok(snapshot);
                }
                Err(err) => {
                    tracing::warn!(
                        username = %snapshot.username,
                        "Ely.by session validation failed, trying a refresh: {err}"
                    );
                }
            }
        }

        let guard = self.refresh_guard(id);
        let _serialised = guard.lock().await;

        // Re-read under the guard whoever held it may have just refreshed.
        let existing = self.account_snapshot(id).await?;
        if existing.needs_sign_in() && !force {
            return Err(AuthError::SessionExpired {
                username: existing.username,
            });
        }
        if !force && !before.is_empty() && existing.access_token != before {
            return Ok(existing);
        }

        let refresh_token = if existing.refresh_token.is_empty() {
            existing.access_token.clone()
        } else {
            existing.refresh_token.clone()
        };
        if refresh_token.is_empty() {
            return Err(AuthError::SessionExpired {
                username: existing.username,
            });
        }

        tracing::info!(username = %existing.username, "refreshing Ely.by session");

        let session = match ely::refresh(self.net.http(), &refresh_token, &existing.client_token).await
        {
            Ok(session) => session,
            Err(AuthError::RefreshRejected { message }) => {
                tracing::warn!(
                    username = %existing.username,
                    "Ely.by rejected the saved session: {message}"
                );
                self.store.lock().await.mark_signed_out(id).await?;
                return Err(AuthError::SessionExpired {
                    username: existing.username,
                });
            }
            Err(err) if err.is_network_down() => {
                tracing::warn!(
                    username = %existing.username,
                    "Ely.by is unreachable, keeping the saved session so the game can still launch"
                );
                return Ok(existing);
            }
            Err(err) => return Err(err),
        };

        let mut refreshed = existing;
        refreshed.username = session.username;
        refreshed.access_token = session.access_token.clone();
        refreshed.refresh_token = session.access_token;
        refreshed.client_token = session.client_token;
        refreshed.expires = Utc::now() + TimeDelta::hours(SESSION_HOURS);
        refreshed.signed_out = false;

        keychain::store(id, &secrets(&refreshed))?;
        self.store
            .lock()
            .await
            .commit_refreshed_account(refreshed.clone())
            .await?;
        Ok(refreshed)
    }

    #[tracing::instrument(level = "debug", skip(self), fields(%id))]
    pub async fn refresh_account(&self, id: Uuid) -> AuthResult<MinecraftAccount> {
        self.renew_token(id, true).await
    }

    /// A signed-out account is skipped rather than failing the whole batch it
    /// already shows as needing a sign-in.
    #[tracing::instrument(level = "debug", skip_all)]
    pub async fn refresh_all_accounts(&self) -> AuthResult<Vec<MinecraftAccount>> {
        let ids: Vec<Uuid> = self.store.lock().await.users.keys().copied().collect();
        let mut refreshed = Vec::with_capacity(ids.len());

        for id in ids {
            match self.renew_token(id, true).await {
                Ok(account) => refreshed.push(account),
                Err(AuthError::SessionExpired { .. }) => {}
                Err(err) => return Err(err),
            }
        }

        Ok(refreshed)
    }

    /// A revoked token is only discovered by trying it, doing so at startup
    /// surfaces the sign-out before the user presses play. Only lapsed tokens
    /// are tried; a live one needs no renewal yet.
    #[tracing::instrument(level = "debug", skip_all)]
    pub async fn check_expired_sessions(&self) -> bool {
        let ids: Vec<Uuid> = self
            .store
            .lock()
            .await
            .users
            .values()
            .filter(|a| !a.needs_sign_in() && a.is_expired())
            .map(|a| a.id)
            .collect();

        let mut signed_out = false;
        for id in ids {
            match self.renew_token(id, false).await {
                Ok(_) => {}
                Err(AuthError::SessionExpired { .. }) => signed_out = true,
                Err(err) => tracing::warn!(%id, "startup session check failed: {err}"),
            }
        }
        signed_out
    }

    #[tracing::instrument(level = "debug", skip(self), fields(%id))]
    pub async fn account_for_launch(&self, id: Uuid) -> AuthResult<MinecraftAccount> {
        match self.renew_token(id, false).await {
            Ok(account) => Ok(account),
            // A signed-out account still plays under its saved name and uuid
            // with an empty token, singleplayer works and the UI keeps asking
            // for a sign-in.
            Err(AuthError::SessionExpired { username }) => {
                tracing::info!(%username, "launching signed-out account without a token");
                let mut account = self.account_snapshot(id).await?;
                // The keychain may still hold the rejected token for a later
                // retry, but a signed-out launch must not hand it to the game.
                account.access_token.clear();
                Ok(account)
            }
            Err(err) => Err(err),
        }
    }

    #[tracing::instrument(level = "debug", skip_all)]
    pub async fn default_account_for_launch(&self) -> AuthResult<Option<MinecraftAccount>> {
        let Some(id) = self.store.lock().await.resolve_default_id().await? else {
            return Ok(None);
        };
        Ok(Some(self.account_for_launch(id).await?))
    }
}

#[cfg(test)]
mod tests {
    use oneclient_net::NetConfig;

    use super::*;

    fn service(events: EventBus) -> AuthService {
        let net = RequestClient::new(NetConfig::default()).expect("net client");
        AuthService::with_store(CredentialsStore::default(), net, events)
    }

    fn account(username: &str, signed_out: bool) -> MinecraftAccount {
        MinecraftAccount {
            id: Uuid::new_v4(),
            username: username.to_string(),
            access_token: if signed_out {
                String::new()
            } else {
                "access".to_string()
            },
            refresh_token: "refresh".to_string(),
            client_token: "client".to_string(),
            expires: Utc::now() + TimeDelta::hours(12),
            signed_out,
        }
    }

    #[tokio::test]
    async fn a_signed_out_account_still_launches() {
        let (events, _rx) = EventBus::channel();
        let service = service(events);
        let account = account("ElyUser", true);
        let id = account.id;
        {
            let mut store = service.store.lock().await;
            store.users.insert(id, account);
            store.default_user = Some(id);
        }

        let launched = service
            .default_account_for_launch()
            .await
            .expect("a signed-out account must still launch")
            .expect("the only account is the default");
        assert_eq!(launched.id, id);
        assert!(launched.needs_sign_in());
        assert!(launched.access_token.is_empty());
    }

    #[tokio::test]
    async fn a_signed_out_account_never_launches_with_a_stale_token() {
        let (events, _rx) = EventBus::channel();
        let service = service(events);
        let mut account = account("ElyUser", true);
        account.access_token = "stale-token".to_string();
        let id = account.id;
        {
            let mut store = service.store.lock().await;
            store.users.insert(id, account);
            store.default_user = Some(id);
        }

        let launched = service
            .default_account_for_launch()
            .await
            .expect("signed-out launch")
            .expect("the only account is the default");
        assert!(launched.needs_sign_in());
        assert!(
            launched.access_token.is_empty(),
            "a rejected token must not be handed to the game"
        );
    }

    #[test]
    fn tokens_are_never_serialized_to_auth_json() {
        let account = account("ElyUser", false);
        let json = serde_json::to_string(&account).expect("serialize");

        assert!(!json.contains("access"));
        assert!(!json.contains("refresh"));
        assert!(!json.contains("client"));
        assert!(json.contains("ElyUser"));
    }
}
