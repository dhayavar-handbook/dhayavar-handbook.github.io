//! Site-wide constants: name, the one contact address and the links to the game.

/// Name of the project and the site.
pub const SITE_NAME: &str = "Dhayavar Handbook";

/// The only contact route anywhere on the site (spec, "Contact"). The build
/// fails if any other email-like string reaches `dist/`.
pub const CONTACT_EMAIL: &str = "t7vjbfsa@anonaddy.com";

/// The game's own pages (links to the game, not contact details for this site).
pub const PLAY_STORE_URL: &str =
    "https://play.google.com/store/apps/details?id=com.gpl.rpg.AndorsTrail";
pub const FORUM_URL: &str = "https://www.andorstrail.com";
pub const SOURCE_URL: &str = "https://github.com/AndorsTrailRelease/andors-trail";
pub const CONTRIBUTORS_URL: &str =
    "https://github.com/AndorsTrailRelease/andors-trail/blob/master/contributors.md";
pub const GFX_CONTRIBUTORS_URL: &str =
    "https://github.com/AndorsTrailRelease/andors-trail/blob/master/gfxcontrib.md";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_email_is_the_single_address_from_the_spec() {
        assert_eq!(CONTACT_EMAIL, "t7vjbfsa@anonaddy.com");
    }

    #[test]
    fn game_links_are_https() {
        for url in [
            PLAY_STORE_URL,
            FORUM_URL,
            SOURCE_URL,
            CONTRIBUTORS_URL,
            GFX_CONTRIBUTORS_URL,
        ] {
            assert!(url.starts_with("https://"), "{url}");
        }
    }
}
