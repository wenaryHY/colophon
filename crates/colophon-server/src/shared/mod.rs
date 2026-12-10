pub use colophon_core::shared::{auth, content, error, repository, slug};

pub mod handler_macros;
pub mod http;
pub mod security;

// ── Backward-compatible module aliases for modules that changed parent ──
pub use auth::constants as auth_constants;
pub use auth::role;
pub use http::json;
pub use http::pagination;
pub use http::request_id;
pub use http::response;
pub use security::turnstile;
