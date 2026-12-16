// VISIBILITY: LZRPRF-OPEN-SOURCE
//! WINDOW and AGAIN: the words that come out, what is refused, and a start whose input is the descriptor that was handed.
//! SYNC: src/windows.rs
use crate::roles::{Refused, Run};
use crate::windows::*;
use std::io::{Read, Write};
use std::os::fd::OwnedFd;

fn run(root: &std::path::Path, kind: &'static str, profile: &str) -> Run {
    Run { names: Default::default(), home: String::new(),
        settings: String::new(),
        browser: "/Applications/LZRBRWSR.app/Contents/MacOS/lzrbrwsr-bin".into(), arguments: vec!["more".into()], brain: String::new(), own: "/x/lzrbrwsr-layer".into(),
        folder: String::new(), root: root.to_str().unwrap().into(), kind, profile: profile.into(), roots: String::new(), shell: 0, peer: None, trying: false, release: 0, ask: |_, _| Some(false),
    }
}

fn folder(name: &str) -> std::path::PathBuf {
    let at = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("lzrbrwsr-windows.{name}.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(at.join("profiles/0123456789ab")).unwrap();
    at
}

#[test]
fn a_window_is_a_kind_a_profile_there_is_and_a_frame_and_an_address_stays_in_its_own_kind() {
    let at = folder("words");
    std::os::unix::fs::symlink(&at, at.join("profiles/aaaaaaaaaaaa")).unwrap();
    const P: &str = "/Applications/LZRBRWSR.app/Contents/MacOS/lzrbrwsr-bin";
    let of = |run: &Run, fields: [&str; 3], handed| words(run, &fields.map(|f| f.as_bytes().to_vec()), handed).map(|all| all.join(" "));
    let first = run(&at, "run", "");
    for (fields, handed, want) in [
        (["run", "", ""], 0, format!("/x/lzrbrwsr-layer run {P} more")),
        (["tor", "", ""], 0, format!("/x/lzrbrwsr-layer tor {P} more")),
        (["incognito", "0123456789ab", ""], 0, format!("/x/lzrbrwsr-layer incognito --profile 0123456789ab {P} more")),
        (["run", "", "-5 20 800 600"], 1, format!("/x/lzrbrwsr-layer run --open -5 20 800 600 {P} more")),
    ] {
        assert_eq!(of(&first, fields, handed), Ok(want));
    }
    for (fields, handed) in [
        (["behind", "", ""], 0), (["run", "../../x", ""], 0), (["run", "ffffffffffff", ""], 0), (["run", "aaaaaaaaaaaa", ""], 0), (["run", "", "1 2 3"], 1),
        (["run", "", "1 2 0 600"], 1), (["run", "", "--x 2 800 600"], 1), (["run", "", "1 2 800 600"], 0), (["run", "", ""], 1),
        (["incognito", "", "1 2 800 600"], 1), (["run", "0123456789ab", "1 2 800 600"], 1),
    ] {
        assert_eq!(of(&first, fields, handed), Err(Refused::Value), "{fields:?} {handed}");
    }
    let tor = run(&at, "tor", "");
    assert_eq!(of(&tor, ["run", "", "1 2 800 600"], 1), Err(Refused::Value), "a Tor tab's address goes to a Tor window alone");
    assert!(of(&tor, ["tor", "", "1 2 800 600"], 1).is_ok());
    assert_eq!(again_words(&first).unwrap().join(" "), "/usr/bin/open -n /Applications/LZRBRWSR.app");
    assert_eq!(again_words(&run(&at, "run", "0123456789ab")).unwrap().join(" "), format!("/x/lzrbrwsr-layer run --profile 0123456789ab {P} more"));
    std::fs::remove_dir_all(at).unwrap();
}

#[test]
fn the_new_run_gets_the_address_on_its_input_and_is_no_child_of_this_one() {
    let at = folder("opened");
    let program = at.join("program");
    std::fs::write(&program, "#!/bin/sh\nread -r line\nprintf '%s|%s|%s' \"$line\" \"$*\" \"$PPID\" >\"${0%/*}/new\" && mv \"${0%/*}/new\" \"${0%/*}/said\"\n").unwrap();
    std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let mut run = run(&at, "run", "");
    run.own = program.to_str().unwrap().into();
    let (from, mut to) = std::io::pipe().unwrap();
    to.write_all(b"https://a.test/\n").unwrap();
    drop(to);
    opened(&run, &[b"run".to_vec(), Vec::new(), b"1 2 800 600".to_vec()], &[OwnedFd::from(from)]).unwrap();
    let said = (0..1000).find_map(|_| {
        std::thread::sleep(std::time::Duration::from_millis(10));
        let mut text = String::new();
        std::fs::File::open(at.join("said")).ok()?.read_to_string(&mut text).ok()?;
        Some(text)
    }).expect("the new run did not say anything");
    let parts: Vec<&str> = said.split('|').collect();
    assert_eq!(parts[..2], ["https://a.test/", "run --open 1 2 800 600 /Applications/LZRBRWSR.app/Contents/MacOS/lzrbrwsr-bin more"]);
    assert_ne!(parts[2], std::process::id().to_string());
    run.brain = at.join("none").to_str().unwrap().into();
    assert!(words(&run, &[b"run".to_vec(), Vec::new(), Vec::new()], 0).is_ok());
    std::fs::remove_dir_all(at).unwrap();
}
