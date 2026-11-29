use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use oneclient_events::EventBus;
use oneclient_net::RequestClient;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::data::MinecraftAccount;
use crate::error::{AuthError, AuthResult};
use crate::store::CredentialsStore;

pub struct AuthService {
    store: Mutex<CredentialsStore>,
    /// Serialises token renewal per account; the Ely.by refresh path in the
    /// next step uses this so concurrent renewals cannot sign an account out.
    refresh_guards: StdMutex<HashMap<Uuid, Arc<Mutex<()>>>>,
    /// Used by the Ely.by sign-in added in the next step.
    #[allow(dead_code)]
    net: RequestClient,
    /// Used by the Ely.by sign-in added in the next step.
    #[allow(dead_code)]
    events: EventBus,
}

impl AuthService {
    /// A missing or unreadable `auth.json` yields an empty store rather than
    /// failing so a corrupt file means "sign in again" not "will not start"
    pub async fn load(net: RequestClient, events: EventBus) -> AuthResult<Self> {
        Ok(Self::with_store(
            CredentialsStore::load().await?,
            net,
            events,
        ))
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

    #[tracing::instrument(skip(self), fields(%id))]
    pub async fn remove_account(&self, id: Uuid) -> AuthResult<()> {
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
    /// and the final write
    #[tracing::instrument(level = "debug", skip(self), fields(%id))]
    pub async fn refresh_account(&self, id: Uuid) -> AuthResult<MinecraftAccount> {
        self.account_snapshot(id).await
    }

    #[tracing::instrument(level = "debug", skip_all)]
    pub async fn refresh_all_accounts(&self) -> AuthResult<Vec<MinecraftAccount>> {
        Ok(self.store.lock().await.users.values().cloned().collect())
    }

    /// Only lapsed sessions are worth trying; until the Ely.by refresh lands
    /// there is nothing to reach for at startup.
    #[tracing::instrument(level = "debug", skip_all)]
    pub async fn check_expired_sessions(&self) -> bool {
        false
    }

    #[tracing::instrument(level = "debug", skip(self), fields(%id))]
    pub async fn account_for_launch(&self, id: Uuid) -> AuthResult<MinecraftAccount> {
        // A signed-out account still plays under its saved name and uuid with
        // an empty token, singleplayer works and the UI keeps asking for a
        // sign-in.
        self.account_snapshot(id).await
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
            expires: chrono::Utc::now() + chrono::TimeDelta::hours(12),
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
}
