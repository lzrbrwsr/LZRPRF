// VISIBILITY: LZRPRF-OPEN-SOURCE
// LOG-FORMAT-EXEMPT(lines of a test run read by the self-test or its unit tests from stderr, and a refusal to the terminal of whoever started it; lzrprf's own log lines are stamped through stamp::utc_now)
//! A window's start: "icon", "run", "incognito", "tor" and for tests "try". What ended runs
//! left is removed, the folders are checked and made, "hold" is started behind the window, and this process becomes the
//! window. The window's text is the closed program's: a role of it in a container says it ("window-words"), from the frame
//! that was kept, the list of addresses never opened and a pulled tab's line, and it can read nothing else.
//! SYNC: src/begin.rs ; src/main.rs (hold) ; src/run_tests.rs ; README.md
use crate::begin::{self, SCRIPT};
use crate::started::{self, pipe};
use crate::{contain, files, own, roles, windows};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The installed application's program, for "incognito" and "tor" with none named.
const INSTALLED: &str = "/Applications/LZRBRWSR.app/Contents/MacOS/lzrbrwsr-bin";
pub(crate) const NATIVE: &str = "lzrprf-native";
/// DECLARED(the most characters of the line a pulled tab's window reads)
const LINE_MOST: usize = 2100;
/// DECLARED(the most seconds the window's words are waited for: the machine may be busy, and nothing is on the screen yet)
const WORDS_SECONDS: f64 = 20.0;
const PIPE: &str = "lzrprf: cannot make a pipe\n";
const PULLED: &str = "lzrprf: --open takes a frame \"X Y W H\", then the program, and an address lzrprf fetches or an empty line on standard input\n";

/// What is asked for.
#[derive(Debug, PartialEq)]
pub struct Asked {
    /// "run", "incognito" or "tor".
    pub kind: &'static str,
    pub profile: Option<String>,
    /// A pulled tab's frame; its address is a line on standard input.
    pub open: Option<String>,
    pub program: String,
    pub arguments: Vec<String>,
    /// "try" alone: the test's folder and its listener.
    pub trying: Option<(String, String)>,
}

fn all(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// The words of "run", "incognito", "tor" and "try", checked; none when they are of no such command.
pub fn parsed(words: &[&str], root: &Path) -> Option<Result<Asked, String>> {
    let (kind, mut rest) = match words {
        ["run", rest @ ..] => ("run", rest),
        ["incognito", rest @ ..] => ("incognito", rest),
        ["tor", rest @ ..] => ("tor", rest),
        // The self-test's, in a folder of the state folder.
        ["try", dir, peer, "-", "ask", program, arguments @ ..] if tested(dir, root) && (*peer == "-" || peer.strip_prefix("127.0.0.1:").is_some_and(|port| port.parse::<u16>().is_ok())) => {
            return Some(Ok(Asked { kind: "run", profile: None, open: None, program: program.to_string(), arguments: all(arguments), trying: Some((dir.to_string(), peer.to_string())) }));
        }
        _ => return None,
    };
    let (mut profile, mut open) = (None, None);
    if let ["--profile", after @ ..] = rest {
        let Some(id) = after.first().filter(|id| id.len() == 12 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))) else {
            return Some(Err("lzrprf: --profile takes the id of a profile, 12 hex digits as lzrprf made it. Nothing was started or changed. \"lzrprf profiles\" lists each id with its name.\n".into()));
        };
        (profile, rest) = (Some(id.to_string()), &after[1..]);
    }
    if let ["--open", after @ ..] = rest {
        match after {
            [at, after @ ..] if begin::frame(at) && !after.is_empty() => (open, rest) = (Some(at.to_string()), after),
            _ => return Some(Err(PULLED.into())),
        }
    }
    let rest = if rest.is_empty() && kind != "run" { &[INSTALLED][..] } else { rest };
    Some(match rest {
        [program, arguments @ ..] => Ok(Asked { kind, profile, open, program: program.to_string(), arguments: all(arguments), trying: None }),
        [] => Err("lzrprf: no such program\n".into()),
    })
}

fn tested(dir: &str, root: &Path) -> bool {
    Path::new(dir).strip_prefix(root).ok().and_then(Path::to_str).is_some_and(|name| name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.'))
}

/// The home a test build may be given instead of the account's (feature "slot-home", which only the browser's tests turn on):
/// its test runner's slot, a folder of this account's. The layer that ships has none, and reads the account's home alone.
#[cfg(any(test, feature = "slot-home"))]
fn stand_in() -> Option<std::path::PathBuf> {
    let slot = std::path::PathBuf::from(std::env::var_os("LZRPRF_SELFTEST_HOME")?);
    let text = slot.to_str()?;
    let digits = text.strip_prefix("/private/tmp/lzr-run/slot-")?.strip_suffix("/home")?;
    // a plain folder of this account's, never a link or another's
    let is = std::fs::metadata(&slot).ok()?;
    use std::os::unix::fs::MetadataExt;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && is.is_dir() && is.uid() == crate::sys::uid()).then(|| std::fs::canonicalize(&slot).ok()).flatten()
}

#[cfg(not(any(test, feature = "slot-home")))]
fn stand_in() -> Option<std::path::PathBuf> {
    None
}

/// The command, to its end; none when the words are no start. It comes back only with what it ends with.
pub fn command(words: &[&str]) -> Option<i32> {
    if words.first() == Some(&"icon") {
        return Some(icon(&words[1..]));
    }
    let home = stand_in().or_else(files::home);
    let root = home.as_deref().unwrap_or(Path::new("/")).join(".lzrprf");
    let asked = parsed(words, &root)?;
    let why = match (asked, home) {
        (Err(why), _) => why,
        (_, None) => "lzrprf: this account has no home folder\n".into(),
        (Ok(asked), Some(home)) => started(asked, &home, &root),
    };
    let _ = std::io::stderr().write_all(why.as_bytes());
    Some(255)
}

/// "icon": the home is the account's alone, no variable of whoever started it stays, and the program is the one beside this file.
fn icon(given: &[&str]) -> i32 {
    for (name, _) in std::env::vars_os() {
        std::env::remove_var(name);    // before there is a second thread
    }
    let home = files::home();
    if !home.as_deref().is_some_and(|home| home.join(".lzrprf/lzrprf").is_file()) {
        eprintln!("lzrprf is not installed: ~/.lzrprf/lzrprf is missing");
        const ALERT: &str = "display alert \"LZRBRWSR needs lzrprf\" message \"lzrprf, the open container LZRBRWSR runs in, is not on this computer, and LZRBRWSR does not start without it. Install it again: how is on https://lzrbrwsr.com\"";
        let _ = Command::new(SCRIPT).args(["-e", ALERT]).status();
        return 1;
    }
    let program = beside(&own::myself(), "lzrbrwsr-bin");
    let words: Vec<&str> = ["run", &program].into_iter().chain(given.iter().copied()).collect();
    command(&words).unwrap_or(2)
}

/// lzrprf started as lzr, through the link on a shell's PATH (roles.rs `lzr_folder`): the browser's program beside it,
/// with "lzr" and the words given. In an application bundle only the one its release file names by its SHA-256, a plain
/// file and no link.
pub fn lzr(own: &str, given: &[String]) -> Result<Vec<String>, &'static str> {
    let brain = beside(own, NATIVE);
    if own.contains(".app/Contents/MacOS/") {
        let release = roles::release_file(own).map_or(Vec::new(), |file| release(&file));
        if files::named_sum(NATIVE, &release).is_none_or(|named| Some(named) != files::sum_of(&brain).as_deref()) {
            return Err("lzrprf: lzr runs only the browser's program its release names, and this one it does not\n");
        }
    }
    Ok([brain, "lzr".to_string()].into_iter().chain(given.iter().cloned()).collect())
}

/// lzr's start: this process becomes the browser's program; what it says is why it did not, to the terminal that typed lzr.
pub fn lzr_started(given: &[String]) -> i32 {
    match lzr(&own::myself(), given) {
        Ok(command) => {
            own::become_it(&command.iter().map(String::as_str).collect::<Vec<_>>());
            eprint!("lzrprf: lzr cannot start the browser's program\n");
        }
        Err(why) => eprint!("{why}"),
    }
    1
}

fn beside(own: &str, name: &str) -> String {
    Path::new(own).with_file_name(name).to_string_lossy().into_owned()
}

/// Becomes the window; what it says is why it did not.
fn started(asked: Asked, home: &Path, root: &Path) -> String {
    match window(asked, home, root) {
        Ok(mut window) => {
            use std::os::unix::process::CommandExt;
            let _alone = crate::sys::spawning();
            format!("lzrprf: the window could not be started: {}\n", window.exec())
        }
        Err(why) => why,
    }
}

/// A test's files "tor", "incognito", "profile" and "open" stand for the words, as a test gives them.
fn tried(asked: &mut Asked, root: &Path) -> Option<Vec<u8>> {
    asked.kind = if root.join("tor").exists() { "tor" } else if root.join("incognito").exists() { "incognito" } else { "run" };
    asked.profile = std::fs::read_to_string(root.join("profile")).ok().map(|text| text.lines().next().unwrap_or_default().to_string());
    let line = std::fs::read(root.join("open")).ok()?;
    asked.open = Some("0 0 400 300".into());
    Some(line.split(|b| *b == b'\n').next().unwrap_or_default().to_vec())
}

/// One line of standard input, a byte at a time so that nothing after it is taken.
fn line(from: &mut impl Read) -> Vec<u8> {
    let (mut line, mut one) = (Vec::new(), [0]);
    while line.len() <= LINE_MOST && matches!(from.read(&mut one), Ok(1)) && one[0] != b'\n' {
        line.push(one[0]);
    }
    line
}

/// The window's command, ready to become: everything before it is done, and "hold" runs.
fn window(mut asked: Asked, home: &Path, state: &Path) -> Result<Command, String> {
    if !files::runnable("/usr/bin/sandbox-exec") {
        return Err("lzrprf: this macOS has no /usr/bin/sandbox-exec. lzrprf contains with that command and with nothing else, so nothing was started.\n".into());
    }
    let program = std::fs::canonicalize(&asked.program).ok().and_then(|p| p.into_os_string().into_string().ok()).filter(|p| files::runnable(p)).ok_or("lzrprf: no such program\n")?;
    let trying = asked.trying.clone();
    let root = trying.as_ref().map_or(state.to_path_buf(), |(dir, _)| PathBuf::from(dir));
    let typed = if trying.is_some() { tried(&mut asked, &root) } else { asked.open.as_ref().map(|_| line(&mut std::io::stdin())) };
    if typed.as_ref().is_some_and(|line| line.len() > LINE_MOST) {
        return Err(PULLED.into());
    }
    let incognito = asked.kind != "run";
    begin::state_folder(&root)?;
    begin::runs_swept(&root);
    let temp = begin::temp_folder(std::env::var("TMPDIR").ok().as_deref(), Path::new("/private/var/folders"));
    if let Some(temp) = &temp {
        begin::swept(temp);
    }
    let text = |path: &Path| path.to_str().map(str::to_string).ok_or("lzrprf: the state folder's path is no plain text\n");
    let root = text(&root)?;
    let settings = match &asked.profile {
        Some(id) => windows::profile(&root, id).ok_or("lzrprf: there is no such profile: it may have been removed. Open another from the Profiles icon of a window.\n")?,
        None => root.clone(),
    };
    if asked.profile.is_some() && !incognito {
        let _ = std::fs::set_permissions(&settings, std::os::unix::fs::PermissionsExt::from_mode(0o700));
        begin::runs_swept(Path::new(&settings));
    }
    let release: Vec<String> = roles::release_file(&program).map_or(Vec::new(), |file| release(&file));
    // The folders the window may see are the application's (names.rs): without its names whole, no window.
    let names = crate::names::read(&program).ok_or("lzrprf: the application's names cannot be read whole, so no window is started\n")?;
    let (host, container) = begin::window_host(&program, &release, &names.looked)?;
    let brain = beside(&own::myself(), NATIVE);
    // Read beside the start of the others: a program of its own, in its container.
    let said = words_begun(&brain, &settings, state, typed.as_deref())?;
    let own_folder = if incognito { Some(text(&begin::incognito_begun(temp.as_deref())?)?) } else { None };
    if asked.kind == "tor" && !files::put_new(&Path::new(own_folder.as_deref().unwrap_or(&root)).join("torwindow"), b"1\n") {
        return Err("lzrprf: the Tor window could not mark its folder, so nothing was started\n".into());
    }
    let ((window_in, to), (from, mut window_out)) = (pipe().ok_or(PIPE)?, pipe().ok_or(PIPE)?);
    let peer = trying.as_ref().map_or("-", |(_, peer)| peer);
    let me = std::process::id().to_string();
    let mut words = all(&[&own::myself(), "hold", &brain, if trying.is_some() { "1" } else { "0" }, own_folder.as_deref().unwrap_or(&root), peer, "ask", &me,
        if incognito { &root } else { "-" }, asked.profile.as_deref().unwrap_or("-"), &program]);
    words.extend(asked.arguments.iter().cloned());
    let told: Vec<(String, String)> = std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))).collect();
    let told: Vec<(&str, &str)> = told.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    contain::start(&contain::Start { command: &words, told: &told, input: Some(from.as_raw_fd()), output: Some(to.as_raw_fd()), error: if trying.is_some() { Some(1) } else { None }, limits: None })
        .ok_or("lzrprf: cannot start the process behind the window\n")?;
    drop((from, to));
    let Words { url, frame, mut source } = said.read()?;
    if trying.is_some() {
        source += &std::fs::read_to_string(Path::new(&root).join("window")).unwrap_or_default();
    }
    let frame = asked.open.clone().unwrap_or(frame);
    let kind = begin::window_kind(asked.kind == "tor", incognito, asked.open.is_some());
    let command = begin::window_command(&text(home)?, host.as_deref(), &container, &source, &begin::called(&program), &kind, &frame)?;
    window_out.write_all(format!("start {}\n", if url.is_empty() { "-" } else { &url }).as_bytes()).map_err(|_| PIPE)?;    // written before the window is made, so the window can neither say it nor read it
    let mut window = Command::new(&command[0]);
    window.args(&command[1..]).stdin(Stdio::from(OwnedFd::from(window_in))).stdout(Stdio::from(OwnedFd::from(window_out)));
    if trying.is_none() {
        window.stderr(Stdio::null());
    } else {
        window.env(begin::TRIED_WINDOW, "1");
    }
    Ok(window)
}

/// DECLARED(the most bytes of a release file the browser writes)
pub(crate) fn release(file: &str) -> Vec<String> {
    let mut bytes = Vec::new();
    let _ = std::fs::File::open(file).and_then(|file| file.take(256 * 1024).read_to_end(&mut bytes));
    String::from_utf8_lossy(&bytes).lines().map(str::to_string).collect()
}

/// What the role says: "URL\nFRAME\n" and the window's text.
#[derive(Debug, PartialEq)]
pub struct Words {
    pub url: String,
    pub frame: String,
    pub source: String,
}

/// The role's words held to their form. An address is said back only to a line that had one.
pub fn words_read(said: &[u8], typed: bool) -> Option<Words> {
    let mut parts = std::str::from_utf8(said).ok()?.splitn(3, '\n');
    let (url, frame, source) = (parts.next()?, parts.next()?, parts.next()?);
    let address = url.is_empty() || typed && url.len() <= LINE_MOST && url.bytes().all(|b| b.is_ascii_graphic()) && url != "-";
    (address && (frame == "none" || begin::kept_frame(frame)) && !source.is_empty() && !source.contains('\0')).then(|| Words { url: url.into(), frame: frame.into(), source: source.into() })
}

struct Saying {
    started: started::Started,
    typed: bool,
}

/// The role, in its container, asked about before it is let go on; its input is the one byte and a pulled tab's line.
fn words_begun(brain: &str, settings: &str, state: &Path, typed: Option<&[u8]>) -> Result<Saying, String> {
    let none = "lzrprf: the window's text could not be read, so nothing was started\n";
    let frame = format!("{settings}/frame");
    // The list is where the installer puts it when an application carries the program (beside the program's state).
    let list = if files::carried(Path::new(brain)) { state.join("blocklist").to_string_lossy().into_owned() } else { beside(brain, "blocklist") };
    let more = "(allow file-read* (literal (param \"FRAME\")) (literal (param \"LIST\")))\n";
    let command = contain::contain_alone(brain, more, "window-words", &[&frame, &list, if typed.is_some() { "open" } else { "-" }], &[("FRAME", &frame), ("LIST", &list)]).ok_or(none)?;
    let run = started::Run { command, kind: Some(&started::FETCH), given: Vec::new() };
    let input = [b"g", typed.unwrap_or_default(), b"\n"].concat();
    Ok(Saying { started: started::inside_started(&run, &input).ok_or(none)?, typed: typed.is_some() })
}

impl Saying {
    fn read(self) -> Result<Words, String> {
        let (said, well) = started::said_read(WORDS_SECONDS, vec![Some(self.started)]).remove(0);
        if well && said == b"refused" {
            return Err(PULLED.into());
        }
        Some(said).filter(|_| well).and_then(|said| words_read(&said, self.typed)).ok_or("lzrprf: the window's text could not be read, so nothing was started\n".into())
    }
}
