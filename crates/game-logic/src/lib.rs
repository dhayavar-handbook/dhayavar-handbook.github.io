//! Game formulas and other logic shared by the data build and the app.
//!
//! Everything here is pure and wasm32-compatible (no file or thread access).

pub mod build_rules;
pub mod calc_state;
pub mod codec;
pub mod combat;
pub mod cost;
pub mod effects;
pub mod exp;
pub mod grid;
pub mod lanes;
pub mod routes;
pub mod skill_meta;
pub mod seo;
pub mod site;
pub mod wayfinder;

/// Widens an `f32` model value to the `f64` the game file held: through its
/// shortest decimal form, so `1.8f32` becomes `1.8` rather than `1.7999999523...`
/// (the old site computed with the exact `f64` and the difference can move a
/// truncated price by one).
pub(crate) fn widen(x: f32) -> f64 {
    x.to_string().parse().unwrap_or_else(|_| f64::from(x))
}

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

#[cfg(test)]
mod widen_tests {
    use super::widen;

    #[test]
    fn widen_keeps_the_decimal_the_file_held() {
        assert_eq!(widen(1.8), 1.8);
        assert_eq!(widen(0.0), 0.0);
        assert_ne!(f64::from(1.8f32), 1.8);
    }
}
