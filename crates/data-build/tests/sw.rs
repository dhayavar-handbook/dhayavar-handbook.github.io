//! The service worker's cache-first pattern must cover every data blob the
//! build names, the `way` blob included. It is checked by running the real
//! pattern from `sw.js` in Node; without Node the test says so and passes.

use dhayavar_model::BlobKind;
use std::path::Path;
use std::process::Command;

#[test]
fn service_worker_caches_the_way_blob() {
    let sw = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/sw.js");
    let source = std::fs::read_to_string(&sw).expect("sw.js");
    let line = source.lines().find(|l| l.starts_with("const HASHED")).expect("the HASHED pattern");
    let hash = "0123456789abcdef";
    let names: Vec<String> = [BlobKind::Core, BlobKind::Maps, BlobKind::Way].iter().map(|k| format!("/data/{}.{hash}.bin.gz", k.name())).collect();
    let script = format!("{line}\nconst names = {names:?};\nconst bad = names.filter((n) => !HASHED.test(n));\nif (bad.length) {{ console.error('not cached: ' + bad); process.exit(1); }}");
    let out = match Command::new("node").arg("-e").arg(&script).output() {
        Ok(out) => out,
        Err(e) => {
            eprintln!("node is not available ({e}); the service worker pattern was not run");
            return;
        }
    };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(names.iter().any(|n| n.contains("/way.")), "the way blob is among the names checked");
}
