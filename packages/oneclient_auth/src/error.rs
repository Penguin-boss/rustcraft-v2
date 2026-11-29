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

    /// The server refused the email/password pair.
    #[error("Ely.by rejected the sign-in: {message}")]
    InvalidCredentials { message: String },

    /// Ely.by expects the one-time code appended to the password.
    #[error("Ely.by needs a two-factor code. Add it to the password like password:123456.")]
    TwoFactorRequired,

    /// The saved session was rejected; only a fresh sign-in can fix it.
    #[error("Ely.by rejected the saved session: {message}")]
    RefreshRejected { message: String },

    #[error("Ely.by returned an error ({status}): {message}")]
    ElyServer { status: u16, message: String },

    #[error("Ely.by is unreachable: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Ely.by returned an unexpected response: {0}")]
    Malformed(String),

    #[error("this Ely.by account has no Minecraft profile")]
    NoMinecraftProfile,

    #[error("could not use the OS keychain: {0}")]
    Keychain(String),

    /// Retrying cannot fix this only a fresh sign-in can
    #[error("Your Ely.by sign-in for {username} has expired. Sign in to it again in Settings > Accounts.")]
    SessionExpired { username: String },

    #[error("account {0} is not registered")]
    AccountNotFound(uuid::Uuid),

    #[error("account already exists for username {username:?}")]
    DuplicateUsername { username: String },
}

impl AuthError {
    /// Whether the failure is the network being down rather than a rejected
    /// session. A launch must still work in this case.
    #[must_use]
    pub fn is_network_down(&self) -> bool {
        matches!(self, AuthError::Network(err) if err.is_connect() || err.is_timeout())
    }
}
