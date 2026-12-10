pub mod config;
pub mod db;
pub mod embedded;
pub mod events;
pub mod infra;
pub mod modules;
pub mod shared;
pub mod state;

// Compatibility aliases so moved domain/service modules preserve internal paths.
pub mod bootstrap {
    pub use crate::config;
}
pub mod ws {
    pub use crate::events::ServerEvent;
}

#[cfg(test)]
pub mod tests;
