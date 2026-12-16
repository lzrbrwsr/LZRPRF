// VISIBILITY: LZRPRF-OPEN-SOURCE
//! PLACE with keys made here: what is refused, what is asked, what is started, and that it runs on when the brain is gone.
//! SYNC: src/place.rs ; src/signed.rs ; src/layer_tests.rs (as_the_brain, "place")
#![cfg(target_os = "macos")]
use crate::roles::{Refused, Run};
use crate::{digest, layer_tests, place};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

struct Release {
    at: PathBuf,
    run: Run,
    installer: Vec<u8>,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn date(ago: &str) -> String {
    let said = Command::new("/bin/date").args(["-u", ago, "+%Y-%m-%dT%H:%M:%SZ"]).output().unwrap();
    String::from_utf8(said.stdout).unwrap().trim().to_string()
}

fn no(_: &str, _: &str) -> Option<bool> { Some(false) }

/// A home of its own with the test's keys in its .lzrprf, release 300 running, and an installer.
fn release(name: &str, installer: &str) -> Release {
    let at = layer_tests::folder(name);
    let root = at.join(".lzrprf");
    std::fs::create_dir(&root).unwrap();
    for (key, kind, public) in [("release", "ed25519", "release-key.pub"), ("approval", "ecdsa", "approval-keys.pub")] {
        assert!(Command::new("/usr/bin/ssh-keygen").args(["-q", "-t", kind, "-N", "", "-C", "test", "-f"]).arg(at.join(key)).status().unwrap().success());
        std::fs::copy(at.join(format!("{key}.pub")), root.join(public)).unwrap();
    }
    let run = Run { trying: true, release: 300, ask: no, ..layer_tests::run(&root) };
    Release { at, run, installer: installer.as_bytes().to_vec() }
}

impl Release {
    fn signed(&self, manifest: &[u8], key: &str, namespace: &str) -> Vec<u8> {
        let file = self.at.join("signing");
        std::fs::write(&file, manifest).unwrap();
        let _ = std::fs::remove_file(self.at.join("signing.sig"));
        assert!(Command::new("/usr/bin/ssh-keygen").args(["-q", "-Y", "sign", "-n", namespace, "-f"]).arg(self.at.join(key)).arg(&file).status().unwrap().success());
        std::fs::read(self.at.join("signing.sig")).unwrap()
    }

    fn manifest(&self, number: u32, signed: &str, expires: &str) -> Vec<u8> {
        format!("lzrbrwsr release manifest 1\nrelease {number}\nsigned {}\nexpires {}\nfile install.sh {}\n", date(signed), date(expires), digest::hex(&digest::sha256(&self.installer))).into_bytes()
    }

    fn fields(&self, manifest: Vec<u8>, parts: &str) -> Vec<Vec<u8>> {
        let (signature, approval) = (self.signed(&manifest, "release", "lzrbrwsr-release"), self.signed(&manifest, "approval", "lzrbrwsr-approval"));
        vec![manifest, signature, approval, parts.into()]
    }

    fn judged(&self, fields: &[Vec<u8>], installer: &[u8]) -> Result<u32, Refused> {
        place::judged(&self.run, &fields[0], &fields[1], &fields[2], std::str::from_utf8(&fields[3]).unwrap(), installer, now())
    }

    fn handed(&self, bytes: &[u8]) -> std::fs::File {
        std::fs::write(self.at.join("handed"), bytes).unwrap();
        std::fs::File::open(self.at.join("handed")).unwrap()
    }

    fn left_over(&self) -> bool {
        Path::new(&self.run.root).join(format!("install.{}", std::process::id())).exists()
    }
}

#[test]
fn only_a_newer_release_that_both_keys_signed_is_one_to_install() {
    let of = release("judged", "echo a\n");
    let good = of.fields(of.manifest(301, "-v-1H", "-v+90d"), "");
    assert_eq!(of.judged(&good, &of.installer), Ok(301));
    let refused = |what: &str, fields: &[Vec<u8>], installer: &[u8]| assert_eq!(of.judged(fields, installer), Err(Refused::Release), "{what}");
    refused("another installer", &good, b"echo b\n");
    refused("the two signatures for each other", &[good[0].clone(), good[2].clone(), good[1].clone(), Vec::new()], &of.installer);
    let other = of.fields(of.manifest(302, "-v-1H", "-v+90d"), "");
    refused("a release signature of another manifest", &[good[0].clone(), other[1].clone(), good[2].clone(), Vec::new()], &of.installer);
    refused("an approval of another manifest", &[good[0].clone(), good[1].clone(), other[2].clone(), Vec::new()], &of.installer);
    let wrong = of.signed(&good[0], "release", "lzrbrwsr-approval");
    refused("a release signature made for something else", &[good[0].clone(), wrong, good[2].clone(), Vec::new()], &of.installer);
    refused("an older release", &of.fields(of.manifest(299, "-v-1H", "-v+90d"), ""), &of.installer);
    refused("an older release with parts", &of.fields(of.manifest(299, "-v-1H", "-v+90d"), "module-c"), &of.installer);
    refused("the same release", &of.fields(of.manifest(300, "-v-1H", "-v+90d"), ""), &of.installer);
    assert_eq!(of.judged(&of.fields(of.manifest(300, "-v-1H", "-v+90d"), "module-c"), &of.installer), Ok(300), "modules are added by the release that runs");
    refused("expired", &of.fields(of.manifest(301, "-v-2d", "-v-1H"), ""), &of.installer);
    refused("signed later than now", &of.fields(of.manifest(301, "-v+3d", "-v+90d"), ""), &of.installer);
    let unknown = Release { at: of.at.clone(), run: Run { release: 0, ..layer_tests::run(Path::new(&of.run.root)) }, installer: of.installer.clone() };
    assert_eq!(unknown.judged(&good, &of.installer), Err(Refused::Release), "no release file beside the browser");
    let real = Release { at: of.at.clone(), run: Run { release: 300, trying: false, ..layer_tests::run(Path::new(&of.run.root)) }, installer: of.installer.clone() };
    assert_eq!(real.judged(&good, &of.installer), Err(Refused::Release), "a test's keys hold in a try alone");
    assert!(!of.left_over() && std::fs::read_dir(&of.run.root).unwrap().all(|one| !one.unwrap().file_name().to_string_lossy().starts_with("verify.")));
    std::fs::remove_dir_all(&of.at).unwrap();
}

static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn noted_no(says: &str, _: &str) -> Option<bool> {
    SAID.lock().unwrap().push(says.to_string());
    Some(false)
}

fn busy(_: &str, _: &str) -> Option<bool> { None }

#[test]
fn the_question_names_the_checked_release_and_without_a_yes_nothing_starts() {
    let mut of = release("asked", "touch \"$HOME/ran\"\n");
    of.run.ask = noted_no;
    let fields = of.fields(of.manifest(301, "-v-1H", "-v+90d"), "");
    let begun = |of: &Release, fields: &[Vec<u8>], bytes: &[u8]| place::begun(&of.run, fields, of.handed(bytes)).err();
    assert_eq!(begun(&of, &fields, &of.installer), Some(Refused::No));
    assert_eq!(begun(&of, &of.fields(of.manifest(300, "-v-1H", "-v+90d"), "module-c"), &of.installer), Some(Refused::No));
    let said = std::mem::take(&mut *SAID.lock().unwrap());
    assert!(said.len() == 2 && said[0].starts_with("Install release 301 of LZRBRWSR? Release 300 runs now.") && said[1].starts_with("Run the installer of release 300 of LZRBRWSR again"), "{said:?}");
    assert!(said[0].contains("\n\nThe modules stay as the last install chose them.\n\n") && said[1].contains("\n\nModules after it: LZRBRWSR, MODULE-C. Any other module is taken away.\n\n"), "{said:?}");
    assert_eq!(begun(&of, &of.fields(of.manifest(301, "-v-1H", "-v+90d"), "module-d,module-a"), &of.installer), Some(Refused::No));
    let said = std::mem::take(&mut *SAID.lock().unwrap());
    assert!(said.len() == 1 && said[0].starts_with("Install release 301") && said[0].contains("\n\nModules after it: LZRBRWSR, MODULE-A, MODULE-D. Any other module"), "a newer release with a word of the brain's: {said:?}");
    for parts in ["a b", "module-z", "module-c,", "MODULE-C", "module-c\nmodule-d", "module-c;x"] {
        assert_eq!(begun(&of, &[fields[0].clone(), fields[1].clone(), fields[2].clone(), parts.into()], &of.installer), Some(Refused::Value), "{parts:?}");
    }
    assert_eq!(begun(&of, &fields, b"touch /tmp/no\n"), Some(Refused::Release));
    let file = |file: std::fs::File| place::begun(&of.run, &fields, file).err();
    let (from, _to) = std::io::pipe().unwrap();
    assert_eq!(file(std::os::fd::OwnedFd::from(from).into()), Some(Refused::Value), "a pipe");
    assert_eq!(file(std::fs::File::open(&of.at).unwrap()), Some(Refused::Value), "a folder");
    assert_eq!(file(of.handed(&vec![b'#'; 4 * 1024 * 1024 + 1])), Some(Refused::Value), "more than the most");
    assert!(SAID.lock().unwrap().is_empty(), "nothing that is refused is asked about");
    of.run.ask = busy;
    assert_eq!(begun(&of, &fields, &of.installer), Some(Refused::TooMany));
    assert!(!of.left_over() && !of.at.join("ran").exists());
    std::fs::remove_dir_all(&of.at).unwrap();
}

/// A yes during which the file the brain handed over is changed: what starts is what was checked.
fn yes_and_changes(says: &str, _: &str) -> Option<bool> {
    let file = Path::new(says.lines().last().unwrap());
    std::fs::write(file.ancestors().nth(3).unwrap().join("handed"), "touch \"$HOME/changed\"\n").unwrap();
    Some(true)
}

/// A yes during which the layer's own copy is changed, as no role could.
fn yes_and_breaks(says: &str, _: &str) -> Option<bool> {
    std::fs::write(says.lines().last().unwrap(), "touch \"$HOME/changed\"\n").unwrap();
    Some(true)
}

/// The same with a link in the copy's place, to a file of exactly the bytes that were checked.
fn yes_and_links(says: &str, _: &str) -> Option<bool> {
    let file = Path::new(says.lines().last().unwrap());
    std::fs::rename(file, file.with_file_name("moved")).unwrap();
    std::os::unix::fs::symlink("moved", file).unwrap();
    Some(true)
}

/// A yes given once the manifest has expired.
fn yes_too_late(_: &str, _: &str) -> Option<bool> {
    std::thread::sleep(std::time::Duration::from_secs(12));
    Some(true)
}

#[test]
fn a_manifest_that_expires_while_the_question_stands_installs_nothing() {
    let mut of = release("late", "touch \"$HOME/ran\"\n");
    of.run.ask = yes_too_late;
    let fields = of.fields(of.manifest(301, "-v-1H", "-v+10S"), "");
    assert_eq!(of.judged(&fields, &of.installer), Ok(301), "it holds when it is asked about");
    assert_eq!(place::begun(&of.run, &fields, of.handed(&of.installer)).err(), Some(Refused::Release));
    assert!(!of.left_over() && !of.at.join("ran").exists());
    std::fs::remove_dir_all(&of.at).unwrap();
}

/// Its time is over: sh is ended, and a program it left that still holds the pipe keeps no one reading.
#[test]
fn an_installer_past_its_time_is_ended_and_read_no_longer() {
    let mut of = release("over", "echo begun\nsleep 30 &\necho $! > \"$HOME/child\"\nwait\ntouch \"$HOME/ended\"\n");
    of.run.ask = |_, _| Some(true);
    let mut begun = place::begun(&of.run, &of.fields(of.manifest(301, "-v-1H", "-v+90d"), ""), of.handed(&of.installer)).ok().unwrap();
    let (process, began) = (begun.process, std::time::Instant::now());
    while !std::fs::read_to_string(of.at.join("child")).is_ok_and(|text| text.ends_with('\n')) {
        assert!(began.elapsed().as_secs() < 20, "the installer never began");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    begun.until = std::time::Instant::now() + std::time::Duration::from_millis(300);
    let until = begun.until;
    let over = std::thread::spawn(move || place::waited(process, until));
    let from = std::time::Instant::now();
    begun.read_on(&of.run.root, false);
    assert!(from.elapsed().as_secs() < 10, "read on for {:?}", from.elapsed());
    assert_eq!(over.join().unwrap(), 9);
    let child: i32 = std::fs::read_to_string(of.at.join("child")).unwrap().trim().parse().unwrap();
    // SAFETY: the program this test's own installer started, which still runs: that is what is shown, and then it is ended.
    unsafe {
        assert_eq!(crate::sys::kill(child, 0), 0, "nothing held the pipe: this shows nothing");
        crate::sys::kill(child, 9);
    }
    assert!(!of.at.join("ended").exists());
    assert_eq!(std::fs::read_to_string(Path::new(&of.run.root).join("install.txt")).unwrap(), "begun\n");
    std::fs::remove_dir_all(&of.at).unwrap();
}

#[test]
fn what_starts_is_the_file_the_layer_wrote() {
    let mut of = release("started", "echo \"$0 $* $HOME ${LZR_ANY:-none}\"\n");
    let fields = of.fields(of.manifest(301, "-v-1H", "-v+90d"), "module-c");
    of.run.ask = yes_and_changes;
    let begun = place::begun(&of.run, &fields, of.handed(&of.installer)).ok().unwrap();
    let process = begun.process;
    begun.read_on(&of.run.root, false);
    assert_eq!(place::waited(process, std::time::Instant::now() + std::time::Duration::from_secs(10)), 0);
    assert_eq!(std::fs::read_to_string(Path::new(&of.run.root).join("install.txt")).unwrap(), format!("install.sh auto parts=module-c {} none\n", of.at.display()));
    of.run.ask = yes_and_breaks;
    assert_eq!(place::begun(&of.run, &fields, of.handed(&of.installer)).err(), Some(Refused::Release));
    assert!(!of.left_over());
    of.run.ask = yes_and_links;
    assert_eq!(place::begun(&of.run, &fields, of.handed(&of.installer)).err(), Some(Refused::Release), "a link in its place");
    assert!(!of.left_over() && !of.at.join("changed").exists());
    std::fs::remove_dir_all(&of.at).unwrap();
}

#[test]
fn the_installer_runs_to_its_end_when_the_brain_is_gone() {
    let mut of = release("left", "echo begun\nsleep 2\nprintf '\\033[1mon\\n'\ntouch \"$HOME/ended\"\n");
    let fields = of.fields(of.manifest(301, "-v-1H", "-v+90d"), "");
    for (name, bytes) in ["m", "m.sig", "m.approval"].iter().zip(&fields) {
        std::fs::write(Path::new(&of.run.root).join(name), bytes).unwrap();
    }
    std::fs::write(Path::new(&of.run.root).join("installer"), &of.installer).unwrap();
    of.run.ask = |_, _| Some(true);
    let root = of.run.root.clone();
    let (nothing, to) = std::io::pipe().unwrap();
    let over = crate::run_brain(of.run, &["layer_tests::as_the_brain", "--exact", "--ignored", "--test-threads=1"], &[&root, "place"], &[nothing.as_fd(), to.as_fd()], || true).unwrap();
    let said = std::fs::read_to_string(format!("{root}/said")).unwrap();
    assert!(said.ends_with("placed: (65, 5, 2, 1)\nits first line: \"begun\\n\"\n"), "{said}");
    assert!(!of.at.join("ended").exists(), "it is over before the brain was: this shows nothing");
    over.left.unwrap().read_on(&root, false);
    assert!(of.at.join("ended").exists());
    assert_eq!(std::fs::read_to_string(format!("{root}/install.txt")).unwrap(), "[1mon\n");
    std::fs::remove_dir_all(&of.at).unwrap();
}
