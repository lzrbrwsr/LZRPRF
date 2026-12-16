// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The browser's tool for the person's launchd jobs (role "launchd"). The browser names a verb and a job's label, nothing else; lzrprf chooses
//! launchctl's every word. `off` reads the job's property list and program from launchd itself, asks the person in
//! lzrprf's own dialog, and records the list and its SHA-256 in lzrprf's folder before launchctl runs; `in` loads again
//! only what lzrprf recorded, unchanged and in a folder launchd reads jobs from. launchctl runs as the person, outside a
//! container: what it does is the person's, as a shell is (layer.rs `kept`).
use crate::contain::Limits;
use crate::roles::{Ready, Refused, Run};
use std::path::{Path, PathBuf};

/// Under the person's home: lzrprf's records of the jobs it switched off. The browser's container is denied it
/// (profiles.rs BRAIN).
pub const JOBS: &str = ".lzrprf/lzrprf-jobs";
/// The folders launchd reads the person's jobs from: under the home, and the computer's.
const AGENTS: [&str; 2] = ["Library/LaunchAgents", "/Library/LaunchAgents"];
/// The most of launchctl's answer to `print` that is read: 1 MiB.
const PRINT_MOST: usize = 1 << 20;

/// What lzrprf does before it starts launchctl, on the role's own thread: the question and its button, and its own
/// record of the job written or removed.
#[derive(Debug, Clone, PartialEq)]
pub struct Before {
    pub ask: Option<(String, &'static str)>,
    pub record: Option<(PathBuf, String)>,
    pub forget: Option<PathBuf>,
    /// The file lzrprf opens itself and hands the program as its input (look.rs `opened`).
    pub input: Option<PathBuf>,
}

/// launchctl: the system's, or in a test the stand-in beside the test's home (launchd_tests.rs).
pub fn launchctl(run: &Run) -> String {
    if cfg!(test) {
        format!("{}/launchctl", run.home)
    } else {
        "/bin/launchctl".to_string()
    }
}

/// A job's label: 1 to 255 of A-Z a-z 0-9 . _ -, not starting with a dot.
pub fn label(value: &[u8]) -> Option<&str> {
    let fits = (1..=255).contains(&value.len()) && value[0] != b'.' && value.iter().all(|b| b.is_ascii_alphanumeric() || b".-_".contains(b));
    fits.then(|| std::str::from_utf8(value).ok()).flatten()
}

/// The job's property list and program, as launchd says them (`launchctl print gui/UID/LABEL`).
pub fn printed(run: &Run, target: &str) -> Option<(String, String)> {
    let said = std::process::Command::new(launchctl(run)).args(["print", target]).env_clear().output().ok()?;
    let text = String::from_utf8_lossy(&said.stdout[..said.stdout.len().min(PRINT_MOST)]).into_owned();
    let of = |name: &str| text.lines().find_map(|line| line.trim().strip_prefix(name).map(|rest| rest.trim().to_string()));
    Some((of("path = ").unwrap_or_default(), of("program = ").unwrap_or_default()))
}

/// lzrprf's record of a job it switched off: its property list's path and SHA-256 (`-` for none), a line each.
fn record(run: &Run, label: &str) -> PathBuf {
    Path::new(&run.home).join(JOBS).join(label)
}

/// What `before` says done: the record written, by a new name renamed into place, or removed. False when it was not.
pub fn done(before: &Before) -> bool {
    use std::os::unix::fs::DirBuilderExt;
    if let Some((file, text)) = &before.record {
        let Some(folder) = file.parent() else { return false };
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder);
        let new = file.with_extension(format!("new{}", std::process::id()));
        if std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, file)).is_err() {
            let _ = std::fs::remove_file(&new);
            return false;
        }
    }
    if let Some(file) = &before.forget {
        let _ = std::fs::remove_file(file);
    }
    true
}

/// Whether `path` is a property list in a folder launchd reads the person's jobs from: directly in it, no link.
fn in_agents(run: &Run, path: &str) -> bool {
    let at = Path::new(path);
    let folder = at.parent().and_then(Path::to_str).unwrap_or_default();
    let named = at.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".plist") && !n.starts_with('.'));
    named && AGENTS.iter().any(|agents| folder == if agents.starts_with('/') { agents.to_string() } else { format!("{}/{agents}", run.home) })
}

/// `START launchd VERB WHAT`.
pub fn ready(run: &Run, values: &[Vec<u8>], limits: Limits) -> Result<Ready, Refused> {
    let [verb, what] = values else { return Err(Refused::Value) };
    let (lc, uid) = (launchctl(run), crate::sys::uid());
    let domain = format!("gui/{uid}");
    let made = |words: &[&str], before: Option<Before>| {
        let command = [lc.as_str()].iter().chain(words).map(|w| w.to_string()).collect();
        Ok(Ready { role: "launchd", terminal: None, command, told: Vec::new(), limits, model: None, before })
    };
    if verb.as_slice() == b"print" {
        return match what.as_slice() {
            b"jobs" => made(&["print", &domain], None),
            b"system" => made(&["print", "system"], None),
            other => made(&["print", &format!("{domain}/{}", label(other).ok_or(Refused::Value)?)], None),
        };
    }
    let label = label(what).ok_or(Refused::Value)?;
    let target = format!("{domain}/{label}");
    let file = record(run, label);
    let kept = std::fs::read_to_string(&file).ok();
    match (verb.as_slice(), kept) {
        (b"off", _) => {
            let (path, program) = printed(run, &target).ok_or(Refused::NotStarted)?;
            let sum = crate::files::sum_of(&path).unwrap_or_else(|| "-".into());
            let question = format!(
                "Switch off the background job {label}?\n\nIts program: {}\nIts property list: {}\n\nThe browser asked for it. It stays off until you switch it on again in the browser.",
                if program.is_empty() { "(launchd names none)" } else { &program },
                if path.is_empty() { "(launchd names none)" } else { &path }
            );
            let before = Before { ask: Some((question, "Switch Off")), record: Some((file, format!("job 1\n{path}\n{sum}\n"))), forget: None, input: None };
            made(&["disable", &target], Some(before))
        }
        (b"out", Some(_)) => made(&["bootout", &target], None),
        (b"on", Some(_)) => made(&["enable", &target], None),
        (b"in", Some(kept)) => {
            let mut lines = kept.lines();
            let (Some("job 1"), Some(path), Some(sum)) = (lines.next(), lines.next(), lines.next()) else { return Err(Refused::NotStarted) };
            if !in_agents(run, path) || crate::files::sum_of(path).as_deref() != Some(sum) {
                return Err(Refused::NotStarted);    // enabled only: the list is gone, moved or changed since lzrprf read it
            }
            made(&["bootstrap", &domain, path], Some(Before { ask: None, record: None, forget: Some(file), input: None }))
        }
        _ => Err(Refused::Value),
    }
}
