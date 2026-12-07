//! Project automation, run with `cargo xtask <command>`.
//!
//! Arguments are parsed by hand: four subcommands and four options do not
//! justify `clap`'s compile time in a tool every build runs.

use dhayavar_data_build::blob::{self, FIRST_VISIT_BUDGET_GZ};
use dhayavar_data_build::load::{self, load_raw};
use dhayavar_data_build::pipeline::{build_dataset, write_site_data};
use dhayavar_data_build::warnings::Warning;
use dhayavar_data_build::{atlas, prerender, render};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

/// Name of the file recording the game commit inside a fetched checkout.
const COMMIT_MARKER: &str = ".dhayavar-game-commit";
/// Optional file next to it holding the release (`0.8.19`) of that commit.
const VERSION_MARKER: &str = ".dhayavar-game-version";

const USAGE: &str = "Dhayavar Handbook automation

Usage: cargo xtask <command> [options]

Commands:
  data    build the site data (blobs, search index, icon atlas) into dist/data
          (the directory is emptied first)
  maps    render every map into dist/maps (cached in .cache/maps)
  site    data + maps, then `trunk build --release` of crates/app into dist/,
          and a size report against the first-visit budget
  prerender  write a static HTML page for every page, sitemap.xml and robots.txt
          into dist/ (run by `site`; needs dist/ with the data and the built app).
          The site address is SITE_URL (default https://dhayavar-handbook.github.io)
  serve   `trunk serve` for crates/app (runs data + maps first when a game
          source is given)

Game source (data, maps, site; optional for serve):
  --game-dir <path>   a game checkout containing AndorsTrail/res or res
  --fetch             download the game into .cache/game/<commit>
  --game-ref <ref>    branch, tag or commit to fetch (default: master)
  The environment variable DHAYAVAR_GAME_DIR stands for --game-dir.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cmd {
    Data,
    Maps,
    Site,
    Prerender,
    Serve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    Dir(PathBuf),
    Fetch { git_ref: Option<String> },
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Args {
    cmd: Cmd,
    source: Source,
}

/// Parses the arguments after `cargo xtask`. `Ok(None)` means "print the
/// usage". `env_game_dir` is `DHAYAVAR_GAME_DIR`, used when no source is given.
fn parse_args(args: &[String], env_game_dir: Option<String>) -> Result<Option<Args>, String> {
    let mut it = args.iter();
    let cmd = match it.next().map(String::as_str) {
        None | Some("help" | "--help" | "-h") => return Ok(None),
        Some("data") => Cmd::Data,
        Some("maps") => Cmd::Maps,
        Some("site") => Cmd::Site,
        Some("prerender") => Cmd::Prerender,
        Some("serve") => Cmd::Serve,
        Some(other) => return Err(format!("unknown command `{other}`")),
    };
    let (mut dir, mut fetch, mut git_ref) = (None, false, None);
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or_else(|| format!("`{name}` needs a value"));
        match a.as_str() {
            "--game-dir" => dir = Some(PathBuf::from(value("--game-dir")?)),
            "--fetch" => fetch = true,
            "--game-ref" => git_ref = Some(value("--game-ref")?),
            "-h" | "--help" => return Ok(None),
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let source = match (dir, fetch) {
        (Some(_), true) => return Err("give either `--game-dir` or `--fetch`, not both".into()),
        (Some(d), false) if git_ref.is_none() => Source::Dir(d),
        (_, false) if git_ref.is_some() => return Err("`--game-ref` needs `--fetch`".into()),
        (None, true) => Source::Fetch { git_ref },
        _ => match env_game_dir.filter(|d| !d.is_empty()) {
            Some(d) => Source::Dir(PathBuf::from(d)),
            None if matches!(cmd, Cmd::Serve | Cmd::Prerender) => Source::None,
            None => {
                return Err("no game data: pass `--game-dir <path>` or `--fetch` (or set DHAYAVAR_GAME_DIR)".into())
            }
        },
    };
    Ok(Some(Args { cmd, source }))
}

/// The workspace root (the parent of this crate).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask is inside the workspace").to_path_buf()
}

/// A game checkout ready to read, with its commit when known.
struct Game {
    dir: PathBuf,
    commit: Option<String>,
    /// Release tag of the commit without the leading `v`, when it is a tagged release.
    version: Option<String>,
}

fn game(source: &Source, root: &Path) -> Result<Option<Game>, String> {
    match source {
        Source::None => Ok(None),
        Source::Dir(dir) => {
            if !dir.is_dir() {
                return Err(format!("game dir {} does not exist", dir.display()));
            }
            let commit = fs::read_to_string(dir.join(COMMIT_MARKER)).ok().and_then(|s| load::parse_commit(&s));
            let version = fs::read_to_string(dir.join(VERSION_MARKER)).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
            println!("game: {} (commit {}, version {})", dir.display(), commit.as_deref().unwrap_or("unknown"), version.as_deref().unwrap_or("unknown"));
            Ok(Some(Game { dir: dir.clone(), commit, version }))
        }
        Source::Fetch { git_ref } => {
            let name = git_ref.as_deref().unwrap_or("master");
            let commit = load::resolve_commit(git_ref.as_deref()).map_err(|e| format!("resolving `{name}`: {e}"))?;
            println!("game: {name} -> commit {commit}");
            let dir = root.join(".cache").join("game").join(&commit);
            if dir.join(COMMIT_MARKER).is_file() {
                println!("game: using the cached checkout {}", dir.display());
            } else {
                let partial = root.join(".cache").join("game").join(format!("{commit}.partial"));
                let _ = fs::remove_dir_all(&partial);
                let t = Instant::now();
                load::fetch_game(&partial, Some(&commit)).map_err(|e| format!("fetching the game: {e}"))?;
                fs::write(partial.join(COMMIT_MARKER), format!("{commit}\n")).map_err(|e| e.to_string())?;
                let _ = fs::remove_dir_all(&dir);
                fs::rename(&partial, &dir).map_err(|e| format!("moving the checkout into place: {e}"))?;
                println!("game: downloaded into {} in {:.1?}", dir.display(), t.elapsed());
            }
            let version = load::resolve_version(&commit);
            match &version {
                Some(v) => println!("game: commit {commit} is release {v}"),
                None => println!("game: commit {commit} is not a tagged release; pages will show the commit"),
            }
            if let Some(v) = &version {
                // Lets a later `--game-dir` run on this checkout know its release.
                let _ = fs::write(dir.join(VERSION_MARKER), format!("{v}
"));
            }
            Ok(Some(Game { dir, commit: Some(commit), version }))
        }
    }
}

fn print_warnings(warnings: &[Warning]) {
    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    for w in warnings {
        println!("warning: {w}");
        let kind = format!("{w:?}");
        let kind = kind.split([' ', '{', '(']).next().unwrap_or_default().to_string();
        *by_kind.entry(kind).or_default() += 1;
    }
    if !warnings.is_empty() {
        let summary: Vec<String> = by_kind.iter().map(|(k, n)| format!("{k} {n}")).collect();
        println!("{} warnings ({})", warnings.len(), summary.join(", "));
    }
}

/// `data`: pipeline, blobs, search, atlas into `dist/data`, emptied first so
/// no stale hashed files remain.
fn cmd_data(game: &Game, dist: &Path) -> Result<(), String> {
    let out = dist.join("data");
    let t = Instant::now();
    if out.exists() {
        fs::remove_dir_all(&out).map_err(|e| format!("cleaning {}: {e}", out.display()))?;
    }
    let raw = load_raw(&game.dir).map_err(|e| e.to_string())?;
    let (mut built, mut warnings) = build_dataset(raw);
    let (mut manifest, more) = write_site_data(&mut built, &game.dir, &out).map_err(|e| format!("writing data: {e}"))?;
    warnings.extend(more);
    manifest.game_commit = game.commit.clone();
    manifest.game_version = game.version.clone();
    blob::write_manifest(&out, &manifest).map_err(|e| format!("writing manifest: {e}"))?;
    print_warnings(&warnings);
    for f in &manifest.files {
        println!("data: {:6} {:>10} bytes raw {:>10} bytes stored  {}", f.name, f.bytes_raw, f.bytes_gz, f.name_hashed);
    }
    println!("data: written to {} in {:.1?}", out.display(), t.elapsed());
    Ok(())
}

/// `maps`: renders every map into `dist/maps`, cached in `.cache/maps`.
fn cmd_maps(game: &Game, dist: &Path, root: &Path) -> Result<(), String> {
    let out = dist.join("maps");
    let t = Instant::now();
    let raw = load_raw(&game.dir).map_err(|e| e.to_string())?;
    let drawable = atlas::drawable_dir(&game.dir);
    let mut report = render::render_all(&raw.maps, &drawable, &out, &root.join(".cache").join("maps"))
        .map_err(|e| format!("rendering maps: {e}"))?;
    report.manifest.game_commit = game.commit.clone();
    render::write_manifest(&out, &report.manifest).map_err(|e| format!("writing maps manifest: {e}"))?;
    print_warnings(&report.warnings);
    let bytes: u64 = report
        .manifest
        .maps
        .values()
        .flat_map(|m| [&m.file, &m.thumb])
        .filter_map(|f| fs::metadata(out.join(f)).ok())
        .map(|m| m.len())
        .sum();
    println!(
        "maps: {} rendered, {} unchanged, {} bytes in {} on {} threads, {:.1?}",
        report.rendered.len(),
        report.skipped.len(),
        bytes,
        out.display(),
        std::thread::available_parallelism().map_or(1, |n| n.get()),
        t.elapsed()
    );
    Ok(())
}

/// Where the site is served unless `SITE_URL` says otherwise.
const DEFAULT_SITE_URL: &str = "https://dhayavar-handbook.github.io";

/// Today's date in UTC as `YYYY-MM-DD` (civil-from-days, no date crate needed).
fn today_utc() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// `prerender`: a page for every route, `404.html`, `sitemap.xml` and
/// `robots.txt` in `dist`, from the data already written there and the app
/// shell `trunk` built.
fn cmd_prerender(dist: &Path) -> Result<(), String> {
    let t = Instant::now();
    let ds = blob::read_core(&dist.join("data")).map_err(|e| format!("reading the data in {}: {e} (run `data` first)", dist.display()))?;
    let site_url = std::env::var("SITE_URL").ok().filter(|u| !u.trim().is_empty()).unwrap_or_else(|| DEFAULT_SITE_URL.to_string());
    if !site_url.starts_with("https://") && !site_url.starts_with("http://") {
        return Err(format!("SITE_URL must start with https:// (got `{site_url}`)"));
    }
    let cfg = prerender::SiteConfig { site_url: site_url.trim_end_matches('/').to_string(), lastmod: today_utc() };
    let n = prerender::write_site(dist, &ds, &cfg).map_err(|e| format!("prerendering: {e}"))?;
    println!("prerender: {n} pages for {} in {:.1?}", cfg.site_url, t.elapsed());
    Ok(())
}

/// Runs a program, inheriting the terminal. A missing program is reported
/// as such.
fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    match cmd.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("{what} failed ({s})")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            Err(format!("{what}: `{}` not found on PATH (see README, Setup)", cmd.get_program().to_string_lossy()))
        }
        Err(e) => Err(format!("{what}: {e}")),
    }
}

/// `trunk build --release` in `crates/app`, then copies its output into
/// `dist` (replacing earlier app files, leaving `data` and `maps`).
fn build_app(root: &Path, dist: &Path) -> Result<(), String> {
    let app = root.join("crates/app");
    if !app.join("index.html").is_file() {
        return Err(format!("no app at {} (index.html missing)", app.display()));
    }
    run(Command::new("trunk").args(["build", "--release"]).current_dir(&app), "trunk build --release").map_err(|e| {
        format!("{e}; see the trunk output above (README, Setup: wasm-opt must be on PATH on Windows ARM64)")
    })?;
    let built = app.join("dist");
    fs::create_dir_all(dist).map_err(|e| e.to_string())?;
    for entry in fs::read_dir(dist).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if name == "data" || name == "maps" {
            continue;
        }
        let p = entry.path();
        let r = if p.is_dir() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        r.map_err(|e| format!("removing {}: {e}", p.display()))?;
    }
    copy_dir(&built, dist).map_err(|e| format!("copying the app into {}: {e}", dist.display()))
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Group of a file in `dist` for the size report.
fn group_of(rel: &str) -> &'static str {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    if rel.starts_with("maps/") {
        if name.contains(".thumb.") {
            "map previews"
        } else if name.ends_with(".json") {
            "manifests"
        } else {
            "map images"
        }
    } else if rel.starts_with("data/") {
        if name.starts_with("atlas.") {
            "icon atlas"
        } else if name.ends_with(".json") {
            "manifests"
        } else {
            "data blobs"
        }
    } else if name.ends_with(".wasm") {
        "app wasm"
    } else if name.ends_with(".js") {
        "app js"
    } else {
        "app other"
    }
}

/// Bytes as transferred: files that are already compressed count as stored;
/// others are gzipped (level 9, about what a CDN does).
fn transferred(name: &str, bytes: &[u8]) -> u64 {
    let compressed = [".gz", ".png", ".webp", ".jpg", ".woff2"].iter().any(|e| name.ends_with(e));
    if compressed {
        return bytes.len() as u64;
    }
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    gz.write_all(bytes).expect("writing into memory");
    gz.finish().expect("writing into memory").len() as u64
}

#[derive(Debug, Default, PartialEq)]
struct SizeReport {
    /// Group -> (files, raw bytes, transferred bytes).
    groups: BTreeMap<&'static str, (usize, u64, u64)>,
    /// What a first visit downloads: index.html, the app js and wasm, the
    /// data manifest, the core blob and the atlas.
    first_visit: u64,
}

fn files_under(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let rel = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            files_under(&entry.path(), &format!("{rel}/"), out)?;
        } else {
            out.push((rel, entry.path()));
        }
    }
    Ok(())
}

fn size_report(dist: &Path) -> io::Result<SizeReport> {
    let mut files = Vec::new();
    files_under(dist, "", &mut files)?;
    let manifest: Option<dhayavar_model::Manifest> =
        fs::read_to_string(dist.join("data").join(blob::MANIFEST_NAME)).ok().and_then(|s| serde_json::from_str(&s).ok());
    let first_visit_data: Vec<String> = manifest
        .iter()
        .flat_map(|m| m.files.iter())
        .filter(|f| f.name == "core" || f.name == blob::ATLAS_NAME)
        .map(|f| format!("data/{}", f.name_hashed))
        .chain([format!("data/{}", blob::MANIFEST_NAME)])
        .collect();
    let mut report = SizeReport::default();
    for (rel, path) in files {
        let bytes = fs::read(&path)?;
        let sent = transferred(&rel, &bytes);
        let g = report.groups.entry(group_of(&rel)).or_default();
        *g = (g.0 + 1, g.1 + bytes.len() as u64, g.2 + sent);
        let app_entry = !rel.contains('/') && (rel == "index.html" || rel.ends_with(".js") || rel.ends_with(".wasm"));
        if app_entry || first_visit_data.contains(&rel) {
            report.first_visit += sent;
        }
    }
    Ok(report)
}

fn print_size_report(r: &SizeReport) {
    println!("\nsize report (transferred = gzip -9 for text and wasm, as stored for compressed files)");
    println!("{:<14} {:>6} {:>14} {:>14}", "group", "files", "raw bytes", "transferred");
    let (mut files, mut raw, mut sent) = (0, 0, 0);
    for (g, (n, r_, s)) in &r.groups {
        println!("{g:<14} {n:>6} {r_:>14} {s:>14}");
        files += n;
        raw += r_;
        sent += s;
    }
    println!("{:<14} {files:>6} {raw:>14} {sent:>14}", "total");
    let verdict = if r.first_visit <= FIRST_VISIT_BUDGET_GZ { "within" } else { "OVER" };
    println!(
        "first visit (index.html + app js + wasm + data manifest + core blob + atlas): {} bytes, {verdict} the {} byte budget",
        r.first_visit, FIRST_VISIT_BUDGET_GZ
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&args, std::env::var("DHAYAVAR_GAME_DIR").ok()) {
        Ok(Some(a)) => a,
        Ok(None) => {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run_command(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_command(args: &Args) -> Result<(), String> {
    let root = root();
    let dist = root.join("dist");
    let game = game(&args.source, &root)?;
    match (args.cmd, &game) {
        (Cmd::Data, Some(g)) => cmd_data(g, &dist),
        (Cmd::Maps, Some(g)) => cmd_maps(g, &dist, &root),
        (Cmd::Site, Some(g)) => {
            cmd_data(g, &dist)?;
            cmd_maps(g, &dist, &root)?;
            let app = build_app(&root, &dist).and_then(|()| cmd_prerender(&dist));
            if let Err(e) = &app {
                eprintln!("error: the app was not built: {e}");
                eprintln!("dist/ holds the data and maps only; the report below has no app files.");
            }
            let report = size_report(&dist).map_err(|e| format!("size report: {e}"))?;
            print_size_report(&report);
            app.map_err(|_| "site incomplete: the app build failed (see above)".to_string())
        }
        (Cmd::Prerender, _) => cmd_prerender(&dist),
        (Cmd::Serve, g) => {
            if let Some(g) = g {
                cmd_data(g, &dist)?;
                cmd_maps(g, &dist, &root)?;
            }
            run(Command::new("trunk").arg("serve").current_dir(root.join("crates/app")), "trunk serve")
        }
        (_, None) => unreachable!("parse_args requires a game source except for serve"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str], env: Option<&str>) -> Result<Option<Args>, String> {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse_args(&args, env.map(str::to_string))
    }

    #[test]
    fn usage_names_the_tool_and_every_command() {
        assert!(USAGE.contains("cargo xtask <command>"));
        for c in ["data", "maps", "site", "prerender", "serve", "--game-dir", "--fetch", "--game-ref"] {
            assert!(USAGE.contains(c), "{c}");
        }
        assert_eq!(parse(&[], None), Ok(None));
        assert_eq!(parse(&["--help"], None), Ok(None));
    }

    #[test]
    fn commands_take_a_game_dir_or_fetch_with_an_optional_ref() {
        let a = parse(&["data", "--game-dir", "g"], None).unwrap().unwrap();
        assert_eq!(a, Args { cmd: Cmd::Data, source: Source::Dir("g".into()) });
        let a = parse(&["site", "--fetch", "--game-ref", "v0.8.16"], None).unwrap().unwrap();
        assert_eq!(a, Args { cmd: Cmd::Site, source: Source::Fetch { git_ref: Some("v0.8.16".into()) } });
        let a = parse(&["maps", "--fetch"], None).unwrap().unwrap();
        assert_eq!(a.source, Source::Fetch { git_ref: None });
        // The environment stands in for --game-dir; flags win over it.
        assert_eq!(parse(&["maps"], Some("env")).unwrap().unwrap().source, Source::Dir("env".into()));
        assert_eq!(parse(&["maps", "--fetch"], Some("env")).unwrap().unwrap().source, Source::Fetch { git_ref: None });
        // serve needs no game.
        assert_eq!(parse(&["serve"], None).unwrap().unwrap().source, Source::None);
    }

    #[test]
    fn bad_arguments_are_errors() {
        assert!(parse(&["deploy"], None).unwrap_err().contains("unknown command"));
        assert!(parse(&["data"], None).unwrap_err().contains("--game-dir"));
        assert!(parse(&["data", "--game-dir"], None).unwrap_err().contains("needs a value"));
        assert!(parse(&["data", "--game-dir", "g", "--fetch"], None).unwrap_err().contains("not both"));
        assert!(parse(&["data", "--game-ref", "x"], None).unwrap_err().contains("needs `--fetch`"));
        assert!(parse(&["data", "--game-dir", "g", "--game-ref", "x"], None).unwrap_err().contains("needs `--fetch`"));
        assert!(parse(&["data", "--verbose"], None).unwrap_err().contains("unknown option"));
    }

    #[test]
    fn size_report_groups_files_and_counts_the_first_visit() {
        let dist = tempfile::tempdir().unwrap();
        let d = dist.path();
        fs::create_dir_all(d.join("data")).unwrap();
        fs::create_dir_all(d.join("maps")).unwrap();
        fs::write(d.join("index.html"), "<html></html>".repeat(10)).unwrap();
        fs::write(d.join("app-1.js"), "x".repeat(1000)).unwrap();
        fs::write(d.join("app-1_bg.wasm"), vec![0u8; 5000]).unwrap();
        fs::write(d.join("data/core.aa.bin.gz"), vec![1u8; 300]).unwrap();
        fs::write(d.join("data/maps.bb.bin.gz"), vec![1u8; 200]).unwrap();
        fs::write(d.join("data/way.dd.bin.gz"), vec![1u8; 150]).unwrap();
        fs::write(d.join("data/atlas.cc.png"), vec![1u8; 700]).unwrap();
        let manifest = r#"{"format":1,"version":"","files":[
            {"name":"core","name_hashed":"core.aa.bin.gz","bytes_gz":300,"bytes_raw":900},
            {"name":"maps","name_hashed":"maps.bb.bin.gz","bytes_gz":200,"bytes_raw":800},
            {"name":"way","name_hashed":"way.dd.bin.gz","bytes_gz":150,"bytes_raw":600},
            {"name":"atlas","name_hashed":"atlas.cc.png","bytes_gz":700,"bytes_raw":700}]}"#;
        fs::write(d.join("data/manifest.json"), manifest).unwrap();
        fs::write(d.join("maps/m.1.png"), vec![2u8; 4000]).unwrap();
        fs::write(d.join("maps/m.1.thumb.png"), vec![2u8; 400]).unwrap();
        fs::write(d.join("maps/maps.json"), "{}").unwrap();

        let r = size_report(d).unwrap();
        assert_eq!(r.groups["data blobs"], (3, 650, 650), "already gzipped: counted as stored");
        assert_eq!(r.groups["icon atlas"], (1, 700, 700));
        assert_eq!(r.groups["map images"], (1, 4000, 4000));
        assert_eq!(r.groups["map previews"], (1, 400, 400));
        assert_eq!(r.groups["manifests"].0, 2);
        let wasm = r.groups["app wasm"];
        assert!(wasm.0 == 1 && wasm.1 == 5000 && wasm.2 < 100, "zeros gzip well: {wasm:?}");
        // First visit: html + js + wasm (gzipped) + data manifest + core + atlas; not maps blob or map images.
        let text = |rel: &str| transferred(rel, &fs::read(d.join(rel)).unwrap());
        let expected = text("index.html") + text("app-1.js") + text("app-1_bg.wasm") + text("data/manifest.json") + 300 + 700;
        assert_eq!(r.first_visit, expected);
    }
}
