//! Writes the site data blobs and `manifest.json`.
//!
//! Four blobs, each encoded by `dhayavar_model` (header with magic and
//! format version, then `postcard`) and gzipped with zopfli:
//!
//! * `core`: the [`Dataset`](dhayavar_model::Dataset), loaded on first visit;
//! * `maps`: [`MapDetails`](dhayavar_model::MapDetails), loaded by map pages;
//! * `text`: [`TextBlob`](dhayavar_model::TextBlob), loaded by quest pages.
//! * `way`: [`WayData`](dhayavar_model::WayData), loaded by the Wayfinder page.
//!
//! File names are `<name>.<hash>.bin.gz`, the hash being the first 16 hex
//! digits of the SHA-256 of the gzip file, so a name changes exactly when the
//! served bytes change. `manifest.json` has no hash in its name: the app
//! fetches it first (with revalidation) to learn the others.

use crate::pipeline::Built;
use crate::warnings::Warning;
use dhayavar_model::blob::FORMAT_VERSION;
use dhayavar_model::{BlobKind, Manifest, ManifestFile};
use sha2::{Digest, Sha256};
use std::fs;
use std::io;
use std::num::NonZeroU64;
use std::path::Path;

/// Zopfli iterations per block. 15 (the zopfli default) keeps the full build
/// in seconds; more iterations shrink the output by well under 1%.
pub const ZOPFLI_ITERATIONS: u64 = 15;

/// First-visit budget from the spec: main WASM plus core blob, gzipped, under
/// about 1 MB.
pub const FIRST_VISIT_BUDGET_GZ: u64 = 1_000_000;

/// Name of the manifest file in the output directory.
pub const MANIFEST_NAME: &str = "manifest.json";

/// Gzip with zopfli at [`ZOPFLI_ITERATIONS`].
pub fn gzip(data: &[u8]) -> Vec<u8> {
    let options = zopfli::Options {
        iteration_count: NonZeroU64::new(ZOPFLI_ITERATIONS).expect("nonzero"),
        ..zopfli::Options::default()
    };
    let mut out = Vec::new();
    zopfli::compress(options, zopfli::Format::Gzip, data, &mut out).expect("compressing into memory cannot fail");
    out
}

/// First 16 hex digits of the SHA-256 of `bytes`.
pub fn content_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Encodes, compresses and writes the four blobs into `out` (created if
/// missing), then `manifest.json`; returns the manifest. The blobs are
/// compressed in parallel. Files of earlier builds are left in place.
pub fn write(built: &Built, out: &Path) -> io::Result<Manifest> {
    fs::create_dir_all(out)?;
    let blobs = [
        (BlobKind::Core, built.core.to_bytes()),
        (BlobKind::Maps, built.map_details.to_bytes()),
        (BlobKind::Text, built.text.to_bytes()),
        (BlobKind::Way, built.way.to_bytes()),
    ];
    let compressed: Vec<Vec<u8>> = std::thread::scope(|s| {
        let handles: Vec<_> = blobs.iter().map(|(_, raw)| s.spawn(|| gzip(raw))).collect();
        handles.into_iter().map(|h| h.join().expect("zopfli does not panic")).collect()
    });

    let mut files = Vec::with_capacity(blobs.len());
    for ((kind, raw), gz) in blobs.iter().zip(compressed) {
        let name_hashed = format!("{}.{}.bin.gz", kind.name(), content_hash(&gz));
        fs::write(out.join(&name_hashed), &gz)?;
        files.push(ManifestFile {
            name: kind.name().to_string(),
            name_hashed,
            bytes_gz: gz.len() as u64,
            bytes_raw: raw.len() as u64,
        });
    }
    let manifest = Manifest { format: FORMAT_VERSION, version: built.core.version.clone(), files, game_commit: None, game_version: None };
    write_manifest(out, &manifest)?;
    Ok(manifest)
}

/// Reads the core dataset back from a directory written by [`write`].
pub fn read_core(dir: &Path) -> io::Result<dhayavar_model::Dataset> {
    use std::io::Read as _;
    let manifest: Manifest = serde_json::from_str(&fs::read_to_string(dir.join(MANIFEST_NAME))?).map_err(io::Error::other)?;
    let file = manifest.file(BlobKind::Core.name()).ok_or_else(|| io::Error::other("the manifest lists no core blob"))?;
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(fs::File::open(dir.join(&file.name_hashed))?).read_to_end(&mut raw)?;
    dhayavar_model::Dataset::from_bytes(&raw).map_err(|e| io::Error::other(format!("decoding the core blob: {e:?}")))
}

/// Writes `manifest` as [`MANIFEST_NAME`] into `out` (pretty JSON).
pub fn write_manifest(out: &Path, manifest: &Manifest) -> io::Result<()> {
    let json = serde_json::to_string_pretty(manifest).map_err(io::Error::other)?;
    fs::write(out.join(MANIFEST_NAME), json)
}

/// Logical name of the icon atlas in the manifest.
pub const ATLAS_NAME: &str = "atlas";

/// A warning when the first visit exceeds [`FIRST_VISIT_BUDGET_GZ`]: the
/// core blob and the icon atlas as listed in `manifest`, plus `wasm_gz`
/// bytes of compressed WASM (pass 0 when unknown). Never fails the build.
pub fn check_budget(manifest: &Manifest, wasm_gz: u64) -> Option<Warning> {
    let core = manifest.file(BlobKind::Core.name()).map_or(0, |f| f.bytes_gz);
    let atlas = manifest.file(ATLAS_NAME).map_or(0, |f| f.bytes_gz);
    let total = core + atlas + wasm_gz;
    (total > FIRST_VISIT_BUDGET_GZ).then_some(Warning::OverBudget {
        core_gz: core,
        atlas,
        wasm_gz,
        budget: FIRST_VISIT_BUDGET_GZ,
    })
}

/// Reads the way data back from a directory written by [`write`].
pub fn read_way(dir: &Path) -> io::Result<dhayavar_model::WayData> {
    use std::io::Read as _;
    let manifest: Manifest = serde_json::from_str(&fs::read_to_string(dir.join(MANIFEST_NAME))?).map_err(io::Error::other)?;
    let file = manifest.file(BlobKind::Way.name()).ok_or_else(|| io::Error::other("the manifest lists no way blob"))?;
    let mut raw = Vec::new();
    flate2::read::GzDecoder::new(fs::File::open(dir.join(&file.name_hashed))?).read_to_end(&mut raw)?;
    dhayavar_model::WayData::from_bytes(&raw).map_err(|e| io::Error::other(format!("decoding the way blob: {e:?}")))
}
