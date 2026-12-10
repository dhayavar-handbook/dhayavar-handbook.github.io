//! Native build tool: loads the Andor's Trail game resources into raw structs.
//!
//! Later stages turn [`raw::RawGame`] into the `dhayavar-model` dataset.

pub mod atlas;
pub mod blob;
pub mod conversation;
pub mod dialogue;
pub mod groups;
pub mod link;
pub mod load;
pub mod maps;
pub mod pipeline;
pub mod prerender;
pub mod quests;
pub mod raw;
pub mod render;
pub mod search;
pub mod skill_grants;
pub mod tmx;
pub mod waygraph;
pub mod wayextra;
pub mod waygrid;
pub mod warnings;
pub mod worldmap;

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
