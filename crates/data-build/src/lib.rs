//! Scaffold crate; real content arrives in later tasks.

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
