pub mod codes;
// Preserve the public nested module path alongside the re-exports below.
#[allow(clippy::module_inception)]
pub mod error;
// Re-export so `crate::shared::error::AppError` still works
pub use error::*;
