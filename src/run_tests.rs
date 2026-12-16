// VISIBILITY: LZRPRF-OPEN-SOURCE
//! SYNC: src/run.rs
use crate::run::*;
use std::path::Path;

#[test]
fn the_words_of_a_start_are_the_ones_lzrprf_takes_and_no_other() {
    let root = Path::new("/Users/someone/.lzrprf");
    let of = |words: &[&str]| parsed(words, root).map(|asked| asked.map(|a| format!("{} {:?} {:?} {} {:?} {:?}", a.kind, a.profile, a.open, a.program, a.arguments, a.trying)).map_err(|why| why[..why.len().min(30)].to_string()));
    let app = "/Applications/LZRBRWSR.app/Contents/MacOS/lzrbrwsr-bin";
    for (words, want) in [
        (&["run", "/p", "--profile", "x"][..], "run None None /p [\"--profile\", \"x\"] None".to_string()),
        (&["run", "--profile", "0123456789ab", "--open", "-5 20 800 600", "/p"], "run Some(\"0123456789ab\") Some(\"-5 20 800 600\") /p [] None".into()),
        (&["incognito"], format!("incognito None None {app} [] None")),
        (&["tor", "--open", "0 0 400 300", "/p"], "tor None Some(\"0 0 400 300\") /p [] None".into()),
        (&["try", "/Users/someone/.lzrprf/st.1", "127.0.0.1:99", "-", "ask", "/p", "a"], "run None None /p [\"a\"] Some((\"/Users/someone/.lzrprf/st.1\", \"127.0.0.1:99\"))".into()),
    ] {
        assert_eq!(of(words), Some(Ok(want)), "{words:?}");
    }
    for words in [&["run"][..], &["run", "--profile", "../x", "/p"], &["run", "--profile"], &["run", "--open", "1 2 3", "/p"], &["run", "--open", "0 0 400 300"], &["run", "--open"]] {
        assert!(of(words).unwrap().is_err(), "{words:?}");
    }
    for words in [&[][..], &["behind"], &["log"], &["try", "/tmp/x", "-", "-", "ask", "/p"], &["try", "/Users/someone/.lzrprf/../x", "-", "-", "ask", "/p"], &["try", "/Users/someone/.lzrprf/a/b", "-", "-", "ask", "/p"], &["try", "/Users/someone/.lzrprf/a", "1.1.1.1:1", "-", "ask", "/p"], &["try", "/Users/someone/.lzrprf/a", "-", "a.test", "ask", "/p"]] {
        assert_eq!(of(words), None, "{words:?}");
    }
}

#[test]
fn what_the_role_says_is_held_to_its_form() {
    let read = |text: &str, typed| words_read(text.as_bytes(), typed).map(|w| format!("{}|{}|{}", w.url, w.frame, w.source));
    assert_eq!(read("\nnone\na\nb", false).as_deref(), Some("|none|a\nb"));
    assert_eq!(read("https://a.test/\n-1 2 800 600\nx", true).as_deref(), Some("https://a.test/|-1 2 800 600|x"));
    for (said, typed) in [("", false), ("\nnone\n", false), ("\nbig\nx", false), ("\n1 2 3 4; x\nx", false), ("https://a.test/\nnone\nx", false), ("https://a test/\nnone\nx", true), ("-\nnone\nx", true), ("\nnone\nx\0y", false)] {
        assert_eq!(read(said, typed), None, "{said:?}");
    }
}

/// lzrprf started as lzr runs the browser's program beside it with the words given, and nothing else; in an application
/// bundle only the one its release file names by its SHA-256.
#[test]
fn lzr_runs_only_the_browsers_program_beside_lzrprf() {
    let at = std::env::temp_dir().join(format!("lzrprf-lzr-{}", std::process::id()));
    let given = ["help".to_string(), "two words".to_string()];
    let plain = at.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let own = plain.join("lzrprf").to_str().unwrap().to_string();
    let brain = plain.join("lzrprf-native").to_str().unwrap().to_string();
    assert_eq!(lzr(&own, &given), Ok(vec![brain.clone(), "lzr".into(), "help".into(), "two words".into()]), "outside a bundle, the program beside it");
    let bundle = at.join("B.app/Contents");
    std::fs::create_dir_all(bundle.join("MacOS")).unwrap();
    std::fs::create_dir_all(bundle.join("Resources")).unwrap();
    let own = bundle.join("MacOS/lzrprf").to_str().unwrap().to_string();
    let brain = bundle.join("MacOS/lzrprf-native").to_str().unwrap().to_string();
    std::fs::write(&brain, b"the browser's program").unwrap();
    std::fs::write(bundle.join("Resources/release"), format!("file lzrprf-native {}\n", "0".repeat(64))).unwrap();
    assert!(lzr(&own, &given).is_err(), "a program the release does not name");
    std::fs::write(bundle.join("Resources/release"), format!("file lzrprf-native {}\n", crate::files::sum_of(&brain).unwrap())).unwrap();
    assert_eq!(lzr(&own, &given), Ok(vec![brain.clone(), "lzr".into(), "help".into(), "two words".into()]), "the one it names");
    std::fs::remove_file(&brain).unwrap();
    std::os::unix::fs::symlink("/bin/sh", &brain).unwrap();
    assert!(lzr(&own, &given).is_err(), "a link in its place");
    std::fs::remove_dir_all(&at).unwrap();
}
