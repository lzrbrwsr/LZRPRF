// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The roles: what the brain may have started, by name. What a role's program is and what its container allows stand here
//! and nowhere else; the brain gives a name, and values that are checked one by one. No text of a container's rules and no
//! path comes from the brain.
//! SYNC: README.md ("The roles (START)")
use crate::contain::{self, contain, Limits};
use crate::profiles;

/// What this run was started with: the layer's own words, never the brain's.
pub struct Run {
    pub browser: String,
    pub arguments: Vec<String>,
    pub brain: String,
    /// This program: a new window is its own run.
    pub own: String,
    /// The profile's folder, or the incognito window's.
    pub folder: String,
    /// The state folder, the kind of this window ("run", "incognito", "tor") and its profile's id ("" for the first).
    pub root: String,
    pub kind: &'static str,
    pub profile: String,
    /// Where its settings are read from: the profile's folder, for an incognito window that of the profile it was opened from.
    pub settings: String,
    /// The list of certificate authorities the fetcher reads.
    pub roots: String,
    /// What a shell holds, in KiB: the memory limit stands on it.
    pub shell: u64,
    /// "lzrprf try" only: the test's listener, where every name leads.
    pub peer: Option<std::net::SocketAddr>,
    pub trying: bool,
    /// The names the application carries (names.rs), read before there is a brain.
    pub names: crate::names::Names,
    /// The release that runs, 0 when no file beside the browser names one.
    pub release: u32,
    /// The user's yes: the question and the button that is one; None while another question is open (ask::yes; a test's stand-in).
    pub ask: fn(&str, &str) -> Option<bool>,
    /// The person's home, as the system's account list says it: LZRGNT's runtime and models are under its `.lzrprf`.
    pub home: String,
}

/// The release file beside the browser's program.
pub fn release_file(browser: &str) -> Option<String> {
    let own = contain::own_of(browser);
    if own.ends_with(".app") {
        return Some(format!("{own}/Contents/Resources/release"));
    }
    browser.rfind('/').filter(|&at| at > 0).map(|at| format!("{}/release", &browser[..at]))
}

pub struct Ready {
    pub role: &'static str,
    /// A shell's terminal, which lzrprf opens and keeps: its width, its height and the folders the shell starts in, the
    /// first it can enter.
    pub terminal: Option<(u32, u32, Vec<String>)>,
    pub command: Vec<String>,
    pub told: Vec<(String, String)>,
    pub limits: Limits,
    /// LZRGNT's model: the loopback port lzrprf chose for it and the run folder lzrprf made, removed after it (model.rs).
    pub model: Option<crate::model::Model>,
    /// What lzrprf does on the role's own thread before it starts the program: the person's yes in lzrprf's dialog, and its
    /// own record written or removed (launchd.rs).
    pub before: Option<crate::launchd::Before>,
}

/// Why an ask is REFUSED: one byte, from this list and no other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Role = 1,
    Value = 2,
    TooMany = 3,
    NotStarted = 4,
    NotContained = 5,
    NoHost = 6,
    NoWay = 7,
    /// The name leads to this computer or a network of the user's own, and the user was not asked.
    Own = 8,
    NotReached = 9,
    Tor = 10,
    /// It is no release that may be installed here: its form, a signature, its dates, its number or its installer's sum.
    Release = 11,
    /// The user was asked, and did not say yes.
    No = 12,
}

/// How many of one role may run at once.
pub fn most(role: &str) -> usize {
    match role {
        "page" => 128,
        // a window's 32 tabs, a terminal tab's 16 panes, each a shell and a drawing program, and a tab's own drawing program
        "shell" => TABS * PANES,
        "drawing" => TABS * (PANES + 1),
        _ => 8,
    }
}

/// Whether the role's program starts in the folder "/", which names none of yours, and is not started when it cannot.
pub fn rooted(role: &str) -> bool {
    role == "drawing"
}

/// No limit, as the system says it (RLIM_INFINITY): a processor time that never ends a program.
const UNLIMITED: u64 = if cfg!(target_os = "macos") { i64::MAX as u64 } else { u64::MAX };

/// lzrprf's own folder in the state folder for a shell's lzr: it holds lzr and nothing else.
pub const LZR_FOLDER: &str = "lzrprf-lzr";

/// lzr for a shell: the folder to put last on its PATH, or none. lzr is a link to lzrprf itself, which started as lzr runs
/// the browser's program (run.rs `lzr`), in an application bundle only the one its release file names. No program is
/// written: one written fresh is checked by the system again at its first start, and can stall there. The folder is the
/// user's, no link, and holds nothing but lzr, so nothing the browser's own code put there is ever found. No incognito or
/// Tor window has one: a shell's history goes to your disk.
fn lzr_folder(run: &Run) -> Option<String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let own = crate::own::myself();    // this very program: what lzr links to
    if run.kind != "run" || own.is_empty() {
        return None;
    }
    if run.browser.contains(".app/Contents/MacOS/") {
        let release = release_file(&run.browser).map_or(Vec::new(), |file| crate::run::release(&file));
        if crate::files::named_sum(crate::run::NATIVE, &release).is_none_or(|named| Some(named) != crate::files::sum_of(&run.brain).as_deref()) {
            return None;
        }
    }
    let folder = format!("{}/{LZR_FOLDER}", run.root);
    let _ = std::fs::DirBuilder::new().mode(0o700).create(&folder);
    let is = std::fs::symlink_metadata(&folder).ok()?;
    if !is.is_dir() || is.uid() != crate::sys::uid() || is.mode() & 0o022 != 0 {
        return None;
    }
    for entry in std::fs::read_dir(&folder).ok()? {
        let name = entry.ok()?.file_name();
        if name != "lzr" && name != "lzr.new" {    // lzr.new: a write of lzrprf's that was cut short
            return None;
        }
    }
    let new = format!("{folder}/lzr.new");
    let _ = std::fs::remove_file(&new);
    std::os::unix::fs::symlink(&own, &new).ok()?;
    std::fs::rename(&new, format!("{folder}/lzr")).ok()?;
    Some(folder)
}

/// The terminal's drawing program, beside the browser's own.
pub const DRAWING: &str = "core-lzrbrwsr-trmnl";

/// The tabs a window holds, and the panes a terminal tab holds: the browser's own bounds. lzrprf starts as many shells
/// and drawing programs as they allow, because each is a pane the browser shows today: a lower bound would refuse one of
/// them, and moving the terminal into lzrprf refuses no feature.
const TABS: usize = 32;
const PANES: usize = 16;

/// The variables of a page's run: a name that is not here is refused.
const PAGE: [&str; 11] = ["LZRPRF_CONTAINED", "LZRPRF_SEAL", "LZRPRF_EARLY", "LZRPRF_SOON", "LZRPRF_TIMES", "LZRPRF_PICTURE", "LZRPRF_TOOL", "LZRPRF_JUDGE", "LZRPRF_JAR", "LZRPRF_TOR", "LZRPRF_HOME"];
/// The first two are always told.
const PAGE_ALWAYS: usize = 2;
const VALUE_MOST: usize = 12_288;

fn plain(value: &[u8], most: usize) -> Option<&str> {
    std::str::from_utf8(value).ok().filter(|text| text.len() <= most && !text.contains('\0'))
}

/// The brain's command in its container.
pub fn brain(run: &Run) -> Option<Vec<String>> {
    let folder = |of: &str| of.rfind('/').filter(|&at| at > 0).map(|at| of[..at].to_string());
    let (beside, browser) = (folder(&run.brain)?, contain::own_of(&run.browser));
    let release = release_file(&run.browser)?;
    // It may know that the folders above each of these exist, and no more.
    let mut above = std::collections::BTreeSet::new();
    for of in [run.folder.as_str(), &beside, browser, &run.root, &run.settings] {
        let mut up = of.to_string();
        while let Some(next) = folder(&up) {
            if next.contains(['"', '\\', '\n']) {
                return None;
            }
            above.insert(format!("(literal \"{next}\")"));
            up = next;
        }
    }
    above.insert("(literal (param \"BESIDE\"))".to_string());
    let more = format!("{}{}(allow file-read-metadata {} (literal (param \"ROOT\")) (literal (param \"SETTINGS\")))\n", profiles::BRAIN, shared(run), above.into_iter().collect::<Vec<_>>().join(" "));
    contain::contain(&more, &run.brain, &[("DIR", &run.folder), ("BESIDE", &beside), ("BROWSER", browser), ("RELEASE", &release), ("ROOT", &run.root), ("SETTINGS", &run.settings)])
}

/// What the brain may do outside its own folder, in the state folder: by name, and nothing for a name that is not here.
fn shared(run: &Run) -> String {
    let named = |of: &str, names: &[String]| names.iter().map(|name| format!(" (literal (string-append (param \"{of}\") \"/{name}\"))")).collect::<String>();
    // The names of the profiles, and whether a window of one is open.
    let mut more = format!("(allow file-read*{} (require-all (subpath (string-append (param \"ROOT\") \"/profiles\")) (regex #\"/profiles/(first|[0-9a-f]+|[0-9a-f]+/name|[0-9a-f]+/inuse)$\")))\n", named("ROOT", &["profiles".into()]));
    if run.folder != run.root {
        more += &format!("(allow file-read* (require-all (subpath (param \"ROOT\")) (require-not (subpath (string-append (param \"ROOT\") \"/profiles\"))) (regex #\"/{}$\")))\n", profiles::SHARED_READ);
        // An incognito or a Tor window writes nothing outside its own folder.
        if run.kind == "run" {
            let new: Vec<String> = run.names.shared.iter().map(|name| format!("{name}.new")).collect();
                        more += &format!("(allow file-read* file-write*{}{} (subpath (string-append (param \"ROOT\") \"/link\")))\n", named("ROOT", &run.names.shared), named("ROOT", &new));
        } else {
            more += &format!("(allow file-read*{}{})\n", named("SETTINGS", &run.names.settings), named("ROOT", &["checked".into()]));
        }
        if run.trying {
            more += &format!("(allow file-read*{})\n", named("ROOT", &run.names.tried));
        }
    }
    // An account key, link/key, is kept for the program that holds it: no brain reads or writes it, nor moves the folder it is in.
    more + &format!("(deny file-read* file-write*{})\n(deny file-write-unlink{})\n", named("ROOT", &["link/key".into(), "link/key.new".into()]), named("ROOT", &["link".into()]))
}

/// The fetcher's values: its own lists of ciphers and curves (no path, no flag), and for a download of a known size
/// the file's bytes as a third, a decimal of no leading zero and at most twelve digits. Only the processor time
/// follows from it, bounded by Limits::download: the container and every other limit are the fetcher's own.
pub fn fetcher_values(values: &[Vec<u8>]) -> Result<(Vec<&str>, Option<u64>), Refused> {
    let (words, file) = match values {
        [ciphers, curves] => ([ciphers, curves], None),
        [ciphers, curves, file] => ([ciphers, curves], Some(file)),
        _ => return Err(Refused::Value),
    };
    let words = words.iter().map(|value| plain(value, 4096).filter(|word| !word.is_empty() && !word.starts_with(['-', '/'])).ok_or(Refused::Value)).collect::<Result<Vec<_>, _>>()?;
    let file = match file {
        None => None,
        Some(file) => Some(
            Some(file.as_slice())
                .filter(|digits| (1..=12).contains(&digits.len()) && digits.iter().all(u8::is_ascii_digit) && digits[0] != b'0')
                .and_then(|digits| std::str::from_utf8(digits).ok()?.parse().ok())
                .ok_or(Refused::Value)?,
        ),
    };
    Ok((words, file))
}

/// The program of a role in its container, from START's fields: the role's name, then its values. `brain` is the brain's
/// process number, which its socket file's name carries.
pub fn ready(run: &Run, brain: i32, fields: &[Vec<u8>]) -> Result<Ready, Refused> {
    let (role, values) = fields.split_first().ok_or(Refused::Role)?;
    let limits = Limits::of(0, run.shell);
    match role.as_slice() {
        b"page" => {
            let mut told: Vec<(String, String)> = PAGE[..PAGE_ALWAYS].iter().map(|name| (name.to_string(), String::new())).collect();
            if values.len() % 2 != 0 {
                return Err(Refused::Value);
            }
            for pair in values.chunks_exact(2) {
                let name = PAGE.iter().find(|name| name.as_bytes() == pair[0]).ok_or(Refused::Value)?;
                let value = plain(&pair[1], VALUE_MOST).ok_or(Refused::Value)?.to_string();
                match told.iter_mut().find(|(known, _)| known == name) {
                    Some(known) if known.1.is_empty() => known.1 = value,
                    Some(_) => return Err(Refused::Value),    // told twice
                    None if value.is_empty() => {}
                    None => told.push((name.to_string(), value)),
                }
            }
            let mut command = contain("", &run.browser, &[]).ok_or(Refused::NotStarted)?;
            command.extend(run.arguments.iter().cloned());
            Ok(Ready { model: None, before: None, terminal: None, role: "page", command, told, limits })
        }
        b"fetcher" => {
            let (words, file) = fetcher_values(values)?;
            let way = format!("{}/way.{brain}", run.folder);
            // HEADERS: the Perl's file of a zero-byte body's headers; the Rust fetcher (libcurl) never reads it, and Linux's
            // container has no such parameter, so there it is not given.
            let headers = format!("{}/head.{brain}", run.folder);
            let given: &[(&str, &str)] = &[("WAY", &way), ("ROOTS", &run.roots), ("HEADERS", &headers)];
            let mut command = contain(profiles::FETCH, &run.brain, &given[..if cfg!(target_os = "macos") { 3 } else { 2 }]).ok_or(Refused::NotStarted)?;
            command.extend(["fetcher", &run.roots, words[0], words[1]].map(String::from));
            let limits = file.map_or(limits, |file| Limits::download(0, run.shell, file));
            Ok(Ready { model: None, before: None, terminal: None, role: "fetcher", command, told: Vec::new(), limits })
        }
        b"picture" => {
            // sips for a picture in a decode folder the brain made, by the folder's name and the side it is
            // to be made smaller to, or nothing. Its input and output are the folder's "in" and "out.png", as always.
            let [name, side] = values else { return Err(Refused::Value) };
            let name = plain(name, 64).filter(|name| run_folder(name, "decode.", brain)).ok_or(Refused::Value)?;
            let smaller = match plain(side, 5).ok_or(Refused::Value)? {
                "" => None,
                side if !side.starts_with('0') && side.bytes().all(|b| b.is_ascii_digit()) => Some(side.parse::<i64>().map_err(|_| Refused::Value)?),
                _ => return Err(Refused::Value),
            };
            let folder = made_folder(run, name)?;
            let ran = crate::started::sips_gated(&folder, smaller, &folder.join("in"), &folder.join("out.png")).ok_or(Refused::NotStarted)?;
            Ok(Ready { model: None, before: None, terminal: None, role: "picture", told: ran.told(), command: ran.command, limits: Limits::of(crate::started::DECODE.bytes, run.shell) })
        }
        b"video" => {
            // avconvert for the stream in a convert folder the brain made, by the folder's name alone. Its
            // input and output are the folder's "in.ts" and "out.mp4", as always.
            let [name] = values else { return Err(Refused::Value) };
            let name = plain(name, 64).filter(|name| run_folder(name, "convert.", brain)).ok_or(Refused::Value)?;
            let folder = made_folder(run, name)?;
            let ran = crate::started::avconvert_gated(&folder, &folder.join("in.ts"), &folder.join("out.mp4")).ok_or(Refused::NotStarted)?;
            Ok(Ready { model: None, before: None, terminal: None, role: "video", told: ran.told(), command: ran.command, limits: Limits::of(crate::started::CONVERT.bytes, run.shell) })
        }
        b"sound" => {
            // the sound process, osascript with the sound text in the sound container, as the window's program
            // started it (sounding.rs). The brain gives one word: whether it plays at no volume. Nothing else is the brain's.
            let quiet = match values {
                [word] if word.as_slice() == b"quiet" => true,
                [word] if word.as_slice() == b"loud" => false,
                _ => return Err(Refused::Value),
            };
            let text = sound_read(&run.browser).ok_or(Refused::NotStarted)?;
            let contained = crate::contain::contain(crate::sounding::SOUND_CONTAINER, crate::sounding::SOUND_PROGRAM, &[]).ok_or(Refused::NotStarted)?;
            let command = crate::sounding::sound_words(&contained, quiet, crate::sounding::sound_text_of(&text));    // the layer sets its limits, with the sound's processor time
            Ok(Ready { model: None, before: None, terminal: None, role: "sound", command, told: Vec::new(), limits: Limits { seconds: crate::sounding::SOUND_SECONDS, ..limits } })
        }
        b"drawing" => {
            // the terminal's drawing program, beside the browser's own: in an application bundle only the one its release
            // file names by its SHA-256, and never a link. It runs in the terminal's container, under its limits, in the
            // folder "/". The brain says the seal it reads first on its input alone.
            let [seal] = values else { return Err(Refused::Value) };
            if !cfg!(target_os = "macos") {
                return Err(Refused::NotStarted);    // its container is macOS's
            }
            let seal = plain(seal, 32).filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).ok_or(Refused::Value)?;
            let program = match run.browser.rfind('/') {
                Some(at) if at > 0 => format!("{}/{DRAWING}", &run.browser[..at]),
                _ => return Err(Refused::NotStarted),
            };
            let plain_file = std::fs::symlink_metadata(&program).is_ok_and(|is| is.is_file()) && crate::files::runnable(&program);
            if !plain_file || program.contains(['"', '\\', '\n']) {
                return Err(Refused::NotStarted);
            }
            if run.browser.contains(".app/Contents/MacOS/") {
                let release = release_file(&run.browser).map_or(Vec::new(), |file| crate::run::release(&file));
                if crate::files::named_sum(DRAWING, &release).is_none_or(|named| Some(named) != crate::files::sum_of(&program).as_deref()) {
                    return Err(Refused::NotStarted);
                }
            }
            let mut command: Vec<String> = ["/bin/sh", "-c", &crate::profiles::trmnl_limits(), "lzrprf", "/usr/bin/sandbox-exec", "-D"].map(String::from).into();
            command.extend([format!("APP={program}"), "-p".into(), crate::profiles::TRMNL_CONTAINER.into(), program]);
            // no processor limit: it draws for as long as its terminal is open, as the browser started it
            Ok(Ready { model: None, before: None, terminal: None, role: "drawing", command, told: vec![("LZRPRF_SEAL".into(), seal.into())], limits: Limits { bytes: 0, seconds: UNLIMITED, ..limits } })
        }
        b"model" => crate::model::ready(run, values, limits),
        b"launchd" => crate::launchd::ready(run, values, limits),
        b"look" => crate::look::ready(run, values, limits),
        b"shell" => {
            // your login shell, on a terminal lzrprf opens and keeps (pty.rs): the brain names its width and height
            // alone, and gets its output. Nothing the brain holds can write to it.
            let (cols, rows, folder) = match values {
                [cols, rows] => (cols, rows, None),
                [cols, rows, folder] => (cols, rows, Some(folder)),
                _ => return Err(Refused::Value),
            };
            // The folder of the pane it was split from, or of a saved one: absolute and a folder that is there. The shell
            // is the user's own, so any folder the user could open a terminal in is one it may start in.
            let folder = match folder {
                None => None,
                Some(folder) => Some(plain(folder, 1024).filter(|f| f.starts_with('/') && std::path::Path::new(f).is_dir()).ok_or(Refused::Value)?.to_string()),
            };
            let size = |value: &[u8]| {
                let text = plain(value, 3).filter(|t| !t.is_empty() && !t.starts_with('0') && t.bytes().all(|b| b.is_ascii_digit()));
                text.and_then(|t| t.parse::<u32>().ok()).ok_or(Refused::Value)
            };
            let (cols, rows) = (size(cols)?, size(rows)?);
            let listed = std::fs::read("/etc/shells").map_err(|_| Refused::NotStarted)?;
            let account = crate::pty::terminal::account().filter(|a| crate::pty::shell_listed(&listed, &a.shell)).ok_or(Refused::NotStarted)?;
            let (lang, tmpdir) = (std::env::var("LANG").ok(), std::env::var("TMPDIR").ok());
            let told = crate::pty::shell_variables("lzrprf", &account.user, &account.home, &account.shell, None, lang.as_deref(), tmpdir.as_deref());
            // lzr's folder LAST on PATH, after the system's: nothing in it stands for a command of the system
            let lzr = lzr_folder(run);
            let told = told.into_iter().map(|(name, value)| (name.to_string(), match (name, &lzr) { ("PATH", Some(lzr)) => format!("{value}:{lzr}"), _ => value })).collect();
            let folders = folder.into_iter().chain([account.home.clone(), "/".into()]).collect();
            Ok(Ready { model: None, before: None, role: "shell", command: vec![account.shell, "-l".into()], told, limits, terminal: Some((cols, rows, folders)) })
        }
        _ => Err(Refused::Role),
    }
}

/// The most bytes of the sound text the layer reads.
const SOUND_TEXT_MOST: u64 = 256 * 1024;

/// Where the layer reads the sound text: Contents/Resources/sound-process.js of the application whose program is `browser`
/// (Contents/MacOS/<program>).
fn sound_file(browser: &str) -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(browser).parent()?.parent()?.join("Resources/sound-process.js"))
}

/// The sound text of the application whose program is `browser`: a plain file, read whole up to its most, never through a link.
fn sound_read(browser: &str) -> Option<String> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(crate::place::NOFOLLOW).open(sound_file(browser)?).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(SOUND_TEXT_MOST).read_to_string(&mut text).ok()?;
    (!text.is_empty()).then_some(text)
}

/// "<kind>.<the brain's process number>.<12 hex>": the name the brain gives a picture's folder (decode.)
/// and a stream's (convert.).
fn run_folder(name: &str, kind: &str, brain: i32) -> bool {
    let Some((of, hex)) = name.strip_prefix(kind).and_then(|rest| rest.split_once('.')) else { return false };
    of == brain.to_string() && hex.len() == 12 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The run folder `name` in the brain's own folder, made by it: a real folder, no link, and its "t" too, or the container would
/// name another.
fn made_folder(run: &Run, name: &str) -> Result<std::path::PathBuf, Refused> {
    let folder = std::fs::canonicalize(&run.folder).map_err(|_| Refused::NotStarted)?.join(name);
    let real = |at: &std::path::Path| std::fs::symlink_metadata(at).is_ok_and(|is| is.is_dir());
    if real(&folder) && real(&folder.join("t")) { Ok(folder) } else { Err(Refused::Value) }
}
