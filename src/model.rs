// VISIBILITY: LZRPRF-OPEN-SOURCE
//! LZRGNT's model, started by lzrprf (role "model"). The browser names the release's size word and the file's bytes and
//! nothing else. lzrprf reads the release itself, checks the runtime snapshot file by file against its manifest and the
//! manifest against the release, copies what it checked once into a folder of its own and runs that copy, and serves the model
//! file only once its SHA-256 is the release's: the browser can write both folders, so no check of its counts here.
use crate::contain::Limits;
use crate::roles::{Ready, Refused, Run};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// A started model's port on the loopback and the run folder lzrprf made for it, removed after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub port: u16,
    pub run: String,
}

/// The model's sizes a release may name.
pub const SIZES: [&str; 4] = ["micro", "small", "medium", "large"];
/// The biggest model file a release may name: 64 GiB.
pub const MOST: u64 = 64 << 30;
/// Under the person's home: where the browser downloads the models and keeps the runtime snapshots.
pub const MODELS: &str = ".lzrprf/gnt/models";
pub const RUNTIMES: &str = ".lzrprf/gnt/runtime";
/// lzrprf's own folder for the models' runs and its proofs of their sums: the browser's container may not read or
/// write it (profiles.rs BRAIN).
pub const OWN: &str = ".lzrprf/lzrprf-gnt";
/// In lzrprf's folder: its kept copies of the runtime, one for each version (`runtimes/thinking-runtime-V`), and in each
/// copy the proof of what it made: the manifest's sum, then each file it copied with its mark.
pub const KEPT: &str = "runtimes";
const KEPT_PROOF: &str = ".proof";
/// The runtime's two files a snapshot must name, and the name the model is given in its run folder.
pub const SERVER: &str = "bin/thinking-server";
pub const LIBRARY: &str = "lib/libthinking.0.dylib";
pub const MODEL_FILE: &str = "lzrgnt.gguf";
/// The registry the runtime is given is a line of the release, with these places for what lzrprf checked itself. Its
/// words are the release's, on the closed side; none of them stands here.
const PLACE_FILE: &str = "<<MODEL_FILE>>";
const PLACE_SUM: &str = "<<MODEL_SUM>>";
const PLACE_RESIDENT: &str = "<<RESIDENT_BYTES>>";
/// What a resident model holds beyond its file's bytes, as the registry is told: 900 MB.
const RESIDENT_ABOVE: u64 = 900_000_000;
/// A snapshot's manifest is a short list: at most 64 KiB of it is read.
const MANIFEST_MOST: u64 = 64 * 1024;
/// What the model may hold beyond its file: the KV pages, the graphs and the server's own: 2 GiB.
// MEASURED(a started model held 144 MiB of pages beyond its resident file, 2026-12-08)
pub const ROOM: u64 = 2 << 30;
/// The bytes it may write: the runtime's repro files on a failure, in its run folder alone.
// MEASURED(policy, not a size: one repro bundle of the runtime is a few hundred KiB of JSON; 64 MiB bounds a role that loops)
pub const WRITE: u64 = 64 << 20;
/// Its processor time: 8 hours, for it serves for as long as its tab asks.
pub const PROCESSOR: u64 = 8 * 3600;

/// The release's runtime line, `runtime VERSION MANIFEST-SUM ARCHIVE-SUM ARCHIVE-BYTES`, once, and its model line for
/// `word`, `model WORD BYTES SUM ADDRESS LICENCE`, once: the version and the manifest's sum, the model's bytes and sum.
fn released(release: &[String], word: &str) -> Option<(String, [u8; 32], u64, [u8; 32])> {
    let mut runtimes = release.iter().filter_map(|line| line.strip_prefix("runtime "));
    let runtime = runtimes.next()?;
    let mut models = release.iter().filter_map(|line| line.strip_prefix("model ")).filter(|rest| rest.split(' ').next() == Some(word));
    let model = models.next()?;
    if runtimes.next().is_some() || models.next().is_some() {
        return None;
    }
    let [version, manifest, archive, bytes] = runtime.split(' ').collect::<Vec<_>>()[..] else { return None };
    let fits = (1..=32).contains(&version.len()) && version.bytes().all(|b| b.is_ascii_digit() || b == b'.') && !version.starts_with('.');
    if !fits || unhex(archive).is_none() || number(bytes).is_none() {
        return None;
    }
    let [_, size, sum, _, _] = model.split(' ').collect::<Vec<_>>()[..] else { return None };
    let size = number(size).filter(|&n| n <= MOST)?;
    Some((version.to_string(), unhex(manifest)?, size, unhex(sum)?))
}

/// A whole number of digits, none a 0 first, above 0.
fn number(text: &str) -> Option<u64> {
    (!text.is_empty() && !text.starts_with('0') && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    let mut out = [0u8; 32];
    for (place, pair) in out.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        *place = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

/// A file opened as itself, never through a link, and a plain file.
fn opened(path: &Path) -> Option<std::fs::File> {
    let file = {
        let _open = crate::sys::opening();
        std::fs::OpenOptions::new().read(true).custom_flags(libc_nofollow()).open(path).ok()?
    };
    file.metadata().ok()?.is_file().then_some(file)
}

const fn libc_nofollow() -> i32 {
    0x100    // O_NOFOLLOW on macOS
}

/// The SHA-256 of all that `from` reads, written to `to` as it is read when there is one: a model's many gigabytes are
/// never held whole.
fn summed(mut from: impl Read, mut to: Option<&mut std::fs::File>) -> Option<[u8; 32]> {
    let (mut state, mut held, mut total) = (crate::digest::H0, Vec::with_capacity(1 << 20), 0u64);
    let mut room = vec![0u8; 1 << 20];
    loop {
        let n = match from.read(&mut room) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        if let Some(to) = to.as_deref_mut() {
            to.write_all(&room[..n]).ok()?;
        }
        total += n as u64;
        held.extend_from_slice(&room[..n]);
        let whole = held.len() / 64 * 64;
        for block in held[..whole].chunks_exact(64) {
            crate::digest::compress(&mut state, block);
        }
        held.drain(..whole);
    }
    // the last blocks: 0x80, zeros, then the length in bits (FIPS 180-4, section 5.1.1)
    held.push(0x80);
    while held.len() % 64 != 56 {
        held.push(0);
    }
    held.extend_from_slice(&(total * 8).to_be_bytes());
    for block in held.chunks_exact(64) {
        crate::digest::compress(&mut state, block);
    }
    Some(crate::digest::out_of(state))
}

/// The snapshot of `version` checked against the release's manifest sum, each file it names summed as it is copied
/// into `copy`, which is what runs: a file the browser rewrote after the check is not the one started. Each copied file
/// and its mark, a line each.
fn snapshot_copied(home: &Path, version: &str, manifest_sum: &[u8; 32], copy: &Path) -> Option<String> {
    let snap = home.join(RUNTIMES).join(format!("thinking-runtime-{version}"));
    let mut manifest = Vec::new();
    opened(&snap.join("manifest"))?.take(MANIFEST_MOST + 1).read_to_end(&mut manifest).ok()?;
    if manifest.len() as u64 > MANIFEST_MOST || crate::digest::sha256(&manifest) != *manifest_sum {
        return None;
    }
    let (mut named, mut marks) = (Vec::new(), String::new());
    for line in std::str::from_utf8(&manifest).ok()?.lines() {
        let Some(rest) = line.strip_prefix("file ") else { continue };
        let (path, sum) = rest.split_once(' ')?;
        let plain = !path.is_empty() && !path.starts_with('/') && !path.split('/').any(|part| part.is_empty() || part == "." || part == "..");
        let sum = unhex(sum).filter(|_| plain)?;
        let from = opened(&snap.join(path))?;
        let mode = from.metadata().ok()?.mode() & 0o755;
        let to = copy.join(path);
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(to.parent()?).ok()?;
        let mut written = std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&to).ok()?;
        if summed(from, Some(&mut written))? != sum {
            return None;
        }
        marks.push_str(&format!("{path} {}\n", mark(&written.metadata().ok()?)));
        named.push(path);
    }
    [SERVER, LIBRARY].iter().all(|needed| named.contains(needed)).then_some(marks)
}

/// Whether lzrprf's kept copy is the one it made for this manifest: every file its proof names still has the mark it had
/// when it was written, and the server and the library are among them.
fn proven(kept: &Path, manifest_sum: &[u8; 32]) -> bool {
    let Ok(text) = std::fs::read_to_string(kept.join(KEPT_PROOF)) else { return false };
    let mut lines = text.lines();
    if lines.next() != Some(format!("kept 1 {}", crate::digest::hex(manifest_sum)).as_str()) {
        return false;
    }
    let mut named = Vec::new();
    for line in lines {
        let Some((path, said)) = line.split_once(' ') else { return false };
        if !opened(&kept.join(path)).and_then(|file| file.metadata().ok()).is_some_and(|meta| mark(&meta) == said) {
            return false;
        }
        named.push(path);
    }
    [SERVER, LIBRARY].iter().all(|needed| named.contains(needed))
}

/// lzrprf's copy of the runtime `version`, made once and run by every start after: a program written fresh for each
/// start would be checked by the system again each time, and cost the time of it. It is made in a folder of its own and
/// renamed into place with its proof, so a start sees all of it or none; one that is there and not proven is put aside,
/// for a model may still run it, and is never written.
fn kept(home: &Path, version: &str, manifest_sum: &[u8; 32]) -> Option<PathBuf> {
    let runtimes = home.join(OWN).join(KEPT);
    let kept = runtimes.join(format!("thinking-runtime-{version}"));
    if proven(&kept, manifest_sum) {
        return Some(kept);
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&runtimes).ok()?;
    let fresh = |what: &str| (0..100).map(|n| runtimes.join(format!(".{what}-{}-{n}", std::process::id()))).find(|p| std::fs::symlink_metadata(p).is_err());
    let making = fresh("making")?;
    std::fs::DirBuilder::new().mode(0o700).create(&making).ok()?;
    let made = snapshot_copied(home, version, manifest_sum, &making)
        .and_then(|marks| std::fs::write(making.join(KEPT_PROOF), format!("kept 1 {}\n{marks}", crate::digest::hex(manifest_sum))).ok());
    if made.is_none() {
        let _ = std::fs::remove_dir_all(&making);
        return None;
    }
    if std::fs::symlink_metadata(&kept).is_ok() && !proven(&kept, manifest_sum) {
        let _ = std::fs::rename(&kept, fresh("aside")?);
    }
    if std::fs::rename(&making, &kept).is_err() {
        let _ = std::fs::remove_dir_all(&making);    // another start put its copy there first
    }
    proven(&kept, manifest_sum).then_some(kept)
}

/// The file's mark: what changes when it is written, renamed over or replaced, and that no process can set back (its
/// change time).
fn mark(meta: &std::fs::Metadata) -> String {
    format!("{} {} {} {} {}", meta.dev(), meta.ino(), meta.len(), meta.ctime(), meta.ctime_nsec())
}

#[cfg(test)]
thread_local! {
    /// A test's disk that cannot clone.
    pub static NO_CLONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The mark of lzrprf's own copy of the model: its device, inode, size and modification time. Not its change time,
/// which every run's link to it moves; the copy is in lzrprf's folder, which the browser cannot reach, and a write by
/// anyone else moves its modification time.
fn kept_mark(meta: &std::fs::Metadata) -> String {
    format!("{} {} {} {} {}", meta.dev(), meta.ino(), meta.len(), meta.mtime(), meta.mtime_nsec())
}

/// The browser's file cloned into `to`, from the file it opened (`fclonefileat`): a point-in-time copy that shares the
/// disk's blocks, so a later write to the browser's file never reaches it. False where the disk cannot clone.
fn cloned(from: &std::fs::File, to: &Path) -> bool {
    #[cfg(test)]
    if NO_CLONE.with(|no| no.get()) {
        return false;
    }
    #[cfg(target_os = "macos")]
    {
        use std::os::fd::AsRawFd;
        extern "C" {
            fn fclonefileat(from: std::ffi::c_int, folder: std::ffi::c_int, to: *const std::ffi::c_char, flags: u32) -> std::ffi::c_int;
        }
        let Some(to) = to.to_str().and_then(|t| std::ffi::CString::new(t).ok()) else { return false };
        // SAFETY: an open file of ours, AT_FDCWD (-2) with an absolute path NUL-ended for the call, no flags.
        unsafe { fclonefileat(from.as_raw_fd(), -2, to.as_ptr(), 0) == 0 }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (from, to);
        false
    }
}

/// lzrprf's own copy of the browser's model file, in lzrprf's folder, which the browser cannot reach: the file a run
/// reads. The browser's file is opened without following a link and must be a plain file of the release's length; it
/// is cloned from that open file (or copied while summed, where the disk cannot clone), summed against the release, and
/// renamed into place. A copy is used again as it is while lzrprf's proof names it and the browser's file still has the
/// mark it had when it was cloned; a clone that fails its sum is removed at once.
fn own_model(home: &Path, word: &str, bytes: u64, sum: &[u8; 32]) -> Option<PathBuf> {
    let name = format!("lzrgnt-{word}.model");
    let from = opened(&home.join(MODELS).join(&name))?;
    let theirs = from.metadata().ok()?;
    if theirs.len() != bytes {
        return None;
    }
    let models = home.join(OWN).join("models");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&models).ok()?;
    let (ours, seen) = (models.join(&name), models.join(format!("{name}.from")));
    let proofs = home.join(OWN).join("proofs");
    let proof = proofs.join(crate::digest::hex(sum));
    let proven = |file: &std::fs::File| file.metadata().is_ok_and(|meta| std::fs::read(&proof).is_ok_and(|kept| kept == format!("proof 2 {}\n", kept_mark(&meta)).as_bytes()));
    if std::fs::read(&seen).is_ok_and(|was| was == mark(&theirs).as_bytes()) && opened(&ours).is_some_and(|file| proven(&file)) {
        return Some(ours);
    }
    let new = models.join(format!("{name}.new"));
    let _ = std::fs::remove_file(&new);
    let copy = if cloned(&from, &new) {
        opened(&new).filter(|file| summed(file, None) == Some(*sum))
    } else {
        std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&new).ok().and_then(|mut file| {
            (summed(&from, Some(&mut file)) == Some(*sum)).then(|| file.sync_all().ok()).flatten()?;
            opened(&new)
        })
    };
    let Some(copy) = copy.filter(|file| file.metadata().is_ok_and(|meta| meta.len() == bytes)) else {
        let _ = std::fs::remove_file(&new);
        return None;
    };
    std::fs::rename(&new, &ours).ok()?;
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&proofs);
    let said = format!("proof 2 {}\n", kept_mark(&copy.metadata().ok()?));
    let fresh = proofs.join(format!("{}.{}", crate::digest::hex(sum), std::process::id()));
    std::fs::write(&fresh, said).and_then(|()| std::fs::rename(&fresh, &proof)).ok()?;
    std::fs::write(&seen, mark(&theirs)).ok()?;
    Some(ours)
}

/// lzrprf's copies whose browser file is gone, removed: in its own models folder, only plain files named
/// `lzrgnt-*.model`, never through a link, so the disk the person freed stays free.
fn orphans_removed(home: &Path) {
    let models = home.join(OWN).join("models");
    let Ok(entries) = std::fs::read_dir(&models) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let plain = entry.file_type().is_ok_and(|kind| kind.is_file());
        if plain && name.starts_with("lzrgnt-") && name.ends_with(".model") && std::fs::symlink_metadata(home.join(MODELS).join(&name)).is_err() {
            let _ = std::fs::remove_file(models.join(&name));
            let _ = std::fs::remove_file(models.join(format!("{name}.from")));
        }
    }
}

/// The model linked into the run folder: lzrprf's own copy, never the browser's file.
fn model_linked(home: &Path, word: &str, bytes: u64, sum: &[u8; 32], link: &Path) -> Option<()> {
    orphans_removed(home);
    std::fs::hard_link(own_model(home, word, bytes, sum)?, link).ok()
}

/// What the runtime is told of its one model: the release's own line, `registry TEXT`, once, and never a word of
/// lzrprf's. lzrprf fills in what it checked itself: the model file's name in the run folder, its SHA-256, and the
/// bytes it may hold resident. A release without the line, with two, or whose line has no place for the model's sum
/// starts no model.
fn registry(release: &[String], bytes: u64, sum: &[u8; 32]) -> Option<String> {
    let mut lines = release.iter().filter_map(|line| line.strip_prefix("registry "));
    let text = lines.next()?;
    if lines.next().is_some() || !text.contains(PLACE_SUM) {
        return None;
    }
    let filled = text.replace(PLACE_FILE, MODEL_FILE).replace(PLACE_SUM, &crate::digest::hex(sum)).replace(PLACE_RESIDENT, &bytes.saturating_add(RESIDENT_ABOVE).to_string());
    Some(format!("{filled}\n"))
}

/// A port on 127.0.0.1 the system has free now, chosen by it.
fn free_port() -> Option<u16> {
    std::net::TcpListener::bind(("127.0.0.1", 0)).and_then(|l| l.local_addr()).map(|a| a.port()).ok()
}

/// The form a program that looks up its own paths needs: every folder above `starts`, the root apart, looked at and
/// not read, each named to sandbox-exec as UP0, UP1, ...
fn folders_above(starts: &[&Path], defines: &mut Vec<String>) -> String {
    let (mut above, mut seen) = (Vec::new(), Vec::<PathBuf>::new());
    for start in starts {
        let mut up = start.parent();
        while let Some(folder) = up.filter(|f| f.as_os_str().len() > 1) {
            if !seen.iter().any(|s| s == folder) {
                let name = format!("UP{}", above.len());
                defines.extend(["-D".to_string(), format!("{name}={}", folder.to_str().unwrap_or_default())]);
                above.push(format!("(literal (param \"{name}\"))"));
                seen.push(folder.to_path_buf());
            }
            up = folder.parent();
        }
    }
    format!("(allow file-read-metadata {})\n", above.join(" "))
}

/// `START model WORD BYTES`.
pub fn ready(run: &Run, values: &[Vec<u8>], _limits: Limits) -> Result<Ready, Refused> {
    let [word, bytes] = values else { return Err(Refused::Value) };
    let word = std::str::from_utf8(word).ok().filter(|w| SIZES.contains(w)).ok_or(Refused::Value)?;
    let bytes = std::str::from_utf8(bytes).ok().and_then(number).ok_or(Refused::Value)?;
    if !cfg!(target_os = "macos") || run.home.is_empty() || run.home.contains(['"', '\\', '\n']) {
        return Err(Refused::NotStarted);    // its container is macOS's
    }
    let release_file = crate::roles::release_file(&run.browser).ok_or(Refused::Value)?;
    let release = crate::run::release(&release_file);
    let (version, manifest, size, sum) = released(&release, word).ok_or(Refused::Value)?;
    if size != bytes {
        return Err(Refused::Value);
    }
    let home = Path::new(&run.home);
    let runs = home.join(OWN).join("runs");
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&runs).map_err(|_| Refused::NotStarted)?;
    let folder = (0..100).map(|n| runs.join(format!("{}-{n}", std::process::id()))).find(|p| std::fs::DirBuilder::new().mode(0o700).create(p).is_ok()).ok_or(Refused::NotStarted)?;
    let made = (|| -> Option<(u16, Vec<String>)> {
        let snap = kept(home, &version, &manifest)?;
        for sub in ["root/system/runtime/thinking", "config", "models", "repro"] {
            std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder.join(sub)).ok()?;
        }
        std::fs::write(folder.join("config/models.json"), registry(&release, bytes, &sum)?).ok()?;
        let link = folder.join("models").join(MODEL_FILE);
        model_linked(home, word, bytes, &sum, &link)?;
        let port = free_port()?;
        let text = |p: &Path| p.to_str().map(String::from);
        let (server, library) = (snap.join(SERVER), snap.join(LIBRARY));
        let mut command = vec!["/usr/bin/sandbox-exec".to_string()];
        for (name, value) in [("APP", &server), ("OWN", &server), ("SNAP", &snap), ("LIB", &library), ("MODEL", &link), ("RUN", &folder)] {
            command.extend(["-D".to_string(), format!("{name}={}", text(value)?)]);
        }
        let above = folders_above(&[&server, &link, &folder], &mut command);
        let profile = format!("{}{above}(allow network-bind network-inbound (local ip \"localhost:{port}\"))\n", crate::profiles::MODEL_CONTAINER);
        command.extend(["-p".to_string(), profile, text(&server)?]);
        Some((port, command))
    })();
    let Some((port, command)) = made else {
        let _ = std::fs::remove_dir_all(&folder);
        return Err(Refused::NotStarted);
    };
    let at = |sub: &str| folder.join(sub).to_string_lossy().into_owned();
    let told = vec![
        ("THINKING_HOST".to_string(), "127.0.0.1".to_string()),
        ("THINKING_PORT".to_string(), port.to_string()),
        ("THINKING_PROJECT_ROOT".to_string(), at("root")),
        ("THINKING_CONFIG_DIR".to_string(), at("config")),
        ("THINKING_MODEL_DIRS_FLAT".to_string(), at("models")),
        ("REPRO_BUNDLE_DIR".to_string(), at("repro")),
    ];
    let limits = Limits { bytes: WRITE, room: (run.shell * 1024).saturating_add(bytes).saturating_add(ROOM), seconds: PROCESSOR };
    Ok(Ready { role: "model", terminal: None, command, told, limits, model: Some(Model { port, run: folder.to_string_lossy().into_owned() }), before: None })
}

/// A model's run folder, removed once it has ended. lzrprf's kept copy of the runtime stays for the next.
pub fn removed(model: &Model) {
    let _ = std::fs::remove_dir_all(&model.run);
}

/// How long a model is given to say it is ready: 5 minutes, for a large model is read from a slow disk.
pub const READY_WITHIN: std::time::Duration = std::time::Duration::from_secs(300);
/// The most of a health answer read: 64 KiB.
const HEALTH_MOST: u64 = 64 * 1024;

/// The runtime's state as its health answer says it (`loading`, `ready`, `failed`), or nothing when it did not answer.
pub fn health(port: u16) -> Option<String> {
    use std::time::Duration;
    let mut stream = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(1)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    stream.write_all(b"GET /api/health HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n").ok()?;
    let mut got = Vec::new();
    stream.take(HEALTH_MOST).read_to_end(&mut got).ok()?;
    let text = String::from_utf8_lossy(&got);
    let at = text.find("\"state\":\"")? + 9;
    let state: String = text[at..].chars().take_while(|c| c.is_ascii_lowercase()).collect();
    (!state.is_empty()).then_some(state)
}

/// One question carried: lzrprf connects to the model's port and copies both ways between it and the brain's end of the
/// pair, each way on a thread of its own, until either side ends. Whether the model could be reached.
pub fn carried(port: u16, pair: std::os::unix::net::UnixStream) -> bool {
    let Ok(model) = std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), std::time::Duration::from_secs(5)) else { return false };
    let (Ok(model_back), Ok(pair_back)) = (model.try_clone(), pair.try_clone()) else { return false };
    let one_way = |mut from: Box<dyn Read + Send>, mut to: Box<dyn Write + Send>, end: Box<dyn FnOnce() + Send>| {
        std::thread::Builder::new().stack_size(64 * 1024).spawn(move || {
            let _ = std::io::copy(&mut from, &mut to);
            end();
        })
    };
    let (up_end, down_end) = (model.try_clone(), pair.try_clone());
    let (Ok(up_end), Ok(down_end)) = (up_end, down_end) else { return false };
    let up = one_way(Box::new(pair), Box::new(model), Box::new(move || { let _ = up_end.shutdown(std::net::Shutdown::Write); }));
    let down = one_way(Box::new(model_back), Box::new(pair_back), Box::new(move || { let _ = down_end.shutdown(std::net::Shutdown::Write); }));
    up.is_ok() && down.is_ok()
}

/// Whether `process` holds a TCP listener on 127.0.0.1 at `port`: a model that answers ready on a port it does not hold
/// is another program's answer.
#[cfg(target_os = "macos")]
pub fn listens_on(pid: i32, port: u16) -> bool {
    use std::os::raw::{c_int, c_void};
    extern "C" {
        fn proc_pidinfo(pid: c_int, flavor: c_int, arg: u64, buffer: *mut c_void, size: c_int) -> c_int;
        fn proc_pidfdinfo(pid: c_int, fd: c_int, flavor: c_int, buffer: *mut c_void, size: c_int) -> c_int;
    }
    // MEASURED(the values and offsets of <sys/proc_info.h> in this Mac's SDK, printed by offsetof, 2026-12-08; the test
    // a_process_is_found_listening_on_its_own_port_alone reads them back from a listener of its own)
    const PROC_PIDLISTFDS: c_int = 1;
    const PROC_PIDFDSOCKETINFO: c_int = 3;
    const PROX_FDTYPE_SOCKET: u32 = 2;
    const SOCKET_INFO: usize = 792;
    const KIND: usize = 256;
    const SOCKINFO_TCP: i32 = 2;
    const LOCAL_PORT: usize = 268;
    const VFLAG: usize = 288;
    const INI_IPV4: u8 = 1;
    const LOCAL_ADDRESS4: usize = 324;
    const STATE: usize = 344;
    const TSI_S_LISTEN: i32 = 1;
    let word = |b: &[u8], at: usize| i32::from_ne_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let mut fds = vec![0u8; 8 * 1024];
    // SAFETY: the buffer is ours and its size is told; the call writes at most that many bytes.
    let got = unsafe { proc_pidinfo(pid, PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), fds.len() as c_int) };
    if got <= 0 {
        return false;
    }
    fds[..got as usize].chunks_exact(8).any(|one| {
        let (fd, kind) = (word(one, 0), word(one, 4) as u32);
        if kind != PROX_FDTYPE_SOCKET {
            return false;
        }
        let mut info = vec![0u8; SOCKET_INFO];
        // SAFETY: as above, for one descriptor of the process.
        let read = unsafe { proc_pidfdinfo(pid, fd, PROC_PIDFDSOCKETINFO, info.as_mut_ptr().cast(), SOCKET_INFO as c_int) };
        read as usize == SOCKET_INFO
            && word(&info, KIND) == SOCKINFO_TCP
            && word(&info, STATE) == TSI_S_LISTEN
            && u16::from_be((word(&info, LOCAL_PORT) as u32 & 0xffff) as u16) == port
            && info[VFLAG] & INI_IPV4 != 0
            && info[LOCAL_ADDRESS4..LOCAL_ADDRESS4 + 4] == [127, 0, 0, 1]
    })
}

#[cfg(not(target_os = "macos"))]
pub fn listens_on(_pid: i32, _port: u16) -> bool {
    false    // the model runs on macOS alone (sandbox-exec)
}
