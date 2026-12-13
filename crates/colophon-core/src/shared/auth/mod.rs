// Preserve the public nested module path alongside the re-exports below.
#[allow(clippy::module_inception)]
pub mod auth;
pub mod constants;
pub mod cookie;
pub mod role;
// Re-export so `crate::shared::auth::AuthUser` still works
pub use auth::*;
pub use cookie::*;

#[cfg(feature = "axum")]
pub mod scopes;
