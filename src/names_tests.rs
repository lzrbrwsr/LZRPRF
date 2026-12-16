// VISIBILITY: LZRPRF-OPEN-SOURCE
//! names.rs: a names file is taken whole or not at all, and the window is not started without it.
//! SYNC: src/names.rs ; src/main.rs (the start)
use crate::names::{file_of, of_text, read, Names};

/// An application folder of the test's own with its program, and the names file when `text` is some.
fn application(name: &str, text: Option<&[u8]>) -> (std::path::PathBuf, String) {
    let app = std::env::temp_dir().join(format!("layer-names-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app);
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::create_dir_all(app.join("Contents/Resources")).unwrap();
    if let Some(text) = text {
        std::fs::write(app.join("Contents/Resources/layer-names"), text).unwrap();
    }
    let program = app.join("Contents/MacOS/program").to_str().unwrap().to_string();
    (app, program)
}

#[test]
fn the_names_are_read_from_the_applications_resources() {
    let (app, program) = application("good", Some(b"# what a window may touch\n\nshared one\nshared two\nshared one\nsettings three\ntried four.pub\nmodule five\nlooked Library/Application Support/Six\n"));
    assert_eq!(file_of(&program), app.join("Contents/Resources/layer-names"));
    let names = read(&program);
    std::fs::remove_dir_all(&app).unwrap();
    let words = |all: &[&str]| all.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    assert_eq!(names, Some(Names { shared: words(&["one", "two"]), settings: words(&["three"]), tried: words(&["four.pub"]), modules: words(&["five"]), looked: words(&["Library/Application Support/Six"]) }));
}

/// A list that protects must never be emptied by a broken file: every fault stops the window instead.
#[test]
fn a_missing_or_broken_names_file_starts_no_window() {
    for (name, text) in [("missing", None), ("empty-list", Some(&b"other one\n"[..])), ("slash", Some(b"shared a/b\n")), ("quote", Some(b"shared a\"b\n")),
        ("paren", Some(b"shared a)b\n")), ("dot", Some(b"shared ..\n")), ("upper", Some(b"shared A\n")), ("space", Some(b"shared a b\n")), ("bare", Some(b"shared\n")),
        ("long", Some(format!("shared {}\n", "a".repeat(65)).into_bytes().leak())), ("binary", Some(b"shared \xff\n")), ("looked-up", Some(b"looked Library/../x\n")), ("looked-root", Some(b"looked /etc\n")),
        ("looked-quote", Some(b"looked a\"b\n")), ("looked-paren", Some(b"looked a)b\n")), ("looked-double", Some(b"looked a//b\n")), ("looked-backslash", Some(b"looked a\\b\n"))] {
        let (app, program) = application(name, text);
        assert_eq!(read(&program), None, "{name}");
        std::fs::remove_dir_all(&app).unwrap();
    }
    // A link in its place, a folder, and a file past its most.
    let (app, program) = application("link", None);
    std::os::unix::fs::symlink("/etc/hosts", app.join("Contents/Resources/layer-names")).unwrap();
    assert_eq!(read(&program), None, "a link");
    std::fs::remove_file(app.join("Contents/Resources/layer-names")).unwrap();
    std::fs::create_dir(app.join("Contents/Resources/layer-names")).unwrap();
    assert_eq!(read(&program), None, "a folder");
    std::fs::remove_dir(app.join("Contents/Resources/layer-names")).unwrap();
    std::fs::write(app.join("Contents/Resources/layer-names"), "shared one\n".repeat(7000)).unwrap();
    assert_eq!(read(&program), None, "too large");
    std::fs::remove_dir_all(&app).unwrap();
    assert_eq!(of_text(""), Some(Names::default()), "a file of no names is whole: it allows nothing beyond the layer's own");
}

/// The window's start reads the names before there is a brain, and refuses without them.
#[test]
fn the_start_refuses_without_the_names() {
    let (app, program) = application("start", None);
    assert!(crate::contain::held().is_some(), "the shell the start needs is here, so only the names are missing");
    let folder = app.join("state");
    std::fs::create_dir(&folder).unwrap();
    let ended = crate::hold("/usr/bin/false", &["1", folder.to_str().unwrap(), "-", "-", "-", "-", "-", &program]);
    let left = std::fs::read_dir(&folder).unwrap().count();
    std::fs::remove_dir_all(&app).unwrap();
    assert_eq!((ended, left), (1, 0), "refused before anything was started or written");
}
