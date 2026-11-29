use oneclient_net::RequestError;

pub type AuthResult<T> = Result<T, AuthError>;

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error(transparent)]
    Io(#[from] polyio::IOError),

    #[error(transparent)]
    Paths(#[from] oneclient_common::PathsError),

    #[error(transparent)]
    Request(#[from] RequestError),

    /// Retrying cannot fix this only a fresh sign-in can
    #[error("Your Ely.by sign-in for {username} has expired. Sign in to it again in Settings > Accounts.")]
    SessionExpired { username: String },

    #[error("account {0} is not registered")]
    AccountNotFound(uuid::Uuid),

    #[error("account already exists for username {username:?}")]
    DuplicateUsername { username: String },
}
