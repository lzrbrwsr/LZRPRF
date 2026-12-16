// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The model role: lzrprf finds LZRGNT's runtime and model itself, checks them against the release, and contains them.
use crate::layer_tests::{folder, run};
use crate::roles::{self, Refused};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

const VERSION: &str = "1.0";

pub struct Made {
    pub at: PathBuf,
    pub browser: PathBuf,
    snap: PathBuf,
    model: PathBuf,
}

fn sum(bytes: &[u8]) -> String {
    crate::digest::hex(&crate::digest::sha256(bytes))
}

fn put(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A home with the runtime snapshot and the micro model, and a browser whose release names both.
fn made(name: &str) -> Made {
    made_in(folder(name), b"#!/bin/sh\n")
}

/// The same in `at`, with `server` as the runtime's server.
pub fn made_in(at: PathBuf, server: &[u8]) -> Made {
    let browser = at.join("b/lzrbrwsr");
    put(&browser, b"");
    let snap = at.join(format!(".lzrprf/gnt/runtime/thinking-runtime-{VERSION}"));
    let library = b"a library".as_slice();
    put(&snap.join("bin/thinking-server"), server);
    std::fs::set_permissions(snap.join("bin/thinking-server"), std::fs::Permissions::from_mode(0o755)).unwrap();
    put(&snap.join("lib/libthinking.0.dylib"), library);
    let manifest = format!("file bin/thinking-server {}\nfile lib/libthinking.0.dylib {}\n", sum(server), sum(library));
    put(&snap.join("manifest"), manifest.as_bytes());
    let model = at.join(".lzrprf/gnt/models/lzrgnt-micro.model");
    put(&model, b"a model");
    released(&at, &browser, &sum(manifest.as_bytes()), &sum(b"a model"));
    Made { at, browser, snap, model }
}

fn released(_at: &Path, browser: &Path, manifest: &str, model: &str) {
    let release = format!(
        "release 1\nruntime {VERSION} {manifest} {} 123\nmodel micro 7 {model} https://a.example/m https://a.example/l\n",
        "0".repeat(64)
    );
    let release = format!("{release}registry {}\n", registry_line());
    put(&browser.parent().unwrap().join("release"), release.as_bytes());
}

/// A registry as a release carries it, on one line: its own words, and the places lzrprf fills.
fn registry_line() -> &'static str {
    "{\"models\":[{\"artifact\":\"<<MODEL_FILE>>\",\"artifact_sha256\":\"<<MODEL_SUM>>\",\"expected_resident_bytes\":<<RESIDENT_BYTES>>,\"anything\":\"the release's\"}]}"
}

fn ready(m: &Made, values: &[&[u8]]) -> Result<roles::Ready, Refused> {
    let fields: Vec<Vec<u8>> = [&b"model"[..]].iter().chain(values).map(|v| v.to_vec()).collect();
    let run = roles::Run { browser: m.browser.to_str().unwrap().into(), home: m.at.to_str().unwrap().into(), ..run(&m.at) };
    roles::ready(&run, 0, &fields)
}

fn gone(ready: roles::Ready) {
    let model = ready.model.unwrap();
    crate::model::removed(&model);
    assert!(!Path::new(&model.run).exists(), "its run folder is removed");
}

/// The browser names the release's size word and the file's bytes; lzrprf finds the rest, checks it, and contains it.
#[test]
fn the_model_is_found_checked_and_contained_by_lzrprf() {
    let m = made("model-started");
    let started = ready(&m, &[b"micro", b"7"]).unwrap();
    assert_eq!(started.role, "model");
    assert!(started.terminal.is_none());
    let model = started.model.clone().unwrap();
    // lzrprf's copy of the server, made as it was summed: a file the browser rewrites after the check is not the one started.
    let server = m.at.join(format!(".lzrprf/lzrprf-gnt/runtimes/thinking-runtime-{VERSION}/bin/thinking-server"));
    assert_eq!(started.command.first().map(String::as_str), Some("/usr/bin/sandbox-exec"));
    assert_eq!(started.command.last().map(String::as_str), server.to_str(), "lzrprf's copy of the runtime's server");
    assert_eq!(std::fs::read(&server).unwrap(), std::fs::read(m.snap.join("bin/thinking-server")).unwrap());
    put(&m.snap.join("bin/thinking-server"), b"#!/bin/sh\nrewritten\n");
    assert_eq!(std::fs::read(&server).unwrap(), b"#!/bin/sh\n", "the browser's rewrite does not reach the copy");
    let profile = &started.command[started.command.iter().position(|w| w == "-p").unwrap() + 1];
    assert!(profile.contains(&format!("(allow network-bind network-inbound (local ip \"localhost:{}\"))", model.port)), "one listener, on its own port");
    assert!(profile.contains("(deny default)"));
    let own = m.at.join(".lzrprf/lzrprf-gnt/runs");
    assert!(Path::new(&model.run).starts_with(&own), "its run folder is lzrprf's, outside the browser's: {}", model.run);
    let link = Path::new(&model.run).join("models/lzrgnt.gguf");
    let ours = m.at.join(".lzrprf/lzrprf-gnt/models/lzrgnt-micro.model");
    assert_eq!(std::fs::metadata(&link).unwrap().ino(), std::fs::metadata(&ours).unwrap().ino(), "the file it serves is lzrprf's own copy, which it summed");
    let told_registry = std::fs::read_to_string(Path::new(&model.run).join("config/models.json")).unwrap();
    assert_eq!(told_registry, format!("{{\"models\":[{{\"artifact\":\"lzrgnt.gguf\",\"artifact_sha256\":\"{}\",\"expected_resident_bytes\":900000007,\"anything\":\"the release's\"}}]}}\n", sum(b"a model")),
        "the registry is the release's line, with what lzrprf checked filled in");
    let told: Vec<(&str, &str)> = started.told.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
    let port = model.port.to_string();
    assert!(told.contains(&("THINKING_HOST", "127.0.0.1")) && told.contains(&("THINKING_PORT", port.as_str())));
    assert_eq!(started.limits.bytes, 64 << 20, "it writes its repro files alone");
    assert!(started.limits.room > 7, "room for its file and more");
    assert!(m.at.join(format!(".lzrprf/lzrprf-gnt/proofs/{}", sum(b"a model"))).is_file(), "lzrprf keeps its own proof of the sum");
    gone(started);
    std::fs::remove_dir_all(&m.at).unwrap();
}

#[test]
fn a_model_the_release_does_not_name_is_refused() {
    let m = made("model-values");
    for (what, values) in [
        ("no values", &[][..]),
        ("a size not named", &[&b"tiny"[..], b"7"]),
        ("other bytes", &[&b"micro"[..], b"8"]),
        ("a 0 first", &[&b"micro"[..], b"07"]),
        ("a NUL", &[&b"micro\0"[..], b"7"]),
        ("a value too many", &[&b"micro"[..], b"7", b"x"]),
    ] {
        assert_eq!(ready(&m, values).err(), Some(Refused::Value), "{what}");
    }
    std::fs::remove_dir_all(&m.at).unwrap();
}

/// lzrprf keeps one copy of a runtime's version, made once in its own folder: every start runs it and none writes it
/// again, for a program written fresh before each start costs its check by the system each time. A kept file changed
/// after it was made is never run: lzrprf puts the copy aside and makes another from a checked snapshot.
#[test]
fn one_kept_copy_of_the_runtime_serves_every_start() {
    let m = made("model-kept");
    let kept = m.at.join(format!(".lzrprf/lzrprf-gnt/runtimes/thinking-runtime-{VERSION}"));
    let server = kept.join("bin/thinking-server");
    let first = ready(&m, &[b"micro", b"7"]).unwrap();
    assert_eq!(first.command.last().map(String::as_str), server.to_str(), "lzrprf's kept copy");
    let mark = |p: &Path| std::fs::metadata(p).map(|f| (f.ino(), f.ctime(), f.ctime_nsec())).unwrap();
    let made_once = mark(&server);
    let second = ready(&m, &[b"micro", b"7"]).unwrap();
    assert_eq!(second.command.last(), first.command.last(), "the same copy");
    assert_eq!(mark(&server), made_once, "not written again while a model runs it");
    gone(second);
    gone(first);
    assert_eq!(mark(&server), made_once, "a model's end leaves it");
    put(&m.snap.join("bin/thinking-server"), b"#!/bin/sh\nrewritten\n");
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    assert_eq!(std::fs::read(&server).unwrap(), b"#!/bin/sh\n", "the browser's rewrite after the copy does not reach it");
    std::thread::sleep(std::time::Duration::from_millis(20));
    put(&server, b"#!/bin/sh\n");
    assert_eq!(ready(&m, &[b"micro", b"7"]).err(), Some(Refused::NotStarted), "a kept file written after it was made, and no checked snapshot to make another");
    put(&m.snap.join("bin/thinking-server"), b"#!/bin/sh\n");
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    assert_ne!(mark(&server), made_once, "made again from the checked snapshot");
    // A proof that no longer names the server proves nothing of it.
    let proof = kept.join(".proof");
    let text = std::fs::read_to_string(&proof).unwrap();
    put(&proof, text.lines().filter(|l| !l.starts_with("bin/")).map(|l| format!("{l}\n")).collect::<String>().as_bytes());
    put(&server, b"#!/bin/sh\nnot checked\n");
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    assert_eq!(std::fs::read(&server).unwrap(), b"#!/bin/sh\n", "the server its proof left out is not run, and made again");
    std::fs::remove_dir_all(&m.at).unwrap();
}

/// The model file a run reads is lzrprf's own clone of the browser's, in lzrprf's folder: the browser rewriting its file
/// while the model runs never reaches it, and a file it rewrote is cloned and summed again at the next start.
#[test]
fn the_model_lzrprf_runs_is_its_own_clone_of_the_browsers() {
    let m = made("model-clone");
    let models = m.at.join(".lzrprf/lzrprf-gnt/models");
    let ours = models.join("lzrgnt-micro.model");
    let ino = |p: &Path| std::fs::metadata(p).unwrap().ino();
    let first = ready(&m, &[b"micro", b"7"]).unwrap();
    let link = Path::new(&first.model.as_ref().unwrap().run).join("models/lzrgnt.gguf");
    assert_ne!(ino(&link), ino(&m.model), "never the browser's own file");
    assert_eq!(ino(&link), ino(&ours));
    let second = ready(&m, &[b"micro", b"7"]).unwrap();
    assert_eq!(ino(&ours), ino(&link), "the browser's file unchanged: lzrprf's copy as it is, not cloned again");
    gone(second);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::OpenOptions::new().write(true).open(&m.model).and_then(|mut f| std::io::Write::write_all(&mut f, b"A")).unwrap();
    assert_eq!(std::fs::read(&link).unwrap(), b"a model", "a rewrite while it runs does not reach what it reads");
    gone(first);
    assert_eq!(ready(&m, &[b"micro", b"7"]).err(), Some(Refused::NotStarted), "rewritten: cloned and summed again, and refused");
    let left: Vec<String> = std::fs::read_dir(&models).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert!(!left.iter().any(|name| name.ends_with(".new")), "a clone that failed its sum is removed at once: {left:?}");
    std::fs::OpenOptions::new().write(true).open(&m.model).and_then(|mut f| std::io::Write::write_all(&mut f, b"a")).unwrap();
    let before = ino(&ours);
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    assert_ne!(ino(&ours), before, "the browser's file written again: a new clone");
    std::fs::remove_dir_all(&m.at).unwrap();
}

/// A copy whose browser file is gone is removed at the next start, so disk the person freed stays free. Only lzrprf's
/// copies are removed: a file of another name, and a link, are left as they are, and nothing is removed through a link.
#[test]
fn a_copy_whose_browser_file_is_gone_is_removed_and_nothing_else() {
    let m = made("model-orphan");
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    let models = m.at.join(".lzrprf/lzrprf-gnt/models");
    assert!(models.join("lzrgnt-micro.model").is_file());
    let elsewhere = m.at.join("elsewhere");
    put(&elsewhere, b"not lzrprf's");
    std::os::unix::fs::symlink(&elsewhere, models.join("lzrgnt-small.model")).unwrap();
    put(&models.join("notes"), b"not a copy");
    std::fs::remove_file(&m.model).unwrap();
    assert_eq!(ready(&m, &[b"micro", b"7"]).err(), Some(Refused::NotStarted), "no model");
    assert!(std::fs::symlink_metadata(models.join("lzrgnt-micro.model")).is_err(), "its copy is removed");
    assert!(std::fs::symlink_metadata(models.join("lzrgnt-small.model")).is_ok_and(|m| m.file_type().is_symlink()), "a link is left");
    assert_eq!(std::fs::read(&elsewhere).unwrap(), b"not lzrprf's", "and what it names");
    assert!(models.join("notes").is_file(), "a file of another name is left");
    std::fs::remove_dir_all(&m.at).unwrap();
}

/// Where the disk cannot clone, lzrprf copies the file while it sums it, and runs the copy.
#[test]
fn without_a_clone_the_copy_is_made_while_it_is_summed() {
    let m = made("model-copy");
    crate::model::NO_CLONE.with(|no| no.set(true));
    let started = ready(&m, &[b"micro", b"7"]).unwrap();
    crate::model::NO_CLONE.with(|no| no.set(false));
    let link = Path::new(&started.model.as_ref().unwrap().run).join("models/lzrgnt.gguf");
    assert_ne!(std::fs::metadata(&link).unwrap().ino(), std::fs::metadata(&m.model).unwrap().ino());
    assert_eq!(std::fs::read(&link).unwrap(), b"a model");
    gone(started);
    std::fs::remove_dir_all(&m.at).unwrap();
}

/// Everything the browser could write is checked again by lzrprf: the snapshot file by file, the model by its sum.
#[test]
fn a_runtime_or_model_the_browser_changed_is_not_started() {
    type Change = fn(&Made);
    let changes: [(&str, Change); 8] = [
        ("the server changed by one byte", |m| put(&m.snap.join("bin/thinking-server"), b"#!/bin/sh\n\n")),
        ("the manifest changed", |m| {
            let mut text = std::fs::read(m.snap.join("manifest")).unwrap();
            text.extend_from_slice(b"one more line\n");
            put(&m.snap.join("manifest"), &text);
        }),
        ("a manifest the release names, without the server", |m| {
            let text = format!("file lib/libthinking.0.dylib {}\n", sum(b"a library"));
            put(&m.snap.join("manifest"), text.as_bytes());
            released(&m.at, &m.browser, &sum(text.as_bytes()), &sum(b"a model"));
        }),
        ("the library a link", |m| {
            std::fs::remove_file(m.snap.join("lib/libthinking.0.dylib")).unwrap();
            std::os::unix::fs::symlink("/usr/lib/libSystem.B.dylib", m.snap.join("lib/libthinking.0.dylib")).unwrap();
        }),
        ("no snapshot", |m| std::fs::remove_dir_all(&m.snap).unwrap()),
        ("another model of the same size", |m| put(&m.model, b"A model")),
        ("no model", |m| std::fs::remove_file(&m.model).unwrap()),
        ("the model a link", |m| {
            let elsewhere = m.at.join("elsewhere");
            put(&elsewhere, b"a model");
            std::fs::remove_file(&m.model).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &m.model).unwrap();
        }),
    ];
    for (what, change) in changes {
        let m = made("model-changed");
        // A proof the browser wrote in its own folder proves nothing.
        put(&m.at.join(format!(".lzrprf/gnt/proofs/{}", sum(b"a model"))), b"proof 1 anything\n");
        change(&m);
        assert_eq!(ready(&m, &[b"micro", b"7"]).err(), Some(Refused::NotStarted), "{what}");
        assert!(std::fs::read_dir(m.at.join(".lzrprf/lzrprf-gnt/runs")).map_or(true, |mut d| d.next().is_none()), "{what}: no run folder is left");
        std::fs::remove_dir_all(&m.at).unwrap();
    }
}

/// lzrprf's proof saves summing the file again only while the file is the one it summed: a model rewritten in place, its
/// size kept, is summed again (its change time moved, which no process can set back).
#[test]
fn lzrprfs_proof_holds_for_the_file_it_summed_alone() {
    let m = made("model-proof");
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    let proof = m.at.join(format!(".lzrprf/lzrprf-gnt/proofs/{}", sum(b"a model")));
    assert!(proof.is_file());
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::OpenOptions::new().write(true).open(&m.model).and_then(|mut f| std::io::Write::write_all(&mut f, b"A")).unwrap();
    assert_eq!(ready(&m, &[b"micro", b"7"]).err(), Some(Refused::NotStarted), "rewritten in place");
    std::fs::OpenOptions::new().write(true).open(&m.model).and_then(|mut f| std::io::Write::write_all(&mut f, b"a")).unwrap();
    gone(ready(&m, &[b"micro", b"7"]).unwrap());
    std::fs::remove_dir_all(&m.at).unwrap();
}

/// The runtime's stand-in, which this program becomes when it is started as `thinking-server` (main.rs in_tests): it
/// listens on the port it is told, says it is ready, and answers each question with the words it was asked.
pub fn stand_in() -> i32 {
    use std::io::{Read, Write};
    let Some(port) = std::env::var("THINKING_PORT").ok().and_then(|p| p.parse::<u16>().ok()) else { return 2 };
    let Ok(listener) = std::net::TcpListener::bind(("127.0.0.1", port)) else { return 3 };
    let mut loading = 10;    // it loads for its first ten looks (a second), so an ask before it is ready can be seen refused
    for asked in listener.incoming() {
        let Ok(mut asked) = asked else { continue };
        let mut got = Vec::new();
        let mut room = [0u8; 4096];
        // the head, then as many bytes as its length says
        while let Ok(n @ 1..) = asked.read(&mut room) {
            got.extend_from_slice(&room[..n]);
            let text = String::from_utf8_lossy(&got).into_owned();
            if let Some(at) = text.find("\r\n\r\n") {
                let length = text.lines().find_map(|l| l.strip_prefix("Content-Length: ")).and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0);
                if got.len() >= at + 4 + length {
                    break;
                }
            }
        }
        let text = String::from_utf8_lossy(&got).into_owned();
        let answer = if text.starts_with("GET /api/health") {
            loading -= i32::from(loading > 0);
            format!("{{\"state\":\"{}\"}}", if loading > 0 { "loading" } else { "ready" })
        } else {
            format!("answered: {}", text.split_once("\r\n\r\n").map_or("", |(_, body)| body))
        };
        let _ = write!(asked, "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{answer}", answer.len());
    }
    0
}

/// The brain's side, through lzrprf: START model, READY when the model's own process holds its port, ASK carried to it
/// and answered whole, and nothing asked of a model before it is ready, after its end, or by a handle not started.
#[test]
#[cfg(target_os = "macos")]
fn the_model_is_started_and_asked_through_lzrprf_alone() {
    let server = std::fs::read(crate::own::myself()).unwrap();
    let made = std::cell::RefCell::new(None);
    let (end, said, _) = crate::layer_tests::brain_of("model-asked", "model", |run| {
        let m = made_in(PathBuf::from(&run.folder), &server);
        let run = roles::Run { browser: m.browser.to_str().unwrap().into(), home: m.at.to_str().unwrap().into(), ..run };
        *made.borrow_mut() = Some(m);
        run
    });
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said.lines().filter_map(|l| l.strip_prefix("model ")).collect::<Vec<_>>().join("\n"),
        "an ask of no model: (71, 1, [[2]])\nstarted: (65, 2, 2)\nan ask before it is ready: (71, 6, [[2]])\nready: (72, true, Some(2))\nasked: (69, 3)\nit answered: \"HTTP/1.0 200 OK\\r\\nContent-Length: 15\\r\\n\\r\\nanswered: hello\"\nended: (66, true)\nruns left after its end: 0\nan ask after its end: (71, 5, [[2]])", "{said}");
}

/// The look at a process's listeners: this process's own listener on 127.0.0.1 is found at its port alone, and another
/// process (the system's first) is not found holding it. A model that answers ready on a port it does not hold is not asked.
#[test]
#[cfg(target_os = "macos")]
fn a_process_is_found_listening_on_its_own_port_alone() {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let me = std::process::id() as i32;
    assert!(crate::model::listens_on(me, port));
    assert!(!crate::model::listens_on(me, port.wrapping_add(1)));
    assert!(!crate::model::listens_on(1, port), "another process does not hold it");
    let connected = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mine = connected.local_addr().unwrap().port();
    assert!(!crate::model::listens_on(me, mine), "a connection is not a listener");
}

/// The registry is the release's line: without it, with two, or with one that has no place for the model's sum, the
/// model does not start, and no run folder is left.
#[test]
fn a_release_without_one_registry_for_this_model_starts_no_model() {
    let m = made("model-registry");
    let beside = m.browser.parent().unwrap().join("release");
    let release = std::fs::read_to_string(&beside).unwrap();
    assert!(ready(&m, &[b"micro", b"7"]).map(gone).is_ok(), "with its one line, it starts");
    let no_line: String = release.lines().filter(|l| !l.starts_with("registry ")).map(|l| format!("{l}\n")).collect();
    put(&beside, no_line.as_bytes());
    assert!(matches!(ready(&m, &[b"micro", b"7"]), Err(Refused::NotStarted)), "no registry line in the release");
    put(&beside, format!("{release}registry {}\n", registry_line()).as_bytes());
    assert!(matches!(ready(&m, &[b"micro", b"7"]), Err(Refused::NotStarted)), "two registry lines");
    put(&beside, format!("{no_line}registry {{\"models\":[]}}\n").as_bytes());
    assert!(matches!(ready(&m, &[b"micro", b"7"]), Err(Refused::NotStarted)), "a registry with no place for the model's sum");
    assert!(!m.at.join(".lzrprf/lzrprf-gnt/runs").read_dir().unwrap().any(|_| true), "no run folder is left of a refusal");
    std::fs::remove_dir_all(&m.at).unwrap();
}
