//! Project automation, run with `cargo xtask <command>`.

/// Subcommands implemented so far (none yet; later tasks add `data`, `site`, ...).
const COMMANDS: &[&str] = &[];

fn usage() -> String {
    let mut s = String::from("Dhayavar Handbook automation\n\nUsage: cargo xtask <command>\n\nCommands:\n");
    if COMMANDS.is_empty() {
        s.push_str("  (none yet)\n");
    }
    for c in COMMANDS {
        s.push_str(&format!("  {c}\n"));
    }
    s
}

fn main() {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        None | Some("help") | Some("--help") | Some("-h") => print!("{}", usage()),
        Some(other) => {
            eprintln!("unknown command `{other}`\n\n{}", usage());
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_names_the_tool_and_how_to_invoke_it() {
        let u = usage();
        assert!(u.contains("cargo xtask <command>"));
        assert!(u.contains("Commands:"));
    }
}
