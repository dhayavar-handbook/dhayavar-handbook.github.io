//! Shared data model for the Dhayavar Handbook: built by `data-build`, read by the app.

pub mod actors;
pub mod blob;
pub mod conditions;
pub mod dataset;
pub mod ids;
pub mod items;
pub mod maps;
pub mod quests;
pub mod search;
pub mod wayfinder;

pub use actors::*;
pub use blob::{BlobError, BlobKind, Manifest, ManifestFile};
pub use conditions::*;
pub use dataset::{Dataset, IconCell, ATLAS_COLUMNS, ICON_CELL_PX};
pub use ids::*;
pub use items::*;
pub use maps::*;
pub use quests::*;
pub use search::*;
pub use wayfinder::*;

/// Crate version, taken from Cargo metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_is_a_semver_triple() {
        let parts: Vec<&str> = VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "VERSION was {VERSION:?}");
        assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()), "VERSION was {VERSION:?}");
    }
}
