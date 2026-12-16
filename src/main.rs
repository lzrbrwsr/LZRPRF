// VISIBILITY: LZRPRF-OPEN-SOURCE
// LOG-FORMAT-EXEMPT(lines of a test run read by the self-test or its unit tests from stderr, and a refusal to the terminal of whoever started it; lzrprf's own log lines are stamped through stamp::utc_now)
//! The layer. It starts the brain and every other program in a container and answers the brain's asks over one pair of
//! sockets. What each message means and why each part stands here: README.md.
//! SYNC: README.md
#![cfg_attr(not(test), deny(dead_code))]    // what the program does not use is not shipped

#[macro_use]
mod say;
/// What the brain has as its end of the link: here the processes are this one's own.
mod child {
    pub use crate::sys::{kill, waitpid};

    /// The layer finds and connects itself.
    pub fn found(_: &str) -> Option<Result<Vec<crate::lookup::Place>, &'static str>> {
        None
    }
    pub fn reached(_: &str, _: &[crate::lookup::Place], _: std::time::Instant) -> Option<Option<(std::net::TcpStream, String)>> {
        None
    }
}
mod address;
mod ask;
mod begin;
mod carry;
#[cfg(test)]
mod begin_tests;
mod fault_words;
mod files;
mod connect;
mod contain;
mod digest;
mod frame;
#[cfg(test)]
mod frame_tests;
mod layer;
#[cfg(all(target_os = "macos", any(test, feature = "looked")))]
mod looked;
#[cfg(test)]
mod layer_tests;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]    // the step before a container is macOS's
mod own;
mod place;
#[cfg(test)]
mod place_tests;
#[allow(dead_code)]    // SHARED: the browser's program uses the rest
mod lookup;
mod names;
#[cfg(test)]
mod names_tests;
mod reach;
mod route;
mod profile;
mod profiles;
mod lines;
#[cfg(test)]
mod lines_tests;
#[cfg(test)]
mod window_tests;
#[allow(dead_code)]    // SHARED: the browser's program uses the rest (presses told to a shell)
mod keys;
#[cfg(test)]
mod keys_tests;
mod terminal;
#[cfg(test)]
mod terminal_tests;
mod pty;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]    // the model runs on macOS alone (sandbox-exec)
mod model;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]    // launchd is macOS's
mod launchd;
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]    // the look is macOS's
mod look;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod launchd_tests;
#[cfg(test)]
mod model_tests;
mod roles;
mod run;
#[cfg(test)]
mod run_tests;
mod signed;
#[allow(dead_code)]    // SHARED: the browser's program uses the rest
mod sounding;
mod stamp;
mod started;
#[allow(dead_code)]    // SHARED: the browser's program uses the rest
mod sys;
mod windows;
#[cfg(test)]
mod windows_tests;

use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::sync::Arc;

fn main() {
    let began = std::process::id();
    std::panic::set_hook(Box::new(move |panic| {
        fault_words::copy_ended(began);
        fault_words::said(panic);    // the place and the kind; then the process aborts, as Cargo.toml has it
    }));
    let words: Vec<String> = std::env::args().skip(1).collect();
    if std::env::args_os().next().is_some_and(|first| std::path::Path::new(&first).file_name() == Some("lzr".as_ref())) {
        std::process::exit(run::lzr_started(&words));    // started through lzr's link on a shell's PATH
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    std::process::exit(match words.as_slice() {
        ["inside", step @ ..] => own::step(step),
        ["hold", brain, behind @ ..] if behind.len() >= 8 => hold(brain, behind),
        words => run::command(words).unwrap_or(2),
    });
}

/// In a build of tests this program is the tests' own, whose main is not ours: its start takes the steps up first, so a role
/// the layer starts through this program ("inside gate ...", the role "picture") runs the same code in the same container.
/// The brain's tests have the same. It is in no other build.
#[cfg(test)]
mod in_tests {
    use std::ffi::{c_char, c_int, CStr};

    extern "C" fn first(count: c_int, words: *const *const c_char) {
        // SAFETY: as below; the first word is the program's name.
        if count >= 1 && unsafe { CStr::from_ptr(*words) }.to_string_lossy().ends_with("/thinking-server") {
            std::process::exit(crate::model_tests::stand_in());    // LZRGNT's runtime, as model_tests.rs stands in for it
        }
        if count >= 1 && unsafe { CStr::from_ptr(*words) }.to_string_lossy().ends_with("/launchctl") {
            std::process::exit(crate::launchd_tests::stand_in());    // launchctl, as launchd_tests.rs stands in for it
        }
        if count >= 1 && unsafe { CStr::from_ptr(*words) }.to_string_lossy().ends_with("/lzr") {
            // SAFETY: as below.
            let given: Vec<String> = (1..count as usize).map(|at| unsafe { CStr::from_ptr(*words.add(at)) }.to_string_lossy().into_owned()).collect();
            std::process::exit(crate::run::lzr_started(&given));    // lzr, as main has it
        }
        if count < 2 {
            return;
        }
        // SAFETY: the system hands a program's initialisers its words as it hands them to main.
        let given: Vec<String> = (1..count as usize).map(|at| unsafe { CStr::from_ptr(*words.add(at)) }.to_string_lossy().into_owned()).collect();
        if given[0] == "inside" && given.iter().all(|word| word != "--quiet") {    // cargo's own words, when a test's name is asked for
            let given: Vec<&str> = given.iter().map(String::as_str).collect();
            std::process::exit(crate::own::step(&given[1..]));
        }
    }
    #[used]
    #[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
    #[cfg_attr(not(target_os = "macos"), link_section = ".init_array")]
    static FIRST: extern "C" fn(c_int, *const *const c_char) = first;
}

/// "hold BRAIN" and the words of "behind": TRYING FOLDER PEER ANSWER WINDOW BASE PROFILE PROGRAM and
/// its arguments. Standard input comes from the window and standard output goes to it. It ends when the brain does.
fn hold(brain: &str, behind: &[&str]) -> i32 {
    let [trying, folder, peer, _, _, base, profile, browser, arguments @ ..] = behind else { return 2 };
    let Some(shell) = contain::held() else { return 1 };
    let incognito = *base != "-";
    let root = if incognito { base } else { folder }.to_string();
    let profile = if matches!(*profile, "-" | "first") { "" } else { profile };
    // The folder of the profile, for an incognito window that of the one it was opened from.
    let Some(settings) = (if profile.is_empty() { Some(root.clone()) } else { windows::profile(&root, profile) }) else { return 1 };
    let roots = if *peer == "-" { profiles::ROOTS.to_string() } else { format!("{}/authority.pem", if incognito { base } else { folder }) };
    let peer = if *trying == "1" { peer.parse().ok() } else { None };
    // The names the layer enforces for this browser: without them whole, no window (names.rs).
    let Some(names) = names::read(browser) else { return 1 };
    let run = roles::Run { browser: browser.to_string(), arguments: arguments.iter().map(|word| word.to_string()).collect(), brain: brain.to_string(), own: own::myself(), folder: if incognito { folder.to_string() } else { settings.clone() }, settings, roots, shell, peer, trying: *trying == "1", names, ask: if *trying == "1" { |_, _| Some(false) } else { ask::yes }, release: roles::release_file(browser).map_or(0, |file| place::release(&file)),
        root, profile: profile.to_string(),
        // getpwuid, never a variable: the brain's words do not say whose home it is
        home: crate::files::home().map(|h| h.to_string_lossy().into_owned()).unwrap_or_default(),
        // Read before there is a brain, which could write the file.
        kind: if !incognito { "run" } else if std::fs::symlink_metadata(format!("{folder}/torwindow")).is_ok_and(|is| is.is_file()) { "tor" } else { "incognito" } };
    extern "C" {
        fn getppid() -> i32;
    }
    // SAFETY: getppid takes nothing. The window's process started this one.
    let parent = unsafe { getppid() };
    // SAFETY: this process's own standard input and output, open to its end.
    let window = unsafe { [BorrowedFd::borrow_raw(0), BorrowedFd::borrow_raw(1)] };
    let dir = std::path::PathBuf::from(&run.folder);
    let root = run.root.clone();
    if !incognito {
        look_noted(std::path::Path::new(&root));
    }
    let over = run_brain(run, &["brain"], behind, &window, || {
        let held = started::holds(&dir, || {});
        if *trying == "1" {
            eprintln!("test layer holds {held}");
        }
        held
    });
    if !incognito {
        look_noted(std::path::Path::new(&root));
    }
    match over {
        Some(Over { end, again, left }) => {
            if let Err(why) = end {
                eprintln!("{} WARN [lzrbrwsr layer] intention=answer the brain to its end action=read its next message observed={why}; the window's run is over", stamp::utc_now());
            }
            if let Some(left) = left {
                left.read_on(&root, true);
                return 0;    // the window is closed long since, and the installer said what it did
            }
            if let Some(command) = again.filter(|_| *trying != "1") {
                own::again(&[parent], &command);
            }
            0
        }
        None => 1,
    }
}

/// The brain keeps the answer to "May lzrprf look for a newer release" in the file "look", and could take it away unasked. So the
/// layer writes each change of it in "layer.log", which no brain may write: at the start and the end of a run, when the answer
/// is another than the last one there.
fn look_noted(root: &std::path::Path) {
    use std::io::{Read, Write};
    use std::os::unix::fs::OpenOptionsExt;
    let open = |name: &str, how: &mut std::fs::OpenOptions| how.mode(0o600).custom_flags(place::NOFOLLOW | place::NONBLOCK).open(root.join(name)).ok().filter(|file| file.metadata().is_ok_and(|is| is.is_file()));
    let read = |name: &str, most: u64| {
        let mut got = Vec::new();
        open(name, std::fs::OpenOptions::new().read(true)).and_then(|file| file.take(most).read_to_end(&mut got).ok());
        String::from_utf8_lossy(&got).into_owned()
    };
    let now: String = read("look", 300).lines().next().unwrap_or("none").chars().filter(|c| c.is_ascii_graphic() || *c == ' ').collect();
    let said = format!("observed={now}");
    let log = read("layer.log", 1024 * 1024);
    let last = log.lines().last().unwrap_or("observed=none");
    if last.ends_with(&said) && last.matches("observed=").count() == 1 {
        return;
    }
    if let Some(mut file) = open("layer.log", std::fs::OpenOptions::new().append(true).create(true)) {
        let _ = writeln!(file, "{} INFO [lzrbrwsr layer] intention=know whether newer releases are looked for action=read the answer kept in look {said}", stamp::utc_now());
    }
}

/// A run that is over: why, the words that start the application again, and an installer that may still run.
struct Over {
    end: std::io::Result<()>,
    again: Option<Vec<String>>,
    left: Option<place::Installing>,
}

/// Starts the brain in its container, asks the system whether it and (`holds`) the others hold, says HELLO and answers the brain to its end: what
/// `serve` said. Nothing when the brain could not be started or is not contained, and then it was told nothing.
fn run_brain(run: roles::Run, brain_words: &[&str], hello: &[&str], window: &[BorrowedFd], holds: impl FnOnce() -> bool) -> Option<Over> {
    let mut command = roles::brain(&run)?;
    command.extend(brain_words.iter().map(|word| word.to_string()));
    let told: Vec<(String, String)> = std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))).collect();
    let told: Vec<(&str, &str)> = told.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let (ours, theirs) = sys::pair().ok()?;
    // Its input is the link; it has no limits of a page: it runs as long as its window and keeps files.
    let brain = contain::start(&contain::Start { command: &command, told: &told, input: Some(theirs.as_fd().as_raw_fd()), output: None, error: Some(2), limits: None })?;
    drop(theirs);
    let layer = Arc::new(layer::Layer::new(ours, run, brain));
    let said = (holds() && contain::inside(brain, false)).then(|| {
        let fields: Vec<&[u8]> = [layer::VERSION].into_iter().chain(hello.iter().map(|word| word.as_bytes())).collect();
        layer.say(layer::HELLO, 0, &fields, window);
        let end = layer.serve();
        Over { end, again: layer.again(), left: layer.left() }
    });
    // SAFETY: this process's own child, not reaped before; its link is closed, and it is ended when it does not end by itself.
    unsafe {
        for _ in 0..if said.is_some() { 200 } else { 0 } {
            if sys::waitpid(brain, std::ptr::null_mut(), 1) != 0 {
                return said;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        sys::kill(brain, 9);
        while sys::waitpid(brain, std::ptr::null_mut(), 0) < 0 && sys::last_error() == 4 {}
    }
    said
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    #[test]
    fn a_change_of_the_answer_about_updates_is_one_line_of_the_layers_own() {
        let root = crate::layer_tests::folder("look");
        let lines = || std::fs::read_to_string(root.join("layer.log")).unwrap_or_default().lines().map(|line| line.split_once("observed=").unwrap().1.to_string()).collect::<Vec<_>>();
        super::look_noted(&root);
        assert!(lines().is_empty(), "no answer yet, and none before");
        for (answer, all) in [(Some("yes https://a.test/n\n"), 1), (Some("yes https://a.test/n\n"), 1), (Some("no"), 2), (None, 3), (None, 3)] {
            match answer {
                Some(text) => std::fs::write(root.join("look"), text).unwrap(),
                None => drop(std::fs::remove_file(root.join("look"))),
            }
            super::look_noted(&root);
            assert_eq!(lines().len(), all, "{answer:?}");
        }
        assert_eq!(lines(), ["yes https://a.test/n", "no", "none"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// No dependency, no file of another crate, and the mark on every file.
    #[test]
    fn the_layer_stands_alone_and_is_marked() {
        let manifest = include_str!("../Cargo.toml");
        let after = manifest.split("[dependencies]\n").nth(1).unwrap();
        assert!(after.trim_start().starts_with("[[bin]]"), "the layer takes no dependency");
        for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let file = entry.unwrap().path();
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(text.lines().next().unwrap().contains("VISIBILITY: LZRPRF-OPEN-SOURCE"), "{} carries no mark", file.display());
            assert!(!text.contains(concat!("#[", "path")), "{} takes a file from elsewhere", file.display());
        }
    }
}
