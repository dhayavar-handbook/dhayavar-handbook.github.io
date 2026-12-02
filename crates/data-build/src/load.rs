//! Reading a game checkout from disk, and downloading one.

use crate::raw::*;
use crate::warnings::Warning;
use serde::de::DeserializeOwned;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("cannot read {}: {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error("invalid JSON in {}: {source}", path.display())]
    Json { path: PathBuf, source: serde_json::Error },
    #[error("invalid XML in {}: {message}", path.display())]
    Xml { path: PathBuf, message: String },
    #[error("no `AndorsTrail/res` or `res` directory with `values/loadresources.xml` under {}", dir.display())]
    NoResDir { dir: PathBuf },
    #[error("download failed: {0}")]
    Download(String),
}

const REPO: &str = "AndorsTrailRelease/andors-trail";
const EXTRACTED: [&str; 4] = ["raw", "values", "xml", "drawable"];

/// Finds the `res` directory: `game_dir/AndorsTrail/res` (the layout
/// [`fetch_game`] produces) or `game_dir/res`.
fn find_res_dir(game_dir: &Path) -> Result<PathBuf, LoadError> {
    [game_dir.join("AndorsTrail/res"), game_dir.join("res")]
        .into_iter()
        .find(|p| p.join("values/loadresources.xml").is_file())
        .ok_or_else(|| LoadError::NoResDir { dir: game_dir.to_path_buf() })
}

fn read_text(path: &Path) -> Result<String, LoadError> {
    fs::read_to_string(path).map_err(|source| LoadError::Io { path: path.to_path_buf(), source })
}

fn read_json_array<T: DeserializeOwned>(path: &Path) -> Result<Vec<T>, LoadError> {
    let text = read_text(path)?;
    serde_json::from_str(&text).map_err(|source| LoadError::Json { path: path.to_path_buf(), source })
}

/// Arrays of `loadresources.xml` as `(array name, item texts)` in document
/// order; comments are ignored.
fn parse_resource_arrays(path: &Path) -> Result<Vec<(String, Vec<String>)>, LoadError> {
    let text = read_text(path)?;
    let doc = roxmltree::Document::parse(&text)
        .map_err(|e| LoadError::Xml { path: path.to_path_buf(), message: e.to_string() })?;
    Ok(doc
        .descendants()
        .filter(|n| n.has_tag_name("array"))
        .filter_map(|arr| {
            let name = arr.attribute("name")?.to_string();
            let items = arr
                .children()
                .filter(|c| c.has_tag_name("item"))
                .filter_map(|c| c.text())
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty())
                .collect();
            Some((name, items))
        })
        .collect())
}

/// Items of one array, as `@dir/name` resource strings.
fn array_items<'a>(arrays: &'a [(String, Vec<String>)], array: &'a str) -> impl Iterator<Item = &'a String> {
    arrays.iter().filter(move |(n, _)| n == array).flat_map(|(_, v)| v)
}

/// Loads every JSON file of one array and concatenates the records.
fn load_kind<T: DeserializeOwned>(
    res: &Path,
    arrays: &[(String, Vec<String>)],
    array: &str,
) -> Result<Vec<T>, LoadError> {
    let mut all = Vec::new();
    for item in array_items(arrays, array) {
        // `@raw/foo` -> `raw/foo.json`
        let rel = item.trim_start_matches('@');
        all.extend(read_json_array::<T>(&res.join(format!("{rel}.json")))?);
    }
    Ok(all)
}

fn report_duplicates<'a>(
    kind: &'static str,
    ids: impl Iterator<Item = &'a str>,
    out: &mut Vec<Warning>,
) {
    let mut seen = HashSet::new();
    let mut reported = HashSet::new();
    for id in ids {
        if !seen.insert(id) && reported.insert(id) {
            out.push(Warning::DuplicateId { kind, id: id.to_string() });
        }
    }
}

/// Loads a game checkout into raw structs.
///
/// `game_dir` contains either `AndorsTrail/res` (as written by [`fetch_game`])
/// or `res` directly. Files are enumerated from `values/loadresources.xml`
/// exactly as the old site does: item categories, items, actor conditions,
/// monsters, droplists, conversation lists, quests (JSON under `raw/`) and
/// maps (`xml/<name>.tmx`, kept as text), plus `xml/worldmap.xml` as text.
///
/// Duplicate ids within a kind are all kept and reported once each in
/// [`RawGame::warnings`] as [`Warning::DuplicateId`]. A missing or malformed
/// file is a [`LoadError`] naming that file.
pub fn load_raw(game_dir: &Path) -> Result<RawGame, LoadError> {
    let res = find_res_dir(game_dir)?;
    let arrays = parse_resource_arrays(&res.join("values/loadresources.xml"))?;

    let mut game = RawGame {
        item_categories: load_kind(&res, &arrays, "loadresource_itemcategories")?,
        items: load_kind(&res, &arrays, "loadresource_items")?,
        actor_conditions: load_kind(&res, &arrays, "loadresource_actorconditions")?,
        monsters: load_kind(&res, &arrays, "loadresource_monsters")?,
        droplists: load_kind(&res, &arrays, "loadresource_droplists")?,
        phrases: load_kind(&res, &arrays, "loadresource_conversationlists")?,
        quests: load_kind(&res, &arrays, "loadresource_quests")?,
        worldmap_xml: read_text(&res.join("xml/worldmap.xml"))?,
        ..RawGame::default()
    };

    for item in array_items(&arrays, "loadresource_maps") {
        let rel = item.trim_start_matches('@');
        let xml = read_text(&res.join(format!("{rel}.tmx")))?;
        let id = item.strip_prefix("@xml/").unwrap_or(item).to_string();
        game.maps.push(RawMapFile { id, xml });
    }

    let w = &mut game.warnings;
    report_duplicates("item_category", game.item_categories.iter().map(|x| x.id.as_str()), w);
    report_duplicates("item", game.items.iter().map(|x| x.id.as_str()), w);
    report_duplicates("actor_condition", game.actor_conditions.iter().map(|x| x.id.as_str()), w);
    report_duplicates("monster", game.monsters.iter().map(|x| x.id.as_str()), w);
    report_duplicates("droplist", game.droplists.iter().map(|x| x.id.as_str()), w);
    report_duplicates("phrase", game.phrases.iter().map(|x| x.id.as_str()), w);
    report_duplicates("quest", game.quests.iter().map(|x| x.id.as_str()), w);
    report_duplicates("map", game.maps.iter().map(|x| x.id.as_str()), w);
    Ok(game)
}

/// Downloads the game repository tarball from codeload.github.com and extracts
/// only `AndorsTrail/res/{raw,values,xml,drawable}` into `dest`.
///
/// Result layout: `dest/AndorsTrail/res/{raw,values,xml,drawable}/...`, which
/// [`load_raw`] accepts as `game_dir = dest`. `git_ref` is a branch, tag or
/// commit (default `master`).
pub fn fetch_game(dest: &Path, git_ref: Option<&str>) -> Result<(), LoadError> {
    let url = format!(
        "https://codeload.github.com/{REPO}/tar.gz/{}",
        git_ref.unwrap_or("master")
    );
    let config = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .build();
    let agent: ureq::Agent = config.into();
    let mut response = agent
        .get(&url)
        .call()
        .map_err(|e| LoadError::Download(format!("{url}: {e}")))?;
    let gz = flate2::read::GzDecoder::new(response.body_mut().as_reader());
    extract_res(gz, dest)
}

/// Extracts the wanted `res` subtrees of a repo tarball (whose entries all
/// start with one `<repo>-<ref>/` directory) into `dest`.
fn extract_res(reader: impl io::Read, dest: &Path) -> Result<(), LoadError> {
    let io_err = |path: &Path, source: io::Error| LoadError::Io { path: path.to_path_buf(), source };
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries().map_err(|e| io_err(dest, e))? {
        let mut entry = entry.map_err(|e| io_err(dest, e))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().map_err(|e| io_err(dest, e))?.into_owned();
        let rel: PathBuf = path.components().skip(1).collect();
        let parts: Vec<_> = rel.components().collect();
        let wanted = parts.len() > 3
            && parts.iter().all(|c| matches!(c, Component::Normal(_)))
            && parts[0].as_os_str() == "AndorsTrail"
            && parts[1].as_os_str() == "res"
            && EXTRACTED.iter().any(|d| parts[2].as_os_str() == *d);
        if !wanted {
            continue;
        }
        let target = dest.join(&rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| io_err(parent, e))?;
        }
        let mut out = fs::File::create(&target).map_err(|e| io_err(&target, e))?;
        io::copy(&mut entry, &mut out).map_err(|e| io_err(&target, e))?;
    }
    Ok(())
}
