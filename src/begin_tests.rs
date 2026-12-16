// VISIBILITY: LZRPRF-OPEN-SOURCE
//! SYNC: src/begin.rs
use crate::begin::*;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let at = fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("lzrbrwsr-begin.{name}.{}", std::process::id()));
    let _ = fs::remove_dir_all(&at);
    fs::create_dir_all(&at).unwrap();
    at
}

#[test]
fn a_tree_is_removed_with_its_links_and_not_what_they_lead_to() {
    let at = folder("tree");
    fs::create_dir_all(at.join("kept")).unwrap();
    fs::write(at.join("kept/file"), "x").unwrap();
    fs::create_dir_all(at.join("gone/inner/deep")).unwrap();
    fs::write(at.join("gone/inner/file"), "x").unwrap();
    symlink(at.join("kept"), at.join("gone/inner/link")).unwrap();
    fs::set_permissions(at.join("gone/inner"), fs::Permissions::from_mode(0o500)).unwrap();
    tree_removed(&at.join("gone"));
    assert!(!at.join("gone").exists(), "a folder that may not be written is made so first");
    symlink(at.join("kept"), at.join("way.999999")).unwrap();
    runs_swept(&at);
    assert!(fs::symlink_metadata(at.join("way.999999")).is_err());
    assert_eq!(fs::read(at.join("kept/file")).unwrap(), b"x");
    fs::remove_dir_all(at).unwrap();
}

/// A program in its container could put a link where a folder was while the layer, which is in none, removes it.
#[test]
fn a_folder_swapped_for_a_link_while_it_is_removed_leads_nowhere() {
    let at = folder("swap");
    let kept = at.join("kept");
    fs::create_dir_all(kept.join("sub")).unwrap();
    for n in 0..20 {
        fs::write(kept.join(format!("f{n}")), "x").unwrap();
        fs::write(kept.join(format!("sub/f{n}")), "x").unwrap();
    }
    let over = std::sync::atomic::AtomicBool::new(false);
    let (tree, inner) = (at.join("tree"), at.join("tree/inner"));
    let mut swapped = 0;
    std::thread::scope(|scope| {
        let swaps = scope.spawn(|| {
            let mut swaps = 0;
            while !over.load(std::sync::atomic::Ordering::Relaxed) {
                if fs::rename(&inner, at.join("aside")).is_ok() {
                    swaps += usize::from(symlink(&kept, &inner).is_ok());
                }
                let _ = fs::remove_dir_all(at.join("aside"));
            }
            swaps
        });
        for _ in 0..400 {
            let _ = fs::create_dir_all(inner.join("sub"));
            for n in 0..20 {
                if fs::symlink_metadata(&inner).is_ok_and(|is| is.is_dir()) {
                    let _ = fs::write(at.join(format!("tree/g{n}")), "x");
                }
            }
            tree_removed(&tree);
        }
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        swapped = swaps.join().unwrap();
    });
    println!("swapped {swapped} times");
    assert!(swapped > 10, "{swapped}");
    assert_eq!((fs::read_dir(&kept).unwrap().count(), fs::read_dir(kept.join("sub")).unwrap().count()), (21, 20));
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn only_an_incognito_folder_whose_window_is_gone_is_swept() {
    let at = folder("swept");
    let me = std::process::id();
    for name in [format!("lzrprf-i.{me}.0123456789ab"), "lzrprf-i.999999.0123456789ab".into(), "lzrprf-i.999999.0123456789abcd".into(), "lzrprf-i.x.0123456789ab".into()] {
        fs::create_dir(at.join(name)).unwrap();
    }
    // As its brain leaves it: the brain may not remove the folder itself (profiles::BRAIN), so the files in it go here too.
    fs::create_dir(at.join("lzrprf-i.999999.0123456789ab/cookies.d")).unwrap();
    fs::write(at.join("lzrprf-i.999999.0123456789ab/cookies.d/jar"), "x").unwrap();
    swept(&at);
    assert_eq!(fs::read_dir(&at).unwrap().count(), 3);
    assert!(!at.join("lzrprf-i.999999.0123456789ab").exists());
    assert_eq!(sweeper("/tmp/anything"), 2);
    fs::remove_dir_all(at).unwrap();
}

#[test]
fn a_given_frame_is_said_by_a_plus_after_the_kind() {
    assert_eq!(["window", "window+"], [false, true].map(|framed| window_kind(false, false, framed)).each_ref().map(String::as_str));
    assert_eq!(["incognito", "incognito+"], [false, true].map(|framed| window_kind(false, true, framed)).each_ref().map(String::as_str));
    assert_eq!(["tor", "tor+"], [false, true].map(|framed| window_kind(true, false, framed)).each_ref().map(String::as_str));
}
