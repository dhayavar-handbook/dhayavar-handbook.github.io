//! Binary blob encoding shared by the build tool (writer) and the app (reader).
//!
//! Every blob starts with a 7-byte header: the magic [`MAGIC`], the format
//! version [`FORMAT_VERSION`] (u16, little endian) and a [`BlobKind`] byte,
//! followed by the `postcard` encoding of the payload. Decoding checks all
//! three and that the payload is consumed exactly, so a blob from another
//! format version, a blob of the wrong kind, truncated input or garbage
//! returns a [`BlobError`] and never panics.
//!
//! Bump [`FORMAT_VERSION`] whenever a type stored in a blob changes shape
//! (field added, removed or reordered, enum variant inserted).

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fmt;

/// First bytes of every blob.
pub const MAGIC: [u8; 4] = *b"DHHB";

/// Version of the blob encoding; readers reject any other value.
pub const FORMAT_VERSION: u16 = 2;

/// Length of the header in bytes.
pub const HEADER_LEN: usize = 7;

/// Which payload a blob carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlobKind {
    /// The core [`crate::Dataset`]: everything the list pages need.
    Core,
    /// [`crate::MapDetails`]: objects of every map, loaded by the map pages.
    Maps,
    /// [`crate::TextBlob`]: quest log text, loaded by the quest pages.
    Text,
    /// [`crate::WayData`]: walkable grids and the route graph, loaded by the Wayfinder page.
    Way,
}

impl BlobKind {
    fn tag(self) -> u8 {
        match self {
            BlobKind::Core => 0,
            BlobKind::Maps => 1,
            BlobKind::Text => 2,
            BlobKind::Way => 3,
        }
    }

    /// Logical name, used in the manifest and in file names.
    pub fn name(self) -> &'static str {
        match self {
            BlobKind::Core => "core",
            BlobKind::Maps => "maps",
            BlobKind::Text => "text",
            BlobKind::Way => "way",
        }
    }
}

/// Why a blob could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobError {
    /// Shorter than the header.
    TooShort { len: usize },
    /// Does not start with [`MAGIC`]: not a blob at all.
    BadMagic,
    /// Written by a different format version than this reader understands.
    UnsupportedVersion { found: u16, expected: u16 },
    /// A blob of another kind (for example the maps blob given as core).
    WrongKind { found: u8, expected: BlobKind },
    /// The payload does not decode (truncated or corrupt).
    Decode(String),
    /// The payload decoded but bytes are left over.
    TrailingBytes { count: usize },
}

impl fmt::Display for BlobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlobError::TooShort { len } => write!(f, "blob too short ({len} bytes)"),
            BlobError::BadMagic => write!(f, "not a Dhayavar Handbook blob (bad magic)"),
            BlobError::UnsupportedVersion { found, expected } => {
                write!(f, "blob format version {found} is not supported (expected {expected})")
            }
            BlobError::WrongKind { found, expected } => {
                write!(f, "blob kind tag {found} where a {} blob was expected", expected.name())
            }
            BlobError::Decode(e) => write!(f, "blob payload does not decode: {e}"),
            BlobError::TrailingBytes { count } => write!(f, "{count} unexpected bytes after the blob payload"),
        }
    }
}

impl std::error::Error for BlobError {}

/// Header plus `postcard` payload.
pub fn encode<T: Serialize>(kind: BlobKind, value: &T) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    out.push(kind.tag());
    postcard::to_extend(value, out).expect("serializing to memory cannot fail")
}

/// Checks the header and decodes the payload; never panics on bad input.
pub fn decode<T: DeserializeOwned>(kind: BlobKind, bytes: &[u8]) -> Result<T, BlobError> {
    if bytes.len() < HEADER_LEN {
        return Err(BlobError::TooShort { len: bytes.len() });
    }
    if bytes[..4] != MAGIC {
        return Err(BlobError::BadMagic);
    }
    let found = u16::from_le_bytes([bytes[4], bytes[5]]);
    if found != FORMAT_VERSION {
        return Err(BlobError::UnsupportedVersion { found, expected: FORMAT_VERSION });
    }
    if bytes[6] != kind.tag() {
        return Err(BlobError::WrongKind { found: bytes[6], expected: kind });
    }
    let (value, rest) = postcard::take_from_bytes(&bytes[HEADER_LEN..]).map_err(|e| BlobError::Decode(e.to_string()))?;
    if !rest.is_empty() {
        return Err(BlobError::TrailingBytes { count: rest.len() });
    }
    Ok(value)
}

/// One file of the site data, as listed in `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestFile {
    /// Logical name: `core`, `maps`, `text` or `atlas`.
    pub name: String,
    /// File name with content hash, e.g. `core.0123456789abcdef.bin.gz`.
    pub name_hashed: String,
    /// Size as transferred: the gzip file for blobs; images (the atlas) are
    /// already compressed and stored as is, so this is their file size.
    pub bytes_gz: u64,
    /// Size before compression (equal to `bytes_gz` for images).
    pub bytes_raw: u64,
}

/// `manifest.json`: fetched first by the app (its name carries no hash).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Blob [`FORMAT_VERSION`] of the listed files.
    pub format: u16,
    /// Dataset version (`Dataset::version`).
    pub version: String,
    pub files: Vec<ManifestFile>,
    /// Commit of the game repository the data was built from, when known
    /// (recorded by `cargo xtask data`, so builds are traceable).
    #[serde(default)]
    pub game_commit: Option<String>,
    /// Release of the game the data was built from (its git tag without the
    /// leading `v`, e.g. `0.8.19`), when the commit is a tagged release.
    #[serde(default)]
    pub game_version: Option<String>,
}

impl Manifest {
    /// The entry with the logical `name`, if listed.
    pub fn file(&self, name: &str) -> Option<&ManifestFile> {
        self.files.iter().find(|f| f.name == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_magic_version_and_kind() {
        let b = encode(BlobKind::Maps, &7u32);
        assert_eq!(&b[..4], b"DHHB");
        assert_eq!(u16::from_le_bytes([b[4], b[5]]), FORMAT_VERSION);
        assert_eq!(b[6], 1);
        assert_eq!(decode::<u32>(BlobKind::Maps, &b), Ok(7));
    }

    #[test]
    fn unknown_version_is_rejected_with_typed_error() {
        let mut b = encode(BlobKind::Core, &7u32);
        b[4..6].copy_from_slice(&(FORMAT_VERSION + 1).to_le_bytes());
        assert_eq!(
            decode::<u32>(BlobKind::Core, &b),
            Err(BlobError::UnsupportedVersion { found: FORMAT_VERSION + 1, expected: FORMAT_VERSION })
        );
    }

    #[test]
    fn wrong_kind_bad_magic_short_and_trailing_input_are_errors() {
        let b = encode(BlobKind::Text, &7u32);
        assert_eq!(decode::<u32>(BlobKind::Core, &b), Err(BlobError::WrongKind { found: 2, expected: BlobKind::Core }));
        let mut bad = b.clone();
        bad[0] = b'X';
        assert_eq!(decode::<u32>(BlobKind::Text, &bad), Err(BlobError::BadMagic));
        assert_eq!(decode::<u32>(BlobKind::Text, &b[..3]), Err(BlobError::TooShort { len: 3 }));
        let mut long = b.clone();
        long.push(0);
        assert_eq!(decode::<u32>(BlobKind::Text, &long), Err(BlobError::TrailingBytes { count: 1 }));
    }
}

#[cfg(test)]
mod manifest_tests {
    use super::*;

    #[test]
    fn manifest_without_game_version_still_parses() {
        // Manifests written before `game_version` existed.
        let json = r#"{"format":1,"version":"","files":[],"game_commit":"abc"}"#;
        let m: Manifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.game_version, None);
        assert_eq!(m.game_commit.as_deref(), Some("abc"));
    }

    #[test]
    fn game_version_roundtrips_through_json() {
        let m = Manifest {
            format: FORMAT_VERSION,
            version: String::new(),
            files: vec![],
            game_commit: None,
            game_version: Some("0.8.19".into()),
        };
        let back: Manifest = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back, m);
    }
}
