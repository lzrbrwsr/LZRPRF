// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The browser's look at your Mac (role "look"): what the tool reads of your Mac, with every word lzrprf's. `ps` in its fixed forms,
//! arguments of your own processes alone (all of them, or one lzrprf may signal); `plutil` on a property list lzrprf opened itself, a plain file in a launchd
//! folder reached through no link, handed as its input, so plutil is given no path; `codesign` of an application or of
//! the program launchd names for a job. They run as you, outside a container, as launchctl does (launchd.rs): each only
//! reads, and of nothing the browser chose but a number, a key of three, a launchd property list or an application.
use crate::contain::Limits;
use crate::launchd::{label, printed, Before};
use crate::roles::{Ready, Refused, Run};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

/// The most of a property list lzrprf opens: 1 MiB, as the tool reads.
const PLIST_MOST: u64 = 1 << 20;
/// The folders a launchd property list is in, by their last two names, wherever they are.
const JOB_FOLDERS: [&str; 2] = ["Library/LaunchAgents", "Library/LaunchDaemons"];
/// The keys of a property list the tool asks for one by one, when its list is no JSON.
const KEYS: [&str; 3] = ["Label", "Program", "ProgramArguments.0"];
/// O_NOFOLLOW: the file itself, never what a link names.
const NO_FOLLOW: i32 = if cfg!(target_os = "macos") { 0x100 } else { 0o400000 };

/// A process's number: 1 to 4294967295 written plainly.
fn pid(value: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(value).ok()?;
    (text.len() <= 10 && !text.starts_with('0') && text.parse::<u32>().is_ok_and(|n| n > 0)).then_some(text)
}

/// An absolute path of plain names, with no "." or "..", that is itself where it is: no link on the way to its folder.
fn unlinked(value: &[u8]) -> Option<PathBuf> {
    let text = std::str::from_utf8(value).ok()?;
    let path = PathBuf::from(text);
    let plain = path.is_absolute() && path.components().skip(1).all(|part| matches!(part, Component::Normal(_))) && !text.ends_with('/');
    let folder = path.parent()?;
    (plain && std::fs::canonicalize(folder).ok()? == folder).then_some(path)
}

/// A launchd property list's path: a .plist name in a folder named Library/LaunchAgents or Library/LaunchDaemons.
fn job_list(value: &[u8]) -> Option<PathBuf> {
    let path = unlinked(value)?;
    let name = path.file_name()?.to_str()?;
    let folder = path.parent()?.to_str()?;
    (name.len() > ".plist".len() && name.ends_with(".plist") && !name.starts_with('.') && JOB_FOLDERS.iter().any(|end| folder.ends_with(&format!("/{end}")))).then_some(path)
}

/// The property list lzrprf hands plutil: opened without following a link, and only a plain file with one link, of at
/// most PLIST_MOST bytes, as it is once open.
pub fn opened(path: &Path) -> Option<std::fs::File> {
    let file = std::fs::OpenOptions::new().read(true).custom_flags(NO_FOLLOW).open(path).ok()?;
    let is = file.metadata().ok()?;
    (is.is_file() && is.nlink() == 1 && is.len() <= PLIST_MOST).then_some(file)
}

/// `START look WHAT [VALUES]`.
pub fn ready(run: &Run, values: &[Vec<u8>], limits: Limits) -> Result<Ready, Refused> {
    let (verb, rest) = values.split_first().ok_or(Refused::Value)?;
    let made = |words: &[&str], input: Option<PathBuf>| {
        let before = input.map(|input| Before { ask: None, record: None, forget: None, input: Some(input) });
        Ok(Ready { role: "look", terminal: None, command: words.iter().map(|w| w.to_string()).collect(), told: Vec::new(), limits, model: None, before })
    };
    let uid = crate::sys::uid().to_string();
    let plutil = ["/usr/bin/plutil"];
    match (verb.as_slice(), rest) {
        (b"procs", []) => made(&["/bin/ps", "-axww", "-o", "pid=,ppid=,uid=,lstart=,comm="], None),
        (b"usage", []) => made(&["/bin/ps", "-axww", "-o", "pid=,%cpu=,rss="], None),
        (b"args", []) => made(&["/bin/ps", "-x", "-ww", "-U", &uid, "-o", "pid=,args="], None),    // of your own processes alone
        (b"own", [n]) => {
            // The arguments of one process of yours alone: one lzrprf may signal, which only yours are.
            let n = pid(n).ok_or(Refused::Value)?;
            // SAFETY: signal 0 sends nothing; it says only whether the process may be signalled.
            if unsafe { crate::sys::kill(n.parse().map_err(|_| Refused::Value)?, 0) } != 0 {
                return Err(Refused::Value);
            }
            made(&["/bin/ps", "-ww", "-o", "uid=,args=", "-p", n], None)
        }
        (b"proc", [n]) => made(&["/bin/ps", "-o", "uid=,lstart=,comm=", "-p", pid(n).ok_or(Refused::Value)?], None),
        (b"started", [n]) => made(&["/bin/ps", "-o", "lstart=", "-p", pid(n).ok_or(Refused::Value)?], None),
        (b"sample", [n]) => made(&["/bin/ps", "-o", "time=,rss=", "-p", pid(n).ok_or(Refused::Value)?], None),
        (b"plist", [path]) => {
            let path = job_list(path).ok_or(Refused::Value)?;
            made(&[plutil[0], "-convert", "json", "-o", "-", "--", "-"], Some(path))
        }
        (b"extract", [key, path]) => {
            let key = KEYS.iter().find(|known| known.as_bytes() == key.as_slice()).ok_or(Refused::Value)?;
            let path = job_list(path).ok_or(Refused::Value)?;
            made(&[plutil[0], "-extract", key, "raw", "-o", "-", "--", "-"], Some(path))
        }
        (b"sign", [kind, rest @ ..]) => {
            let program = match (kind.as_slice(), rest) {
                (b"app", [path]) => {
                    let app = unlinked(path).filter(|app| app.extension().is_some_and(|end| end == "app")).ok_or(Refused::Value)?;
                    std::fs::symlink_metadata(&app).ok().filter(|is| is.is_dir()).ok_or(Refused::Value)?;
                    app.to_str().ok_or(Refused::Value)?.to_string()
                }
                (b"job", [domain, job]) => {
                    let job = label(job).ok_or(Refused::Value)?;
                    let target = match domain.as_slice() {
                        b"gui" => format!("gui/{uid}/{job}"),
                        b"system" => format!("system/{job}"),
                        _ => return Err(Refused::Value),
                    };
                    let (_, program) = printed(run, &target).ok_or(Refused::NotStarted)?;
                    program.starts_with('/').then_some(program).ok_or(Refused::Value)?
                }
                _ => return Err(Refused::Value),
            };
            made(&["/usr/bin/codesign", "-dv", "--verbose=2", "--", &program], None)
        }
        _ => Err(Refused::Value),
    }
}
