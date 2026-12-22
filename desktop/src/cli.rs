//! Command-line arguments: `quire [folder or note]` and `quire mcp --folder <path>`.

use std::ffi::OsString;
use std::path::PathBuf;

const HELP: &str = "Quire, a plain editor for folders of Markdown files.

Usage:
  quire [folder or note]       Open the app, on a folder or on a note in it
  quire mcp --folder <path>    Serve a folder to AI apps over MCP (stdio)
  quire --version              Print the version";

/// A folder, and the path of a note inside it.
type Target = (PathBuf, Option<String>);

/// A folder, or a note in a folder, named on the command line. It opens instead of the last
/// folder. For a note, the second value is its path inside the folder. Err: a path that is not
/// there.
pub fn start_target() -> Result<Option<Target>, PathBuf> {
    if rune::is_headless() {
        return Ok(std::env::var_os("QUIRE_FOLDER").map(|p| (PathBuf::from(p), None)));
    }
    // The arguments of a test run are names of tests, not paths.
    if cfg!(test) { Ok(None) } else { target_in(rune::extra_args()) }
}

fn target_in(args: &[String]) -> Result<Option<Target>, PathBuf> {
    let mut paths = args.iter().filter(|a| !a.starts_with('-')).map(PathBuf::from);
    let Some(arg) = paths.clone().find_map(|p| p.canonicalize().ok()) else {
        return paths.next().map_or(Ok(None), Err);
    };
    if arg.is_dir() {
        return Ok(Some((arg, None)));
    }
    let is_md = arg.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"));
    let name = arg.file_name().map(|n| n.to_string_lossy().into_owned());
    Ok(arg.parent().map(|dir| (dir.to_path_buf(), name.filter(|_| is_md))))
}

/// What the arguments ask for.
#[derive(Debug, PartialEq)]
enum Plan {
    App,
    Mcp(PathBuf),
    Print(String),
    /// The arguments have a mistake.
    Stop(String),
}

fn plan(args: &[OsString]) -> Plan {
    // Rune has flags of its own, for pictures in tests. Its help is for a command that starts with
    // one of them.
    let flag = args.iter().find_map(|a| a.to_str().filter(|a| a.starts_with('-')));
    match flag {
        Some("--help" | "-h") => return Plan::Print(HELP.into()),
        Some("--version" | "-V") => return Plan::Print(format!("quire {}", crate::update::CURRENT)),
        _ => {}
    }
    if args.first().is_some_and(|a| a == "mcp") {
        let Some(folder) = args.iter().position(|a| a == "--folder").and_then(|i| args.get(i + 1)).map(PathBuf::from) else {
            return Plan::Stop("Usage: quire mcp --folder <path>".into());
        };
        if !folder.is_dir() {
            return Plan::Stop(format!("quire mcp: {} is not a folder", folder.display()));
        }
        return Plan::Mcp(folder);
    }
    // Rune reads the arguments as text and panics on other bytes.
    match args.iter().find(|a| a.to_str().is_none()) {
        Some(a) => Plan::Stop(format!("quire: the name {} is not UTF-8, so Quire cannot open it", a.to_string_lossy())),
        None => Plan::App,
    }
}

/// Runs `quire mcp`, if that is what was asked. Returns false to start the app instead.
pub fn run_subcommand() -> bool {
    match plan(&std::env::args_os().skip(1).collect::<Vec<_>>()) {
        Plan::App => return false,
        Plan::Print(t) => println!("{t}"),
        Plan::Stop(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
        Plan::Mcp(folder) => {
            if let Err(e) = crate::mcp::serve_stdio(folder) {
                eprintln!("quire mcp: {e}");
                std::process::exit(1);
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_opens_its_folder() {
        let dir = std::env::temp_dir().join(format!("quire-cli-{}", std::process::id()));
        let notes = dir.join("Mine notater æøå 🫐");
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::write(notes.join("Møte 1.MD"), "").unwrap();
        std::fs::write(notes.join("photo.png"), "").unwrap();
        let notes = notes.canonicalize().unwrap();
        let open = |args: &[&str]| target_in(&args.iter().map(|a| a.replace('@', &notes.to_string_lossy())).collect::<Vec<_>>());
        assert_eq!(open(&[]), Ok(None));
        assert_eq!(open(&["@"]), Ok(Some((notes.clone(), None))));
        assert_eq!(open(&["@/../Mine notater æøå 🫐/"]), Ok(Some((notes.clone(), None))));
        assert_eq!(open(&["@/Møte 1.MD"]), Ok(Some((notes.clone(), Some("Møte 1.MD".into())))));
        assert_eq!(open(&["@/photo.png"]), Ok(Some((notes.clone(), None))));
        assert_eq!(open(&["@/Møte 1.MD", "@"]), Ok(Some((notes.clone(), Some("Møte 1.MD".into())))), "the first path opens");
        // A path that is not there gives its name back, so the app can say it.
        assert_eq!(open(&["@/gone.md"]), Err(notes.join("gone.md")));
        assert_eq!(open(&["@/gone.md", "@"]), Ok(Some((notes.clone(), None))));
        assert_eq!(open(&["--unknown"]), Ok(None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_arguments_pick_what_runs() {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        let plan = |args: &[&str]| plan(&args.iter().map(OsString::from).collect::<Vec<_>>());
        assert_eq!(plan(&[]), Plan::App);
        assert_eq!(plan(&[&dir]), Plan::App);
        assert_eq!(plan(&["--snap", "a.png", "--help"]), Plan::App, "Rune has its own help");
        for args in [&["--help"][..], &["-h"], &[&dir, "--help"], &["mcp", "--help"]] {
            // An older Quire starts a downloaded version once and looks for this first word.
            assert!(matches!(plan(args), Plan::Print(t) if t.starts_with("Quire")), "{args:?}");
        }
        assert_eq!(plan(&["--version"]), Plan::Print(format!("quire {}", env!("CARGO_PKG_VERSION"))));
        assert_eq!(plan(&["mcp", "--folder", &dir]), Plan::Mcp(dir.clone().into()));
        for args in [&["mcp"][..], &["mcp", "--folder"], &["mcp", &dir], &["mcp", "--folder", "/no/such/folder"]] {
            assert!(matches!(plan(args), Plan::Stop(_)), "{args:?}");
        }
    }

    /// Old Norwegian file names can have the letters of Latin-1.
    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_utf_8_gets_a_message() {
        use std::os::unix::ffi::OsStringExt;
        let name = OsString::from_vec(b"/no/bl\xe5b\xe6r".to_vec());
        assert!(matches!(plan(&[name.clone()]), Plan::Stop(e) if e.contains("not UTF-8")));
        assert!(matches!(plan(&["mcp".into(), "--folder".into(), name]), Plan::Stop(e) if e.contains("not a folder")));
    }
}
