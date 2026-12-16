// VISIBILITY: LZRPRF-OPEN-SOURCE
//! WINDOW and AGAIN: a new run of the program of its own, which goes through every check of a start itself. They stand here
//! because a child of a contained process is contained. The brain says the kind, a profile's id and a frame, each held to
//! its form; a pulled tab's address comes by a descriptor, never in the words (every user can read those), and goes only to a
//! window of this one's own kind and profile, so that no address leaves a Tor or an incognito window for another.
//! SYNC: README.md (WINDOW, AGAIN)
use crate::roles::{Refused, Run};
use crate::{contain, own, sys};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;

/// How many windows one window may open.
pub const MOST: u32 = 32;

/// "X Y W H" as a window says its frame.
fn frame(text: &str) -> bool {
    let digits = |t: &str, most: usize| (1..=most).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = text.split(' ').collect();
    parts.len() == 4 && parts[..2].iter().all(|t| digits(t.strip_prefix('-').unwrap_or(t), 5)) && parts[2..].iter().all(|t| t.len() > 1 && !t.starts_with('0') && digits(t, 5))
}

/// The folder of a profile there is: it stands in the state folder, the user's own and no link.
pub fn profile(root: &str, id: &str) -> Option<String> {
    let own = |path: &str| std::fs::symlink_metadata(path).is_ok_and(|is| is.is_dir() && is.uid() == sys::uid());
    let folder = format!("{root}/profiles/{id}");
    (id.len() == 12 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) && own(&format!("{root}/profiles")) && own(&folder)).then_some(folder)
}

/// The words of the new run, from WINDOW's fields: kind, profile ("" for the first), frame ("" unless a tab is pulled).
pub fn words(run: &Run, fields: &[Vec<u8>], handed: usize) -> Result<Vec<String>, Refused> {
    let [kind, id, at] = fields else { return Err(Refused::Value) };
    let text = |of| std::str::from_utf8(of).map_err(|_| Refused::Value);
    let (kind, id, at) = (text(kind)?, text(id)?, text(at)?);
    let known = matches!(kind, "run" | "incognito" | "tor") && (id.is_empty() || profile(&run.root, id).is_some()) && (at.is_empty() || frame(at));
    let pulled = handed == 1;
    if !known || handed > 1 || pulled == at.is_empty() || (pulled && (kind != run.kind || id != run.profile)) {
        return Err(Refused::Value);
    }
    let mut all = vec![run.own.clone(), kind.to_string()];
    for (word, value) in [("--profile", id), ("--open", at)] {
        if !value.is_empty() {
            all.extend([word.to_string(), value.to_string()]);
        }
    }
    all.push(run.browser.clone());
    all.extend(run.arguments.iter().cloned());
    Ok(all)
}

pub fn opened(run: &Run, fields: &[Vec<u8>], handed: &[OwnedFd]) -> Result<(), Refused> {
    let words = words(run, fields, handed.len())?;
    own::apart(handed.first().map(AsRawFd::as_raw_fd), &words).then_some(()).ok_or(Refused::NotStarted)
}

/// What starts the application again: macOS opens it at the place it ran from, or the profile's window is started by its id.
pub fn again_words(run: &Run) -> Option<Vec<String>> {
    if !run.profile.is_empty() {
        return Some([&run.own, "run", "--profile", &run.profile, &run.browser].into_iter().map(String::from).chain(run.arguments.iter().cloned()).collect());
    }
    let app = contain::own_of(&run.browser);
    app.ends_with(".app").then(|| ["/usr/bin/open", "-n", app].map(String::from).to_vec())
}
