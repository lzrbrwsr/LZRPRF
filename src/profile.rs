// VISIBILITY: LZRPRF-OPEN-SOURCE
//! PROFILE: the brain may not write another profile's folder, so a profile is made, renamed or removed by a role of the closed
//! program in a container that holds the profiles' folder alone, with no network, and only after the user's yes to a question
//! of the layer's own. The layer reads the name the question shows itself. What the role says goes back to the brain unread.
//! SYNC: README.md (PROFILE)
use crate::roles::{Refused, Run};
use crate::{contain, profiles, started, sys, windows};
use std::io::Read;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};

/// DECLARED(the longest name the browser gives a profile)
const LONGEST: usize = 32;
/// A removal deletes a whole profile's files.
const SECONDS: f64 = 120.0;
const SAID: usize = 4096;

/// A name that can stand in the question: short, one line, with no character that hides, turns or joins what is around it.
fn shown(name: &[u8]) -> Option<&str> {
    let name = std::str::from_utf8(name).ok()?;
    let hidden = |c: char| c.is_control() || matches!(u32::from(c), 0xAD | 0x34F | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x115F | 0x1160 | 0x17B4 | 0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFFB | 0xE0000..=0xE0FFF);
    ((1..=LONGEST).contains(&name.chars().count()) && !name.contains(['“', '”', '"']) && !name.chars().any(hidden)).then_some(name)
}

/// The name a profile has now, read by the layer: no link is followed, and one that cannot be shown is named by its folder.
fn named(root: &str, id: &str) -> String {
    let file = if id == "first" { format!("{root}/profiles/first") } else { format!("{root}/profiles/{id}/name") };
    let mut bytes = Vec::new();
    if let Ok(file) = std::fs::OpenOptions::new().read(true).custom_flags(crate::place::NOFOLLOW | crate::place::NONBLOCK).open(file) {
        if file.metadata().is_ok_and(|is| is.is_file()) {
            let _ = file.take(400).read_to_end(&mut bytes);
        }
    }
    let line = bytes.split(|byte| *byte == b'\n').next().unwrap_or_default();
    shown(line).map_or_else(|| if id == "first" { "First profile".into() } else { format!("Profile {id}") }, String::from)
}

/// The question, its button and the role's words, from PROFILE's fields: make, rename or remove; the id; the new name.
pub fn question(run: &Run, fields: &[Vec<u8>]) -> Result<(String, &'static str, [String; 3]), Refused> {
    let [what, id, name] = fields else { return Err(Refused::Value) };
    let (Ok(what), Ok(id)) = (std::str::from_utf8(what), std::str::from_utf8(id)) else { return Err(Refused::Value) };
    let known = windows::profile(&run.root, id).is_some();
    // An incognito or a Tor window changes nothing that stays.
    if run.kind != "run" {
        return Err(Refused::Value);
    }
    let (says, button) = match what {
        "make" if id.is_empty() => (format!("A window of LZRBRWSR asks to make a profile called “{}”.\n\nIt gets a folder of its own on this computer.", shown(name).ok_or(Refused::Value)?), "Make"),
        "rename" if known || id == "first" => (format!("A window of LZRBRWSR asks to rename the profile “{}” to “{}”.", named(&run.root, id), shown(name).ok_or(Refused::Value)?), "Rename"),
        "remove" if known && id != run.profile && name.is_empty() => (format!("A window of LZRBRWSR asks to remove the profile “{}” (its folder is {id}).\n\nIts bookmarks, history, log, home page, search address and all that is kept for it are deleted from this computer. This cannot be undone.", named(&run.root, id)), "Remove"),
        _ => return Err(Refused::Value),
    };
    Ok((says, button, [what.to_string(), id.to_string(), String::from_utf8_lossy(name).into_owned()]))
}

/// What the role said, after a yes.
pub fn changed(run: &Run, fields: &[Vec<u8>]) -> Result<Vec<u8>, Refused> {
    let (says, button, [what, id, name]) = question(run, fields)?;
    if !(run.ask)(&says, button).ok_or(Refused::TooMany)? {
        return Err(Refused::No);
    }
    let all = format!("{}/profiles", run.root);
    // Its rights are on the folder itself, so it must be there, the user's own and no link, before the container is made.
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&all);
    if !std::fs::symlink_metadata(&all).is_ok_and(|is| is.is_dir() && is.uid() == sys::uid()) {
        return Err(Refused::Value);
    }
    let command = contain::contain_alone(&run.brain, profiles::PROFILES_ROLE, "profiles", &[&run.root, &what, &id, &name], &[("PROFILES", &all), ("ROOT", &run.root)]).ok_or(Refused::NotStarted)?;
    let role = started::Run { command, kind: Some(&started::PROFILE), given: Vec::new() };
    let (said, well) = started::said_inside(SECONDS, &role).ok_or(Refused::NotContained)?;
    if well && said.len() <= SAID { Ok(said) } else { Err(Refused::NotStarted) }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_question_names_what_the_layer_read_and_nothing_hidden_stands_in_it() {
        let at = crate::layer_tests::folder("profile");
        let id = "0123456789ab";
        let file = at.join(format!("profiles/{id}/name"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "Work\nmore").unwrap();
        let run = crate::layer_tests::run(&at);
        let asked = |run: &Run, what: &str, id: &str, name: &str| question(run, &[what.into(), id.into(), name.into()]).map(|(says, button, _)| (says, button));
        let (says, button) = asked(&run, "remove", id, "").unwrap();
        assert!(button == "Remove" && says.contains("“Work”") && says.contains(id) && says.contains("cannot be undone"), "{says}");
        assert!(asked(&run, "rename", id, "Häät 2026").unwrap().0.ends_with("“Work” to “Häät 2026”."));
        assert!(asked(&run, "rename", "first", "x").unwrap().0.contains("“First profile”"));
        assert!(asked(&run, "make", "", "x").is_ok());
        for (what, id, name) in [("remove", "first", ""), ("remove", "../../x", ""), ("remove", "0123456789ac", ""), ("remove", id, "x"), ("make", id, "x"), ("make", "", ""), ("other", id, "x"),
            ("make", "", "a\nb"), ("make", "", "a\u{202e}b"), ("make", "", "a\u{200b}b"), ("make", "", "a” to “b"), ("make", "", "123456789012345678901234567890123")] {
            assert!(asked(&run, what, id, name).is_err(), "{what} {id} {name:?}");
        }
        assert!(asked(&Run { profile: id.into(), ..crate::layer_tests::run(&at) }, "remove", id, "").is_err(), "its own window's");
        assert!(asked(&Run { kind: "incognito", ..crate::layer_tests::run(&at) }, "make", "", "x").is_err());
        std::fs::write(&file, "a\u{202e}b").unwrap();
        assert!(asked(&run, "remove", id, "").unwrap().0.contains(&format!("“Profile {id}”")), "a kept name that cannot be shown");
        std::fs::remove_file(&file).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", &file).unwrap();
        assert!(asked(&run, "remove", id, "").unwrap().0.contains(&format!("“Profile {id}”")), "no link is followed");
        // No yes, no change: not even the profiles' folder is made.
        std::fs::remove_dir_all(at.join("profiles")).unwrap();
        assert!(matches!(changed(&run, &["make".into(), "".into(), "x".into()]), Err(Refused::No)));
        assert!(!at.join("profiles").exists());
        std::fs::remove_dir_all(at).unwrap();
    }
}
