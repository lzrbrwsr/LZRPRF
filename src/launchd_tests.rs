// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The person's launchd jobs through lzrprf: a stand-in launchctl (this program, started by that name) that writes down
//! its words and answers `print` as launchd does.
use crate::layer_tests::{folder, run};
use crate::roles::{self, Refused};
use std::path::{Path, PathBuf};

/// launchctl, as this program stands in for it (main.rs in_tests): its words said on its output, and for `print`, which
/// lzrprf runs itself, written beside it too (started by the role it may write no file, as launchctl writes none); `print`
/// of a job answers its property list and program: in the user's LaunchAgents, or, for a label starting "brain.", in the
/// browser's own folder.
pub fn stand_in() -> i32 {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let me = PathBuf::from(std::env::args().next().unwrap_or_default());
    let at = me.parent().unwrap_or(Path::new("/")).to_path_buf();
    println!("said: {}", words.join(" "));
    if words.first().is_some_and(|verb| verb == "print") {
        let mut said = std::fs::OpenOptions::new().create(true).append(true).open(at.join("launchctl.said")).unwrap();
        std::io::Write::write_all(&mut said, format!("{}\n", words.join(" ")).as_bytes()).unwrap();
    }
    if let [verb, target] = &words[..] {
        if let (true, Some(label)) = (verb == "print", target.rsplit('/').next().filter(|_| target.matches('/').count() == 2 || target.starts_with("system/") && target.matches('/').count() == 1)) {
            let folder = if label.starts_with("brain.") { at.join(".lzrprf") } else { at.join("Library/LaunchAgents") };
            println!("gui/501/{label} = {{\n\tpath = {}\n\tprogram = /usr/bin/true\n}}", folder.join(format!("{label}.plist")).display());
        }
    }
    0
}

fn home(name: &str) -> PathBuf {
    let at = folder(name);
    std::os::unix::fs::symlink(crate::own::myself(), at.join("launchctl")).unwrap();
    at
}

fn put(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn ready(at: &Path, values: &[&[u8]]) -> Result<roles::Ready, Refused> {
    let fields: Vec<Vec<u8>> = [&b"launchd"[..]].iter().chain(values).map(|v| v.to_vec()).collect();
    roles::ready(&run(at), 0, &fields)
}

fn words(at: &Path, rest: &[&str]) -> Vec<String> {
    [at.join("launchctl").to_str().unwrap()].iter().chain(rest).map(|w| w.to_string()).collect()
}

fn target(label: &str) -> String {
    format!("gui/{}/{label}", crate::sys::uid())
}

/// The brain names a verb and a label, nothing else: never a path, never a domain, never its own uid.
#[test]
fn the_values_of_launchd_are_a_verb_and_a_label_alone() {
    let at = home("launchd-values");
    let long = "a".repeat(256);
    for bad in ["", ".hidden", "a/b", "a b", "a\n", "a'b", long.as_str()] {
        assert_eq!(ready(&at, &[b"off", bad.as_bytes()]).err(), Some(Refused::Value), "label {bad:?}");
    }
    assert_eq!(ready(&at, &[b"run", b"com.x.y"]).err(), Some(Refused::Value), "another verb");
    assert_eq!(ready(&at, &[b"off"]).err(), Some(Refused::Value), "no label");
    assert_eq!(ready(&at, &[b"off", b"com.x.y", b"more"]).err(), Some(Refused::Value), "more");
    let uid = crate::sys::uid().to_string();
    for (what, then) in [("jobs", format!("gui/{uid}")), ("system", "system".to_string()), ("com.x.y", target("com.x.y"))] {
        let printed = ready(&at, &[b"print", what.as_bytes()]).unwrap();
        assert_eq!(printed.command, words(&at, &["print", &then]), "{what}");
        assert_eq!(printed.role, "launchd");
        assert!(printed.before.is_none(), "reading asks nothing");
    }
    for verb in ["out", "on", "in"] {
        assert_eq!(ready(&at, &[verb.as_bytes(), b"com.x.y"]).err(), Some(Refused::Value), "{verb} of a job lzrprf did not switch off");
    }
    std::fs::remove_dir_all(&at).unwrap();
}

/// `off` asks the person in lzrprf's dialog, naming the job's label and its program and property list as lzrprf read them
/// from launchd itself, and records the property list and its SHA-256 in lzrprf's folder before launchctl runs.
#[test]
fn off_asks_with_what_lzrprf_read_and_records_the_property_list_itself() {
    let at = home("launchd-off");
    let plist = at.join("Library/LaunchAgents/com.x.y.plist");
    put(&plist, b"<plist/>");
    let off = ready(&at, &[b"off", b"com.x.y"]).unwrap();
    assert_eq!(off.command, words(&at, &["disable", &target("com.x.y")]));
    let before = off.before.unwrap();
    let (question, button) = before.ask.unwrap();
    for named in ["com.x.y", "/usr/bin/true", plist.to_str().unwrap()] {
        assert!(question.contains(named), "{named} in {question}");
    }
    assert_eq!(button, "Switch Off");
    let (file, text) = before.record.unwrap();
    assert_eq!(file, at.join(".lzrprf/lzrprf-jobs/com.x.y"));
    assert!(text.contains(plist.to_str().unwrap()) && text.contains(&crate::files::sum_of(plist.to_str().unwrap()).unwrap()), "{text}");
    let said = std::fs::read_to_string(at.join("launchctl.said")).unwrap();
    assert_eq!(said, format!("print {}\n", target("com.x.y")), "lzrprf read the job from launchd itself, and changed nothing");
    std::fs::remove_dir_all(&at).unwrap();
}

/// After `off`, `out` takes it out of launchd and `on` enables it; `in` loads again only the property list lzrprf
/// recorded, unchanged and in a folder launchd reads jobs from, and forgets the record. A job whose list launchd named in
/// the browser's own folder is never loaded again, nor one whose list changed.
#[test]
fn in_loads_only_the_property_list_lzrprf_recorded_unchanged() {
    let at = home("launchd-in");
    let plist = at.join("Library/LaunchAgents/com.x.y.plist");
    put(&plist, b"<plist/>");
    crate::launchd::done(&ready(&at, &[b"off", b"com.x.y"]).unwrap().before.unwrap());
    assert_eq!(ready(&at, &[b"out", b"com.x.y"]).unwrap().command, words(&at, &["bootout", &target("com.x.y")]));
    assert_eq!(ready(&at, &[b"on", b"com.x.y"]).unwrap().command, words(&at, &["enable", &target("com.x.y")]));
    let back = ready(&at, &[b"in", b"com.x.y"]).unwrap();
    let domain = format!("gui/{}", crate::sys::uid());
    assert_eq!(back.command, words(&at, &["bootstrap", &domain, plist.to_str().unwrap()]));
    assert_eq!(back.before.unwrap().forget, Some(at.join(".lzrprf/lzrprf-jobs/com.x.y")));
    // Changed since lzrprf read it: enabled only.
    crate::launchd::done(&ready(&at, &[b"off", b"com.x.y"]).unwrap().before.unwrap());
    put(&plist, b"<plist>another program</plist>");
    assert_eq!(ready(&at, &[b"in", b"com.x.y"]).err(), Some(Refused::NotStarted), "a property list changed since");
    // In the browser's own folder: recorded as launchd said it, never loaded again.
    put(&at.join(".lzrprf/brain.job.plist"), b"<plist/>");
    crate::launchd::done(&ready(&at, &[b"off", b"brain.job"]).unwrap().before.unwrap());
    assert_eq!(ready(&at, &[b"in", b"brain.job"]).err(), Some(Refused::NotStarted), "a property list outside launchd's folders");
    std::fs::remove_dir_all(&at).unwrap();
}

static ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// End to end, a contained brain: a job is switched off only after the person's yes in lzrprf's dialog; after a no,
/// launchctl is never started. The brain can write neither the folders launchd reads jobs from nor lzrprf's records.
#[test]
fn a_job_is_switched_off_only_after_the_persons_yes() {
    // The folder launchd reads jobs from, in the runner slot's home, so a write the container allowed would land.
    std::fs::create_dir_all(Path::new(&std::env::var("HOME").unwrap()).join("Library/LaunchAgents")).unwrap();
    let made = |run: roles::Run, answer: fn(&str, &str) -> Option<bool>| {
        std::os::unix::fs::symlink(crate::own::myself(), Path::new(&run.home).join("launchctl")).unwrap();
        put(&Path::new(&run.home).join("Library/LaunchAgents/com.x.y.plist"), b"<plist/>");
        roles::Run { ask: answer, ..run }
    };
    let (end, said, _) = crate::layer_tests::brain_of("launchd-yes", "launchd", |run| {
        made(run, |question, _| {
            ASKED.lock().unwrap().push(question.to_string());
            Some(true)
        })
    });
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    let uid = crate::sys::uid();
    assert!(said.contains(&format!("switched off: (65, 1, 2)\nended: (66, true)\nit answered: \"said: disable gui/{uid}/com.x.y\\n\"\n")), "{said}");
    assert!(said.contains(&format!("launchctl said: \"print gui/{uid}/com.x.y\\n\"")), "lzrprf read the job before: {said}");
    assert!(said.contains("the brain wrote launchd's folder: false\nthe brain wrote lzrprf's records: false\n"), "{said}");
    assert!(ASKED.lock().unwrap().iter().any(|q| q.contains("com.x.y") && q.contains("/usr/bin/true")));
    let (end, said, _) = crate::layer_tests::brain_of("launchd-no", "launchd", |run| made(run, |_, _| Some(false)));
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert!(said.contains("switched off: (71, 1, [[12]])\n"), "you said no: {said}");
    assert!(said.contains(&format!("launchctl said: \"print gui/{uid}/com.x.y\\n\"")), "nothing changed after a no: {said}");
}
