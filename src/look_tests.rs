// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The browser's look at your Mac through lzrprf (role "look"): plutil, codesign and ps with every word lzrprf's.
use crate::layer_tests::{folder, run};
use crate::roles::{self, Refused};
use std::path::{Path, PathBuf};

fn home(name: &str) -> PathBuf {
    let at = folder(name);
    std::os::unix::fs::symlink(crate::own::myself(), at.join("launchctl")).unwrap();
    std::fs::create_dir_all(at.join("Library/LaunchAgents")).unwrap();
    at
}

fn ready(at: &Path, values: &[&[u8]]) -> Result<roles::Ready, Refused> {
    let fields: Vec<Vec<u8>> = [&b"look"[..]].iter().chain(values).map(|v| v.to_vec()).collect();
    roles::ready(&run(at), 0, &fields)
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

/// ps in its fixed forms: arguments only of the person's own processes, a process by a number alone.
#[test]
fn ps_is_said_in_its_fixed_forms_and_arguments_only_of_your_own() {
    let at = home("look-ps");
    let uid = crate::sys::uid().to_string();
    for (values, then) in [
        (&[&b"procs"[..]][..], words(&["/bin/ps", "-axww", "-o", "pid=,ppid=,uid=,lstart=,comm="])),
        (&[b"usage"], words(&["/bin/ps", "-axww", "-o", "pid=,%cpu=,rss="])),
        (&[b"args"], words(&["/bin/ps", "-x", "-ww", "-U", &uid, "-o", "pid=,args="])),
        (&[b"proc", b"417"], words(&["/bin/ps", "-o", "uid=,lstart=,comm=", "-p", "417"])),
        (&[b"started", b"417"], words(&["/bin/ps", "-o", "lstart=", "-p", "417"])),
        (&[b"sample", b"417"], words(&["/bin/ps", "-o", "time=,rss=", "-p", "417"])),
    ] {
        let ready = ready(&at, values).unwrap();
        assert_eq!((ready.role, ready.command), ("look", then), "{values:?}");
    }
    // Arguments of one process: only of yours, by whether lzrprf may signal it.
    let mine = std::process::id().to_string();
    assert_eq!(ready(&at, &[b"own", mine.as_bytes()]).unwrap().command, words(&["/bin/ps", "-ww", "-o", "uid=,args=", "-p", &mine]));
    assert_eq!(ready(&at, &[b"own", b"1"]).err(), Some(Refused::Value), "launchd, the system's");
    for bad in [&[&b"proc"[..], b"0"][..], &[b"proc", b"017"], &[b"proc", b"-1"], &[b"proc", b"1 2"], &[b"proc"], &[b"args", b"417"], &[b"argsall"], &[b"procs", b"x"], &[b"proc", b"99999999999"]] {
        assert_eq!(ready(&at, bad).err(), Some(Refused::Value), "{bad:?}");
    }
    std::fs::remove_dir_all(&at).unwrap();
}

/// A property list is read by plutil from what lzrprf opened: a plain .plist with one link, in a folder named
/// Library/LaunchAgents or Library/LaunchDaemons, reached through no link. plutil is given no path.
#[test]
fn a_property_list_is_opened_by_lzrprf_and_plutil_reads_only_that() {
    let at = home("look-plist");
    let plist = at.join("Library/LaunchAgents/com.x.plist");
    std::fs::write(&plist, b"<plist/>").unwrap();
    let read = ready(&at, &[b"plist", plist.to_str().unwrap().as_bytes()]).unwrap();
    assert_eq!(read.command, words(&["/usr/bin/plutil", "-convert", "json", "-o", "-", "--", "-"]));
    assert_eq!(read.before.unwrap().input, Some(plist.clone()));
    let one = ready(&at, &[b"extract", b"Label", plist.to_str().unwrap().as_bytes()]).unwrap();
    assert_eq!(one.command, words(&["/usr/bin/plutil", "-extract", "Label", "raw", "-o", "-", "--", "-"]));
    for key in ["Program", "ProgramArguments.0"] {
        assert!(ready(&at, &[b"extract", key.as_bytes(), plist.to_str().unwrap().as_bytes()]).is_ok(), "{key}");
    }
    assert_eq!(ready(&at, &[b"extract", b"Secret", plist.to_str().unwrap().as_bytes()]).err(), Some(Refused::Value));
    // Its path: absolute, a .plist name, its folder a launchd folder reached through no link.
    std::fs::create_dir_all(at.join("Library/Preferences")).unwrap();
    std::fs::create_dir_all(at.join("Library/Preferences/y/Library")).unwrap();
    std::os::unix::fs::symlink(at.join("Library/Preferences"), at.join("Library/Preferences/y/Library/LaunchAgents")).unwrap();
    std::fs::write(at.join("Library/Preferences/secret.plist"), b"<plist/>").unwrap();
    for bad in [
        "Library/LaunchAgents/com.x.plist".to_string(),
        at.join("Library/Preferences/secret.plist").display().to_string(),
        at.join("Library/Preferences/y/Library/LaunchAgents/secret.plist").display().to_string(),
        at.join("Library/LaunchAgents/../../Library/Preferences/secret.plist").display().to_string(),
        at.join("Library/LaunchAgents/com.x.txt").display().to_string(),
        at.join("Library/LaunchAgents/.plist").display().to_string(),
    ] {
        assert_eq!(ready(&at, &[b"plist", bad.as_bytes()]).err(), Some(Refused::Value), "{bad}");
    }
    std::fs::remove_dir_all(&at).unwrap();
}

/// What lzrprf hands plutil: the file it opened without following a link, only a plain file with one link of at most 1 MiB.
#[test]
fn only_a_plain_file_with_one_link_is_opened() {
    let at = home("look-opened");
    let folder = at.join("Library/LaunchAgents");
    std::fs::write(folder.join("a.plist"), b"<plist/>").unwrap();
    std::fs::write(at.join("secret"), b"secret").unwrap();
    std::os::unix::fs::symlink(at.join("secret"), folder.join("link.plist")).unwrap();
    std::fs::hard_link(at.join("secret"), folder.join("hard.plist")).unwrap();
    std::fs::create_dir(folder.join("dir.plist")).unwrap();
    std::fs::write(folder.join("big.plist"), vec![b' '; (1 << 20) + 1]).unwrap();
    assert!(crate::look::opened(&folder.join("a.plist")).is_some());
    for bad in ["link.plist", "hard.plist", "dir.plist", "big.plist", "gone.plist"] {
        assert!(crate::look::opened(&folder.join(bad)).is_none(), "{bad}");
    }
    std::fs::remove_dir_all(&at).unwrap();
}

/// codesign of an application, a folder named .app reached through no link, or of the program launchd itself names
/// for a job; never another path. Its words are lzrprf's, with no shell.
#[test]
fn codesign_is_asked_of_an_application_or_a_jobs_program_alone() {
    let at = home("look-sign");
    let app = at.join("X.app");
    std::fs::create_dir(&app).unwrap();
    std::os::unix::fs::symlink(&app, at.join("Y.app")).unwrap();
    std::fs::write(at.join("Z.app"), b"").unwrap();
    let sign = |path: &str| words(&["/usr/bin/codesign", "-dv", "--verbose=2", "--", path]);
    assert_eq!(ready(&at, &[b"sign", b"app", app.to_str().unwrap().as_bytes()]).unwrap().command, sign(app.to_str().unwrap()));
    assert_eq!(ready(&at, &[b"sign", b"job", b"gui", b"com.x.y"]).unwrap().command, sign("/usr/bin/true"), "the program launchd printed");
    assert_eq!(ready(&at, &[b"sign", b"job", b"system", b"com.x.y"]).unwrap().command, sign("/usr/bin/true"));
    for bad in [
        &[&b"sign"[..], b"app", at.join("Y.app").to_str().unwrap().as_bytes()][..],
        &[b"sign", b"app", at.join("Z.app").to_str().unwrap().as_bytes()],
        &[b"sign", b"app", b"X.app"],
        &[b"sign", b"app", at.join("secret").to_str().unwrap().as_bytes()],
        &[b"sign", b"job", b"gui", b"a/b"],
        &[b"sign", b"job", b"user", b"com.x.y"],
        &[b"sign", b"path", b"/usr/bin/true"],
    ] {
        assert_eq!(ready(&at, bad).err(), Some(Refused::Value), "{bad:?}");
    }
    std::fs::remove_dir_all(&at).unwrap();
}

/// End to end, a contained brain: plutil's JSON of a launchd property list lzrprf opened; a list that is a link to
/// another file is never opened, and plutil never started.
#[test]
fn a_contained_brain_reads_a_job_list_through_lzrprf_and_nothing_through_a_link() {
    let (end, said, _) = crate::layer_tests::brain_of("look-brain", "look", |run| {
        let folder = Path::new(&run.home).join("Library/LaunchAgents");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("com.x.plist"), br#"<?xml version="1.0"?><plist version="1.0"><dict><key>Label</key><string>com.x</string></dict></plist>"#).unwrap();
        std::fs::write(Path::new(&run.home).join("secret.plist"), br#"<plist version="1.0"><dict><key>Secret</key><string>s3</string></dict></plist>"#).unwrap();
        std::os::unix::fs::symlink(Path::new(&run.home).join("secret.plist"), folder.join("link.plist")).unwrap();
        run
    });
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert!(said.contains("a job's list: \"{\\\"Label\\\":\\\"com.x\\\"}\"\n"), "{said}");
    assert!(said.contains("a link: \"refused [[4]]\"\n"), "{said}");
}
