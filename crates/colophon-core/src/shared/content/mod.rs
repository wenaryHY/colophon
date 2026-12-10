// Preserve the public nested module path alongside the re-exports below.
#[allow(clippy::module_inception)]
pub mod content;
// Re-export so `crate::shared::content::markdown_to_html` still works
pub use content::*;
