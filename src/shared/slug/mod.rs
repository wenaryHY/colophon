// Preserve the public nested module path alongside the re-exports below.
#[allow(clippy::module_inception)]
pub mod slug;
// Re-export so `crate::shared::slug::generate_slug` still works
pub use slug::*;
