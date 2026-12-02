//! Native build tool: loads the Andor's Trail game resources into raw structs.
//!
//! Later stages turn [`raw::RawGame`] into the `dhayavar-model` dataset.

pub mod groups;
pub mod link;
pub mod load;
pub mod maps;
pub mod tmx;
pub mod worldmap;
pub mod pipeline;
pub mod raw;
pub mod warnings;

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
