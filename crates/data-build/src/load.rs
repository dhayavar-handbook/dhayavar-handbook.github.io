//! Reading a game checkout from disk, and downloading one.

use crate::raw::*;
use crate::warnings::Warning;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::time::Duration;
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
fn load_kind<T: DeserializeOwned + Sourced>(
    res: &Path,
    arrays: &[(String, Vec<String>)],
    array: &str,
) -> Result<Vec<T>, LoadError> {
    let mut all = Vec::new();
    for item in array_items(arrays, array) {
        // `@raw/foo` -> `raw/foo.json`
        let rel = item.trim_start_matches('@');
        let file = format!("{rel}.json");
        let mut records = read_json_array::<T>(&res.join(&file))?;
        for r in &mut records {
            r.set_source(file.clone());
        }
        all.extend(records);
    }
    Ok(all)
}

fn report_duplicates<'a>(
    kind: &'static str,
    records: impl Iterator<Item = (&'a str, &'a str)>,
    out: &mut Vec<Warning>,
) {
    let mut files_by_id: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut order = Vec::new();
    for (id, file) in records {
        let files = files_by_id.entry(id).or_default();
        if files.len() == 1 {
            order.push(id); // second copy seen: report in order of first duplication
        }
        files.push(file);
    }
    for id in order {
        let files = files_by_id[id].iter().map(|f| f.to_string()).collect();
        out.push(Warning::DuplicateId { kind, id: id.to_string(), files });
    }
}

fn sourced<T: Sourced>(v: &[T]) -> impl Iterator<Item = (&str, &str)> {
    v.iter().map(|x| (x.id(), x.source()))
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
    report_duplicates("item_category", sourced(&game.item_categories), w);
    report_duplicates("item", sourced(&game.items), w);
    report_duplicates("actor_condition", sourced(&game.actor_conditions), w);
    report_duplicates("monster", sourced(&game.monsters), w);
    report_duplicates("droplist", sourced(&game.droplists), w);
    report_duplicates("phrase", sourced(&game.phrases), w);
    report_duplicates("quest", sourced(&game.quests), w);
    report_duplicates("map", game.maps.iter().map(|m| (m.id.as_str(), m.id.as_str())), w);
    Ok(game)
}

/// Downloads the game repository tarball from codeload.github.com and extracts
/// only `AndorsTrail/res/{raw,values,xml,drawable}` into `dest`.
///
/// Result layout: `dest/AndorsTrail/res/{raw,values,xml,drawable}/...`, which
/// [`load_raw`] accepts as `game_dir = dest`. `git_ref` is a branch, tag or
/// commit (default `master`).
///
/// Timeouts: 15 s to connect and 300 s for the whole request including the
/// body (the tarball is roughly 130 MB). Network, gzip and tar failures while
/// streaming are reported as [`LoadError::Download`]; only real filesystem
/// failures under `dest` are [`LoadError::Io`].
pub fn fetch_game(dest: &Path, git_ref: Option<&str>) -> Result<(), LoadError> {
    let url = format!(
        "https://codeload.github.com/{REPO}/tar.gz/{}",
        git_ref.unwrap_or("master")
    );
    let mut response = agent()
        .get(&url)
        .call()
        .map_err(|e| LoadError::Download(format!("{url}: {e}")))?;
    let gz = flate2::read::GzDecoder::new(response.body_mut().as_reader());
    extract_res(gz, dest)
}

/// Resolves a branch, tag or commit of the game repository (default
/// `master`) to its full commit hash, with the GitHub API. Fetching that
/// hash with [`fetch_game`] then pins the download, and the hash can be
/// recorded so a build is traceable. Sends `GITHUB_TOKEN` when set (higher
/// rate limit in CI).
pub fn resolve_commit(git_ref: Option<&str>) -> Result<String, LoadError> {
    let git_ref = git_ref.unwrap_or("master");
    if !git_ref.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b)) || git_ref.is_empty() {
        return Err(LoadError::Download(format!("invalid git ref `{git_ref}`")));
    }
    let url = format!("https://api.github.com/repos/{REPO}/commits/{git_ref}");
    let mut request = agent()
        .get(&url)
        .header("Accept", "application/vnd.github.sha")
        .header("User-Agent", "dhayavar-handbook-xtask");
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        if !token.is_empty() {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }
    }
    let mut response = request.call().map_err(|e| LoadError::Download(format!("{url}: {e}")))?;
    let body = response
        .body_mut()
        .with_config()
        .limit(1024)
        .read_to_string()
        .map_err(|e| LoadError::Download(format!("{url}: {e}")))?;
    parse_commit(&body).ok_or_else(|| LoadError::Download(format!("{url}: not a commit hash: {body:?}")))
}

/// The release the game's git tags name for `commit`: the tag without its
/// leading `v` (`v0.8.19` gives `0.8.19`), or `None` when no tag points at
/// that commit or the list is not a tag list. `tags_json` is the GitHub
/// `/tags` response.
pub fn parse_release_version(tags_json: &str, commit: &str) -> Option<String> {
    let tags: Vec<serde_json::Value> = serde_json::from_str(tags_json).ok()?;
    tags.iter().find_map(|t| {
        let name = t.get("name")?.as_str()?;
        (t.get("commit")?.get("sha")?.as_str()? == commit).then(|| name.strip_prefix('v').unwrap_or(name).to_string())
    })
}

/// Looks up which release tag of the game repository points at `commit`, with
/// the GitHub API (newest 100 tags). `None` when the commit is not a tagged
/// release or the lookup fails: the version is a label, so a failure must not
/// stop a build.
pub fn resolve_version(commit: &str) -> Option<String> {
    let url = format!("https://api.github.com/repos/{REPO}/tags?per_page=100");
    let mut request = agent().get(&url).header("User-Agent", "dhayavar-handbook-xtask");
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        if !token.is_empty() {
            request = request.header("Authorization", &format!("Bearer {token}"));
        }
    }
    let mut response = request.call().ok()?;
    let body = response.body_mut().with_config().limit(1 << 20).read_to_string().ok()?;
    parse_release_version(&body, commit)
}

/// A full 40-digit lowercase hex commit hash, trimmed.
pub fn parse_commit(text: &str) -> Option<String> {
    let t = text.trim();
    (t.len() == 40 && t.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then(|| t.to_string())
}

/// HTTP agent with timeouts and native TLS.
fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_global(Some(Duration::from_secs(300)))
        // Keep native-tls (schannel/OpenSSL): the default rustls backend pulls
        // in `ring`, which needs clang to build and is absent on win-arm64.
        // Do not switch back to rustls.
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .build();
    config.into()
}

/// Extracts the wanted `res` subtrees of a repo tarball (whose entries all
/// start with one `<repo>-<ref>/` directory) into `dest`.
fn extract_res(reader: impl io::Read, dest: &Path) -> Result<(), LoadError> {
    let io_err = |path: &Path, source: io::Error| LoadError::Io { path: path.to_path_buf(), source };
    // Reading the archive stream (network, gzip, tar framing) is a download failure.
    let stream_err = |e: io::Error| LoadError::Download(format!("reading repository archive: {e}"));
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries().map_err(stream_err)? {
        let mut entry = entry.map_err(stream_err)?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry.path().map_err(stream_err)?.into_owned();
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
        // Reads come from the network stream, writes go to disk.
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf).map_err(stream_err)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(|e| io_err(&target, e))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod version_tests {
    use super::parse_release_version;

    const COMMIT: &str = "e4511a05bc37938ac78bdf18b0a05eb813d546ee";

    fn tags(commit_of_latest: &str) -> String {
        format!(
            r#"[{{"name":"v0.8.19","commit":{{"sha":"{commit_of_latest}"}}}},
                {{"name":"v0.8.18","commit":{{"sha":"0dfa1f63ea6d944df2c6d34e641000c09d3e917e"}}}}]"#
        )
    }

    #[test]
    fn tag_on_the_commit_gives_the_version_without_the_v() {
        assert_eq!(parse_release_version(&tags(COMMIT), COMMIT).as_deref(), Some("0.8.19"));
    }

    #[test]
    fn a_commit_no_tag_points_at_has_no_version() {
        assert_eq!(parse_release_version(&tags(COMMIT), "0000000000000000000000000000000000000000"), None);
    }

    #[test]
    fn garbage_or_a_tag_list_of_the_wrong_shape_is_none_not_a_panic() {
        assert_eq!(parse_release_version("not json", COMMIT), None);
        assert_eq!(parse_release_version(r#"{"message":"rate limited"}"#, COMMIT), None);
    }
}
