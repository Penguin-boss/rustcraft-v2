//! Construct [`AuthService`] in the composition layer and pass it down nothing
//! in here reaches for a global or a database
//! Account metadata persists to `auth.json`; tokens live in the OS keychain.

mod data;
mod ely;
mod error;
mod keychain;
mod service;
mod store;

pub use data::MinecraftAccount;
pub use ely::{AUTHLIB_INJECTOR_API, ElySession, skin_url};
pub use error::{AuthError, AuthResult};
pub use service::AuthService;
pub use store::CredentialsStore;
