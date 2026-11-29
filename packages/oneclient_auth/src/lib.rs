//! Construct [`AuthService`] in the composition layer and pass it down nothing
//! in here reaches for a global or a database
//! Accounts persist to `auth.json`

mod data;
mod error;
mod service;
mod store;

pub use data::MinecraftAccount;
pub use error::{AuthError, AuthResult};
pub use service::AuthService;
pub use store::CredentialsStore;
