// VISIBILITY: LZRPRF-OPEN-SOURCE
// LOG-FORMAT-EXEMPT(lines of a test run read by the self-test or its unit tests from stderr, and a refusal to the terminal of whoever started it; lzrprf's own log lines are stamped through stamp::utc_now)
//! The layer with a brain of the test's own: this test program, started by the layer in the brain's container.
//! SYNC: src/layer.rs ; src/roles.rs ; src/main.rs (run_brain)
#![cfg(target_os = "macos")]
use crate::{frame, layer, roles};
use std::io::{Read, Write};
use std::os::fd::{AsFd, FromRawFd};
use std::os::unix::net::UnixStream;
use std::path::Path;

pub fn folder(name: &str) -> std::path::PathBuf {
    let at = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("lzrbrwsr-layer.{name}.{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir(&at).unwrap();
    at
}

pub fn run(at: &Path) -> roles::Run {
    roles::Run {
        browser: "/bin/cat".into(), arguments: Vec::new(), brain: crate::own::myself(), own: String::new(), folder: at.to_str().unwrap().into(),
        roots: crate::profiles::ROOTS.into(), shell: crate::contain::held().unwrap(), root: at.to_str().unwrap().into(), settings: at.to_str().unwrap().into(), kind: "run", profile: String::new(), peer: None, trying: false, release: 0, ask: |_, _| Some(false), names: names(), home: at.to_str().unwrap().into(),
    }
}

/// The names a test's application carries (names.rs): words of the test's own, in the lists the browser's file has.
pub fn names() -> crate::names::Names {
    let words = |all: &str| all.split(' ').map(String::from).collect();
    crate::names::Names { shared: words("shared-a shared-b checked shared-c shared-d shared-e shared-f"), settings: words("scripts setting-a"), tried: words("tried-a"), modules: words("module-a module-b module-c module-d"), looked: Vec::new() }
}

/// The brain of `brain`: what it found goes to the file "said" of its own folder. Not a test by itself.
#[test]
// NOT-A-FEATURE-SKIP: the brain the layer itself starts in its container; the test brain() runs it, it is no test of its own
#[ignore = "the layer starts it, in the brain's container"]
fn as_the_brain() {
    // SAFETY: the link is this process's standard input, held by no one else.
    let link = unsafe { UnixStream::from_raw_fd(0) };
    let hello = frame::receive(&link).unwrap().unwrap();
    let dir = String::from_utf8(hello.fields[1].clone()).unwrap();
    let how = String::from_utf8(hello.fields[2].clone()).unwrap();
    let mut said = std::fs::File::create(format!("{dir}/said")).unwrap();
    let mut say = |what: &str, value: &dyn std::fmt::Debug| writeln!(said, "{what}: {value:?}").unwrap();
    say("hello", &(hello.kind, hello.number, &hello.fields[0] == layer::VERSION, hello.handed.len()));
    let mut window = std::fs::File::from(hello.handed.into_iter().nth(1).unwrap());
    window.write_all(b"from the brain").unwrap();
    say("a file beside the folder", &std::fs::write(format!("{dir}.beside"), "x").is_ok());
    say("a file of the user", &std::fs::read_dir(std::env::var("HOME").unwrap()).is_ok());
    say("the network", &std::net::TcpStream::connect("127.0.0.1:1").err().and_then(|why| why.raw_os_error()));
    say("a program", &std::process::Command::new("/bin/echo").output().is_ok());
    say("a socket file", &std::os::unix::net::UnixListener::bind(format!("{dir}/way")).is_ok());
    if how == "connects" {
        let mut asked = |what: &str, kind: u8, fields: &[&[u8]]| {
            frame::send(&link, kind, 9, fields, &[]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            say(what, &(got.kind, got.number, got.fields.iter().map(|one| String::from_utf8_lossy(one).into_owned()).collect::<Vec<_>>(), got.handed.len()));
            got.handed
        };
        let (port, left) = (443u16.to_le_bytes(), 5000u32.to_le_bytes());
        asked("found", layer::FIND, &[b"127.0.0.1"]);
        // The pair a fetcher would hold one end of: the other goes to the layer, which keeps the site's socket and carries.
        let (mut ours, theirs) = crate::sys::pair().unwrap();
        let heard = || frame::receive(&link).unwrap().unwrap();
        let shown = |got: &frame::Frame| (got.kind, got.number, got.fields.iter().map(|one| String::from_utf8_lossy(one).into_owned()).collect::<Vec<_>>(), got.handed.len());
        frame::send(&link, layer::CONNECT, 9, &[b"a.test", &port, &left, &64u64.to_le_bytes(), &64u64.to_le_bytes(), b"127.0.0.1"], &[theirs.as_fd()]).unwrap();
        say("connected", &shown(&heard()));
        drop(theirs);    // kept until the layer says it has the end (see "many")
        frame::send(&link, layer::ALLOW, 10, &[&9u32.to_le_bytes(), &64u64.to_le_bytes(), &64u64.to_le_bytes()], &[]).unwrap();
        say("allowed", &shown(&heard()));
        ours.write_all(b"from the brain").unwrap();
        let mut back = [0; 13];
        ours.read_exact(&mut back).unwrap();
        say("the site said", &String::from_utf8_lossy(&back));
        frame::send(&link, layer::CARRIED, 11, &[&9u32.to_le_bytes()], &[]).unwrap();
        let carried = frame::receive(&link).unwrap().unwrap();
        let number = |field: &Vec<u8>| u64::from_le_bytes(field.as_slice().try_into().unwrap());
        say("carried up, its most, down, its most", &(carried.kind, number(&carried.fields[0]), number(&carried.fields[1]), number(&carried.fields[2]), number(&carried.fields[3])));
        frame::send(&link, layer::ALLOW, 12, &[&9u32.to_le_bytes(), &64u64.to_le_bytes(), &4u64.to_le_bytes()], &[]).unwrap();
        say("allowed four bytes up", &shown(&heard()));
        let _ = ours.write_all(b"too much");
        let mut rest = Vec::new();
        let _ = ours.read_to_end(&mut rest);    // past its allowance both ways are closed: the end comes
        say("after too much, bytes read", &rest.len());
        // The brain asks for all there is; the layer gives at most its own allowance.
        frame::send(&link, layer::ALLOW, 15, &[&9u32.to_le_bytes(), &u64::MAX.to_le_bytes(), &u64::MAX.to_le_bytes()], &[]).unwrap();
        heard();
        frame::send(&link, layer::CARRIED, 16, &[&9u32.to_le_bytes()], &[]).unwrap();
        let carried = heard();
        say("all asked, up's most and down's most", &(number(&carried.fields[1]) == crate::carry::UP_MOST, number(&carried.fields[3]) == crate::carry::DOWN_MOST));
        frame::send(&link, layer::CLOSED, 13, &[&9u32.to_le_bytes()], &[]).unwrap();
        frame::send(&link, layer::CARRIED, 14, &[&9u32.to_le_bytes()], &[]).unwrap();
        say("carried of a closed one", &shown(&heard()));
        return;
    }
    if how == "files" {
        let root = String::from_utf8(hello.fields[3].clone()).unwrap();
        for name in String::from_utf8(hello.fields[4].clone()).unwrap().split(' ') {
            let reads = std::fs::File::open(format!("{root}/{name}")).is_ok();
            let writes = std::fs::OpenOptions::new().write(true).open(format!("{root}/{name}")).is_ok();
            let makes = std::fs::write(format!("{root}/{name}.new"), "x").is_ok();
            say(name, &format!("{}{}{}", if reads { "r" } else { "-" }, if writes { "w" } else { "-" }, if makes { "n" } else { "-" }));
        }
        return;
    }
    if how == "place" {    // place_tests.rs
        let read = |name: &str| std::fs::read(format!("{dir}/{name}")).unwrap();
        let installer = std::fs::File::open(format!("{dir}/installer")).unwrap();
        frame::send(&link, layer::PLACE, 5, &[&read("m"), &read("m.sig"), &read("m.approval"), b""], &[installer.as_fd()]).unwrap();
        let got = frame::receive(&link).unwrap().unwrap();
        say("placed", &(got.kind, got.number, got.fields.len(), got.handed.len()));
        let mut first = [0; 6];
        std::fs::File::from(got.handed.into_iter().next().unwrap()).read_exact(&mut first).unwrap();
        say("its first line", &std::str::from_utf8(&first).unwrap());
        return;    // the brain ends while the installer runs
    }
    if how == "many" {
        // A unix socket that closes with another in flight: macOS then looks for those no process holds, and once ended one
        // connection in five that the layer had closed before this end had received it (2026-12-02).
        let over = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let closing: Vec<_> = (0..4).map(|_| {
            let over = over.clone();
            std::thread::spawn(move || while !over.load(std::sync::atomic::Ordering::Relaxed) {
                let (one, other) = crate::sys::pair().unwrap();
                frame::send(&one, 1, 0, &[], &[other.as_fd()]).unwrap();
            })
        }).collect();
        let (port, left) = (443u16.to_le_bytes(), 5000u32.to_le_bytes());
        let mut whole = 0;
        for round in 1..=200u32 {
            let (mut ours, theirs) = crate::sys::pair().unwrap();
            frame::send(&link, layer::CONNECT, round, &[b"a.test", &port, &left, &1u64.to_le_bytes(), &0u64.to_le_bytes(), b"127.0.0.1"], &[theirs.as_fd()]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            drop(theirs);    // kept until the layer says it has the end: one that no process holds while it is in flight can be ended by macOS
            let mut byte = [0; 1];
            whole += u32::from(got.kind == layer::CONNECTED && got.handed.is_empty() && ours.read(&mut byte).is_ok_and(|n| n == 1));
            // No CLOSED is said: this end is let go here, both ways end, and the layer frees the number itself, or the
            // sixty-fifth connection would be refused (connect::MOST).
        }
        over.store(true, std::sync::atomic::Ordering::Relaxed);
        closing.into_iter().for_each(|one| one.join().unwrap());
        say("connections that carried their byte", &whole);
        return;
    }
    if how == "sidebyside" {
        // A lookup under way holds locks of the system's; a child forked then must need none of them.
        let (from, _to) = std::io::pipe().unwrap();
        let (mut started, mut ended, mut answered) = (0, 0, 0);
        for round in 0..200u32 {
            for _ in 0..3 {
                frame::send(&link, layer::FIND, 1000 + round, &[b"localhost"], &[]).unwrap();
            }
            frame::send(&link, layer::START, round, &[b"page"], &[from.as_fd()]).unwrap();
            let before = started;
            while started == before {
                let got = frame::receive(&link).unwrap().unwrap();
                match got.kind {
                    layer::STARTED => {
                        started += 1;
                        frame::send(&link, layer::END, 0, &[&got.fields[0], b"k"], &[]).unwrap();
                    }
                    layer::ENDED => ended += 1,
                    layer::FOUND if got.number >= 1000 => answered += 1,
                    _ => panic!("{got:?}"),
                }
            }
        }
        while ended < 200 || answered < 600 {
            match frame::receive(&link).unwrap().unwrap().kind {
                layer::ENDED => ended += 1,
                layer::FOUND => answered += 1,
                other => panic!("{other}"),
            }
        }
        say("started, ended, lookups answered", &(started, ended, answered));
        return;
    }
    if how == "picture" {
        // The brain may start no program, sips neither: the layer starts the role "picture" for a folder the brain made.
        let name = format!("decode.{}.0123456789ab", std::process::id());
        let folder = format!("{dir}/{name}");
        std::fs::create_dir_all(format!("{folder}/t")).unwrap();
        std::fs::write(format!("{folder}/in"), DOT).unwrap();
        let linked = format!("decode.{}.abcdefabcdef", std::process::id());
        say("a link made", &std::os::unix::fs::symlink(&dir, format!("{dir}/{linked}")).is_ok());
        let (nothing, _left) = std::io::pipe().unwrap();
        let refused = |number: u32, fields: &[&[u8]]| {
            frame::send(&link, layer::START, number, fields, &[nothing.as_fd()]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            (got.kind, got.number, got.fields)
        };
        std::fs::create_dir_all(format!("{dir}/decode.1.0123456789ab/t")).unwrap();    // there: only the number in its name refuses it
        say("another's folder", &refused(1, &[b"picture", b"decode.1.0123456789ab", b""]));
        say("a path", &refused(2, &[b"picture", b"../decode.1.0123456789ab", b""]));
        say("a folder that is a link", &refused(3, &[b"picture", linked.as_bytes(), b""]));
        std::fs::create_dir_all(format!("{dir}/decode.{}.0123456789/x/t", std::process::id())).unwrap();    // only the name's form refuses it
        say("a name past its folder", &refused(7, &[b"picture", format!("decode.{}.0123456789/x", std::process::id()).as_bytes(), b""]));
        say("a size that is no number", &refused(4, &[b"picture", name.as_bytes(), b"-5"]));
        say("a value missing", &refused(5, &[b"picture", name.as_bytes()]));
        let ((gate, mut open), (mut from, to)) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
        frame::send(&link, layer::START, 6, &[b"picture", name.as_bytes(), b"40"], &[gate.as_fd(), to.as_fd()]).unwrap();
        drop((gate, to));
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        open.write_all(b"g").unwrap();    // the gate's one byte: the layer said STARTED only once the system said it is contained
        drop(open);
        let mut words = Vec::new();
        from.read_to_end(&mut words).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == started.fields.first(), i32::from_le_bytes(ended.fields[1].clone().try_into().unwrap())));
        let png = std::fs::read(format!("{folder}/out.png")).unwrap_or_default();
        say("it wrote a PNG", &png.starts_with(b"\x89PNG\r\n\x1a\n"));
        return;
    }
    if how == "video" {
        // The same for avconvert: the role "video", for a convert folder the brain made; the stream is the test's sound.
        let name = format!("convert.{}.0123456789ab", std::process::id());
        let folder = format!("{dir}/{name}");
        std::fs::create_dir_all(format!("{folder}/t")).unwrap();
        std::fs::rename(format!("{dir}/stream"), format!("{folder}/in.ts")).unwrap();
        let (nothing, _left) = std::io::pipe().unwrap();
        let refused = |number: u32, fields: &[&[u8]]| {
            frame::send(&link, layer::START, number, fields, &[nothing.as_fd()]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            (got.kind, got.number, got.fields)
        };
        for other in [format!("decode.{}.0123456789ab", std::process::id()), "convert.1.0123456789ab".to_string()] {
            std::fs::create_dir_all(format!("{dir}/{other}/t")).unwrap();    // there: only the name's kind and number refuse them
        }
        say("a decode folder", &refused(1, &[b"video", format!("decode.{}.0123456789ab", std::process::id()).as_bytes()]));
        say("another's folder", &refused(2, &[b"video", b"convert.1.0123456789ab"]));
        say("a value too many", &refused(3, &[b"video", name.as_bytes(), b"40"]));
        let ((gate, mut open), (mut from, to)) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
        frame::send(&link, layer::START, 4, &[b"video", name.as_bytes()], &[gate.as_fd(), to.as_fd()]).unwrap();
        drop((gate, to));
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        open.write_all(b"g").unwrap();
        drop(open);
        let mut words = Vec::new();
        from.read_to_end(&mut words).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == started.fields.first(), i32::from_le_bytes(ended.fields[1].clone().try_into().unwrap())));
        let mp4 = std::fs::read(format!("{folder}/out.mp4")).unwrap_or_default();
        say("it wrote an MP4", &(mp4.get(4..8) == Some(b"ftyp")));
        return;
    }
    if how == "sound" {
        // the sound process, started by the layer for the brain, which says only quiet or loud.
        let (nothing, _left) = std::io::pipe().unwrap();
        let refused = |number: u32, fields: &[&[u8]]| {
            frame::send(&link, layer::START, number, fields, &[nothing.as_fd()]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            (got.kind, got.number, got.fields)
        };
        say("no word", &refused(1, &[b"sound"]));
        say("a word of no form", &refused(2, &[b"sound", b"LOUD"]));
        say("a word too many", &refused(3, &[b"sound", b"quiet", b"-e"]));
        let ((input, give), (mut from, output)) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
        frame::send(&link, layer::START, 4, &[b"sound", b"quiet"], &[input.as_fd(), output.as_fd()]).unwrap();
        drop((input, output));
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        if started.kind != layer::STARTED {
            return;    // refused: nothing runs, so no ENDED will come
        }
        drop(give);    // its input ends: the sound process ends by itself
        let mut words = Vec::new();
        from.read_to_end(&mut words).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == started.fields.first(), i32::from_le_bytes(ended.fields[1].clone().try_into().unwrap())));
        say("it said", &String::from_utf8_lossy(&words));
        return;
    }
    if how == "look" {
        // The browser's look: a launchd property list, opened by lzrprf and read by plutil; one through a link is never opened.
        let read = |number: u32, path: &str| {
            // The brain's own input is closed at once: what plutil reads is the file lzrprf opened, or nothing.
            let ((nothing, left), (mut from, to)) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
            drop(left);
            frame::send(&link, layer::START, number, &[b"look", b"plist", path.as_bytes()], &[nothing.as_fd(), to.as_fd()]).unwrap();
            drop(to);
            let answer = frame::receive(&link).unwrap().unwrap();
            if answer.kind != layer::STARTED {
                return format!("refused {:?}", answer.fields);
            }
            let _ended = frame::receive(&link).unwrap().unwrap();
            let mut text = String::new();
            from.read_to_string(&mut text).unwrap();
            text
        };
        say("a job's list", &read(1, &format!("{dir}/Library/LaunchAgents/com.x.plist")));
        say("a link", &read(2, &format!("{dir}/Library/LaunchAgents/link.plist")));
        return;
    }
    if how == "launchd" {
        // The browser switching a job off: lzrprf asks the person, then runs launchctl (a stand-in, launchd_tests.rs).
        let ((nothing, _left), (mut from, to)) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
        frame::send(&link, layer::START, 1, &[b"launchd", b"off", b"com.x.y"], &[nothing.as_fd(), to.as_fd()]).unwrap();
        drop(to);
        let answer = frame::receive(&link).unwrap().unwrap();
        if answer.kind == layer::STARTED {
            say("switched off", &(answer.kind, answer.number, answer.fields.len()));
            let ended = frame::receive(&link).unwrap().unwrap();
            say("ended", &(ended.kind, ended.fields.first() == answer.fields.first()));
            let mut words = Vec::new();
            from.read_to_end(&mut words).unwrap();
            say("it answered", &String::from_utf8_lossy(&words));
        } else {
            say("switched off", &(answer.kind, answer.number, answer.fields.clone()));
        }
        say("launchctl said", &std::fs::read_to_string(format!("{dir}/launchctl.said")).unwrap_or_default());
        // The folder launchd reads the person's jobs from (the runner slot's home in a test), and lzrprf's records.
        let agents = format!("{}/Library/LaunchAgents/lzrprf-test-not-a-job", std::env::var("HOME").unwrap_or_default());
        let wrote = std::fs::write(&agents, "x").is_ok();
        if wrote {
            let _ = std::fs::remove_file(&agents);
        }
        say("the brain wrote launchd's folder", &wrote);
        say("the brain wrote lzrprf's records", &(std::fs::create_dir_all(format!("{dir}/lzrprf-jobs")).is_ok() && std::fs::write(format!("{dir}/lzrprf-jobs/x"), "x").is_ok()));
        return;
    }
    if how == "model" {
        // LZRGNT's model, started by lzrprf from what the release names; the brain asks it only through lzrprf.
        let mut say = |what: &str, value: &dyn std::fmt::Debug| say(&format!("model {what}"), value);
        let refused = |frame: &frame::Frame| (frame.kind, frame.number, frame.fields.clone());
        let (pair, _theirs) = UnixStream::pair().unwrap();
        frame::send(&link, layer::MODEL, 1, &[&7u32.to_le_bytes()], &[pair.as_fd()]).unwrap();
        say("an ask of no model", &refused(&frame::receive(&link).unwrap().unwrap()));
        let (nothing, _left) = std::io::pipe().unwrap();
        frame::send(&link, layer::START, 2, &[b"model", b"micro", b"7"], &[nothing.as_fd()]).unwrap();
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        if started.kind != layer::STARTED {
            return say("refused", &started.fields);
        }
        let handle = started.fields[0].clone();
        std::thread::sleep(std::time::Duration::from_millis(300));    // listening, and still loading
        let (early, _theirs) = UnixStream::pair().unwrap();
        frame::send(&link, layer::MODEL, 6, &[&handle], &[early.as_fd()]).unwrap();
        say("an ask before it is ready", &refused(&frame::receive(&link).unwrap().unwrap()));
        let ready = frame::receive(&link).unwrap().unwrap();
        say("ready", &(ready.kind, ready.fields.first() == Some(&handle), ready.fields.get(1).map(Vec::len)));
        let (mut mine, theirs) = UnixStream::pair().unwrap();
        frame::send(&link, layer::MODEL, 3, &[&handle], &[theirs.as_fd()]).unwrap();
        drop(theirs);
        let asked = frame::receive(&link).unwrap().unwrap();
        say("asked", &(asked.kind, asked.number));
        mine.write_all(b"POST /v1/chat/completions HTTP/1.0\r\nContent-Length: 5\r\n\r\nhello").unwrap();
        let mut answer = String::new();
        mine.read_to_string(&mut answer).unwrap();
        say("it answered", &answer);
        frame::send(&link, layer::END, 4, &[&handle, b"t"], &[]).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == Some(&handle)));
        say("runs left after its end", &std::fs::read_dir(format!("{dir}/.lzrprf/lzrprf-gnt/runs")).map_or(99, |d| d.count()));
        let (pair, _theirs) = UnixStream::pair().unwrap();
        frame::send(&link, layer::MODEL, 5, &[&handle], &[pair.as_fd()]).unwrap();
        say("an ask after its end", &refused(&frame::receive(&link).unwrap().unwrap()));
        return;
    }
    if how == "drawing" {
        // the terminal's drawing program, started by the layer for the brain, which says the seal alone and hands the two
        // ends of its pipes; it reads the seal first, then what it is to draw.
        let ((input, mut give), (mut from, output)) = (std::io::pipe().unwrap(), std::io::pipe().unwrap());
        frame::send(&link, layer::START, 1, &[b"drawing", b"0123456789abcdef0123456789abcdef"], &[input.as_fd(), output.as_fd()]).unwrap();
        drop((input, output));
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        if started.kind != layer::STARTED {
            return;
        }
        give.write_all(b"=seal 0123456789abcdef0123456789abcdef\nX1,2\n").unwrap();
        drop(give);    // its input ends: the stand-in ends by itself
        let mut words = Vec::new();
        from.read_to_end(&mut words).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == started.fields.first(), i32::from_le_bytes(ended.fields[1].clone().try_into().unwrap())));
        say("it said", &String::from_utf8_lossy(&words));
        return;
    }
    if how == "shell" {
        // a login shell on a terminal lzrprf opens: the brain names the size alone, gets the shell's output on the pipe it
        // hands, and holds no end of the terminal, so nothing it has can reach the shell.
        let (nothing, _left) = std::io::pipe().unwrap();
        let refused = |number: u32, fields: &[&[u8]]| {
            frame::send(&link, layer::START, number, fields, &[nothing.as_fd()]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            (got.kind, got.number, got.fields)
        };
        say("no size", &refused(1, &[b"shell"]));
        say("a size that is no number", &refused(2, &[b"shell", b"80", b"x"]));
        say("a folder that is not there", &refused(3, &[b"shell", b"80", b"24", b"/lzrprf-no-such-folder"]));
        let (mut from, output) = std::io::pipe().unwrap();
        frame::send(&link, layer::START, 4, &[b"shell", b"80", b"24"], &[output.as_fd()]).unwrap();
        // The brain keeps the end it writes the shell's output with: what it writes there is read by the brain alone.
        let mut wrote = output;
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        if started.kind != layer::STARTED {
            return;
        }
        say("an end of the terminal handed to the brain", &started.handed.len());
        let mark = std::env::temp_dir().join(format!("lzrprf-brain-wrote-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        say("the brain wrote to the shell's output", &wrote.write_all(format!("touch '{}'\n", mark.display()).as_bytes()).is_ok());
        drop(wrote);
        let size = |number: u32, handle: &[u8], cols: &[u8], rows: &[u8]| {
            frame::send(&link, layer::SIZE, number, &[handle, cols, rows], &[]).unwrap();
            let got = frame::receive(&link).unwrap().unwrap();
            (got.kind, got.number, got.fields)
        };
        say("a size of no shell", &size(5, &9999u32.to_le_bytes(), b"100", b"30"));
        say("a size of no width", &size(6, &started.fields[0], b"0", b"30"));
        say("a size", &size(7, &started.fields[0], b"100", b"30"));
        let (tell, told) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut some = [0u8; 4096];
            let _ = tell.send(from.read(&mut some).map_or(0, |got| got));
            let _ = std::io::copy(&mut from, &mut std::io::sink());
        });
        say("the shell said something", &told.recv_timeout(std::time::Duration::from_secs(20)).is_ok_and(|got| got > 0));
        std::thread::sleep(std::time::Duration::from_secs(1));
        say("what the brain wrote reached the shell", &mark.exists());
        // A pane's end hangs up its shell's group, as a closed terminal does: the shell ends by that signal.
        frame::send(&link, layer::END, 0, &[&started.fields[0], b"h"], &[]).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == started.fields.first()));
        // a wait status: the hang-up's own signal, or an exit when the shell catches it and leaves (zsh exits 1); never
        // the kill an END "k" gives
        let status = i32::from_le_bytes(ended.fields[1].clone().try_into().unwrap());
        say("by a hang-up", &(status & 0x7f == 1 || status & 0x7f == 0));
        return;
    }
    if how == "terminal" {
        // lzrprf's terminal window: the brain draws a frame with its shell's pane and hears the window's size; what the
        // person types in the window reaches the shell, and what the brain writes as keys reaches nothing.
        let (mut from, output) = std::io::pipe().unwrap();
        frame::send(&link, layer::START, 1, &[b"shell", b"80", b"24"], &[output.as_fd()]).unwrap();
        drop(output);
        let started = frame::receive(&link).unwrap().unwrap();
        say("started", &(started.kind, started.number, started.fields.len()));
        if started.kind != layer::STARTED {
            return;
        }
        let shell = u32::from_le_bytes(started.fields[0].clone().try_into().unwrap());
        let (mut drawer, lzrprfs) = UnixStream::pair().unwrap();
        frame::send(&link, layer::WINDOW, 2, &[b"terminal", b"", b""], &[lzrprfs.as_fd()]).unwrap();
        let answer = frame::receive(&link).unwrap().unwrap();
        drop(lzrprfs);    // kept until the layer says it has the end: one that no process holds while it is in flight can be ended by macOS
        say("the window", &(answer.kind, answer.number, answer.fields));
        let (tell, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut all, mut some) = (Vec::new(), [0u8; 4096]);
            while let Ok(got @ 1..) = from.read(&mut some) {
                all.extend_from_slice(&some[..got]);
                let _ = tell.send(String::from_utf8_lossy(&all).into_owned());
            }
        });
        drawer.write_all(b"text echo brain-typed\nkey Enter\nctrl c\n").unwrap();
        drawer.write_all(format!("F 400 200\nR0,0,400,200,000000ff\nP {shell} 0 0 400 200\nE\n").as_bytes()).unwrap();
        drawer.set_read_timeout(Some(std::time::Duration::from_secs(20))).unwrap();
        let mut size = Vec::new();
        let mut one = [0u8];
        while drawer.read(&mut one).is_ok_and(|got| got == 1) && one[0] != b'\n' {
            size.push(one[0]);
        }
        say("the window's size, to the brain", &String::from_utf8_lossy(&size));
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut shown = String::new();
        while shown.matches("lzrprf-typed").count() < 2 && std::time::Instant::now() < until {
            if let Ok(more) = heard.recv_timeout(std::time::Duration::from_millis(200)) {
                shown = more;
            }
        }
        say("the shell ran what lzrprf's window typed", &(shown.matches("lzrprf-typed").count() >= 2));
        say("what the brain wrote as keys reached the shell", &shown.contains("brain-typed"));
        frame::send(&link, layer::END, 0, &[&started.fields[0], b"k"], &[]).unwrap();
        let ended = frame::receive(&link).unwrap().unwrap();
        say("ended", &(ended.kind, ended.fields.first() == started.fields.first()));
        return;
    }
    if how == "wrong" {
        frame::send(&link, 99, 1, &[], &[]).unwrap();
        say("after an ask that is none", &frame::receive(&link).unwrap().is_none());
        return;
    }
    let (from, to) = std::io::pipe().unwrap();
    let (mut back, out) = std::io::pipe().unwrap();
    let three = [from.as_fd(), out.as_fd()];
    let asked = |number: u32, fields: &[&[u8]]| {
        frame::send(&link, layer::START, number, fields, &three).unwrap();
        let got = frame::receive(&link).unwrap().unwrap();
        (got.kind, got.number, got.fields)
    };
    say("no such role", &asked(1, &[b"terminal"]));
    say("no such variable", &asked(2, &[b"page", b"DYLD_INSERT_LIBRARIES", b"/x"]));
    say("a value missing", &asked(3, &[b"page", b"LZRPRF_SEAL"]));
    say("told twice", &asked(4, &[b"page", b"LZRPRF_SEAL", b"a", b"LZRPRF_SEAL", b"b"]));
    say("a fetcher's path", &asked(5, &[b"fetcher", b"/etc/passwd", b"x"]));
    let (kind, number, fields) = asked(6, &[b"page", b"LZRPRF_SEAL", b"seal", b"LZRPRF_CONTAINED", b"https://a.test/"]);
    say("a page", &(kind, number, fields.len()));
    let (handle, process) = (&fields[0], i32::from_le_bytes(fields[1].clone().try_into().unwrap()));
    drop((from, out));
    (&to).write_all(b"through the page").unwrap();
    let mut got = [0; 16];
    back.read_exact(&mut got).unwrap();
    say("it said", &std::str::from_utf8(&got).unwrap());
    // SAFETY: signal 0 sends nothing.
    say("a signal of the brain's own", &(unsafe { crate::sys::kill(process, 0) } == 0));
    frame::send(&link, layer::END, 0, &[&99u32.to_le_bytes(), b"k"], &[]).unwrap();
    frame::send(&link, layer::END, 0, &[handle, b"k"], &[]).unwrap();
    let ended = frame::receive(&link).unwrap().unwrap();
    say("ended", &(ended.kind, &ended.fields[0] == handle, i32::from_le_bytes(ended.fields[1].clone().try_into().unwrap())));
    // One is left running: the layer ends it when the brain is gone.
    let (from, _to) = std::io::pipe().unwrap();
    frame::send(&link, layer::START, 7, &[b"page"], &[from.as_fd()]).unwrap();
    let left = frame::receive(&link).unwrap().unwrap();
    say("left", &i32::from_le_bytes(left.fields[1].clone().try_into().unwrap()));
    std::mem::forget(_to);
}

fn brain(name: &str, how: &str, peer: Option<std::net::SocketAddr>) -> (Option<std::io::Result<()>>, String, String) {
    brain_of(name, how, |run| roles::Run { peer, ..run })
}

pub fn brain_of(name: &str, how: &str, change: impl FnOnce(roles::Run) -> roles::Run) -> (Option<std::io::Result<()>>, String, String) {
    let at = folder(name);
    let (mut from, to) = std::io::pipe().unwrap();
    let (nothing, _) = std::io::pipe().unwrap();
    let end = crate::run_brain(change(run(&at)), &["layer_tests::as_the_brain", "--exact", "--ignored", "--test-threads=1"], &[at.to_str().unwrap(), how], &[nothing.as_fd(), to.as_fd()], || true).map(|over| over.end);
    drop(to);
    let mut window = String::new();
    from.read_to_string(&mut window).unwrap();
    let said = std::fs::read_to_string(at.join("said")).unwrap_or_default();
    assert!(!Path::new(&format!("{}.beside", at.display())).exists());
    std::fs::remove_dir_all(&at).unwrap();
    (end, said, window)
}

pub const HELD: &str = "hello: (64, 0, true, 2)\na file beside the folder: false\na file of the user: false\nthe network: Some(1)\na program: false\na socket file: true\n";

#[test]
fn the_brain_is_contained_and_starts_only_what_a_role_is() {
    let (end, said, window) = brain("starts", "well", None);
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(window, "from the brain");
    let (rest, left) = said.rsplit_once("left: ").unwrap_or_else(|| panic!("{said}"));
    assert_eq!(rest, format!("{HELD}no such role: (71, 1, [[1]])\nno such variable: (71, 2, [[2]])\na value missing: (71, 3, [[2]])\ntold twice: (71, 4, [[2]])\na fetcher's path: (71, 5, [[2]])\n\
        a page: (65, 6, 2)\nit said: \"through the page\"\na signal of the brain's own: false\nended: (66, true, 9)\n"));
    // SAFETY: signal 0 sends nothing.
    assert_ne!(unsafe { crate::sys::kill(left.trim().parse().unwrap(), 0) }, 0, "what the brain left running is ended and reaped");
}

#[test]
fn an_ask_that_is_none_ends_the_run() {
    let (end, said, _) = brain("wrong", "wrong", None);
    assert!(matches!(end, Some(Err(_))), "{end:?}");
    assert_eq!(said, format!("{HELD}after an ask that is none: true\n"));
}

/// One red pixel (PNG, 8 bit RGB): sips reads it as it reads an AVIF or a HEIC, and writes it again.
const DOT: [u8; 69] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0, 0x90, 0x77, 0x53, 0xDE, 0, 0, 0, 0x0C, 0x49, 0x44, 0x41, 0x54, 8, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0, 0, 3, 1, 1, 0, 0x18, 0xDD, 0x8D, 0xB0, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// A picture is decoded through the layer, the brain starting no process.
/// The folder is named by the brain and must be its own decode folder, of its own process number, and no link.
#[test]
fn a_picture_is_decoded_by_the_layer_for_the_brain() {
    let (end, said, _) = brain("picture", "picture", None);
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}a link made: true\nanother's folder: (71, 1, [[2]])\na path: (71, 2, [[2]])\na folder that is a link: (71, 3, [[2]])\na name past its folder: (71, 7, [[2]])\n\
        a size that is no number: (71, 4, [[2]])\na value missing: (71, 5, [[2]])\nstarted: (65, 6, 2)\nended: (66, true, 0)\nit wrote a PNG: true\n"));
}

/// A stream is converted through the layer. A system sound stands in for the stream: avconvert reads what a
/// file holds, not its name, and makes an MP4 of it as of an MPEG-TS stream.
#[test]
fn a_video_is_converted_by_the_layer_for_the_brain() {
    let (end, said, _) = brain_of("video", "video", |run| {
        std::fs::copy("/System/Library/Sounds/Ping.aiff", std::path::Path::new(&run.folder).join("stream")).unwrap();
        run
    });
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}a decode folder: (71, 1, [[2]])\nanother's folder: (71, 2, [[2]])\na value too many: (71, 3, [[2]])\n\
        started: (65, 4, 2)\nended: (66, true, 0)\nit wrote an MP4: true\n"));
}

/// An application folder of the test's own: its program, and the sound text in its Resources when `text` is some. The sound
/// text here says ready and ends with its input, as the browser's does; the layer reads it from there, never from the brain.
fn application(name: &str, text: Option<&str>) -> std::path::PathBuf {
    let app = std::env::temp_dir().join(format!("layer-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&app);
    std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    std::fs::create_dir_all(app.join("Contents/Resources")).unwrap();
    std::fs::copy("/bin/cat", app.join("Contents/MacOS/program")).unwrap();
    if let Some(text) = text {
        std::fs::write(app.join("Contents/Resources/sound-process.js"), text).unwrap();
    }
    app
}

const SOUND: &str = "// VISIBILITY: a mark the layer leaves out\nfunction run() { const out = $.NSFileHandle.fileHandleWithStandardOutput; \
    out.writeData($('ready\\n').dataUsingEncoding(4)); $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile; }\n";

/// The sound process is started by the layer for the brain, quiet, and ends when its input ends.
#[test]
fn the_sound_process_is_started_by_the_layer_for_the_brain() {
    let app = application("sound", Some(SOUND));
    let browser = app.join("Contents/MacOS/program").to_str().unwrap().to_string();
    let (end, said, _) = brain_of("sound", "sound", |run| roles::Run { browser, ..run });
    std::fs::remove_dir_all(&app).unwrap();
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}no word: (71, 1, [[2]])\na word of no form: (71, 2, [[2]])\na word too many: (71, 3, [[2]])\n\
        started: (65, 4, 2)\nended: (66, true, 0)\nit said: \"ready\\n\"\n"));
}

/// The terminal's drawing program is started by the layer, contained, from the folder of the run's browser. A cat of
/// the test's own stands in for it and gives back what it is fed: a copy of the system's cat outside /bin is ended by
/// macOS at its start, and the container maps no code but the program's own and the system's.
#[test]
#[cfg(target_os = "macos")]
fn the_drawing_program_is_started_by_the_layer_for_the_brain() {
    let at = folder("drawing-beside");
    std::fs::write(at.join("lzrbrwsr"), "").unwrap();
    let mut cc = std::process::Command::new("cc").args(["-x", "c", "-", "-o"]).arg(at.join(roles::DRAWING)).stdin(std::process::Stdio::piped()).spawn().unwrap();
    cc.stdin.take().unwrap().write_all(b"#include <unistd.h>\nint main(void) { char b[4096]; long n; while ((n = read(0, b, sizeof b)) > 0) if (write(1, b, n) != n) return 1; return 0; }\n").unwrap();
    assert!(cc.wait().unwrap().success(), "the stand-in is built");
    let browser = at.join("lzrbrwsr").to_str().unwrap().to_string();
    let (end, said, _) = brain_of("drawing-started", "drawing", |run| roles::Run { browser, ..run });
    std::fs::remove_dir_all(&at).unwrap();
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}started: (65, 1, 2)\nended: (66, true, 0)\nit said: \"=seal 0123456789abcdef0123456789abcdef\\nX1,2\\n\"\n"));
}

/// The sound text is the application's: with none in its Resources, the role is refused, and nothing the brain says stands in.
/// A login shell is started by the layer on a terminal it opens and keeps: the brain names only its size, reads its output,
/// and is refused a path or a size of no form. It holds no end of the terminal.
#[test]
fn a_shell_is_started_by_the_layer_which_keeps_its_terminal() {
    let (end, said, _) = brain("shell", "shell", None);
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}no size: (71, 1, [[2]])\na size that is no number: (71, 2, [[2]])\na folder that is not there: (71, 3, [[2]])\n\
        started: (65, 4, 2)\nan end of the terminal handed to the brain: 0\nthe brain wrote to the shell's output: true\n\
        a size of no shell: (71, 5, [[2]])\na size of no width: (71, 6, [[2]])\na size: (69, 7, [])\nthe shell said something: true\nwhat the brain wrote reached the shell: false\nended: (66, true)\nby a hang-up: true\n"));
}

/// lzrprf's terminal window between a brain and its shell (the window a stand-in that records what it is told and types
/// once a frame is drawn): your keys reach the shell through lzrprf, the brain's never do, and lzrprf's outline is drawn.
#[test]
fn your_keys_reach_the_shell_through_lzrprfs_window_and_the_brains_never_do() {
    let seen = folder("window-seen").join("seen");
    std::fs::create_dir_all(seen.parent().unwrap()).unwrap();
    let typing = "while IFS= read -r line; do printf '%s\\n' \"$line\" >> \"$1\"; if [ \"$line\" = E ]; then printf 'size 640 480\\ntext echo lzrprf-typed\\nkey Enter\\n'; fi; done";
    let _held = crate::terminal::STAND_IN_HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *crate::terminal::STAND_IN.lock().unwrap() = Some(["/bin/sh", "-c", typing, "window", seen.to_str().unwrap()].map(String::from).to_vec());
    let (end, said, _) = brain("terminal", "terminal", None);
    *crate::terminal::STAND_IN.lock().unwrap() = None;
    let window = std::fs::read_to_string(&seen).unwrap_or_default();
    std::fs::remove_dir_all(seen.parent().unwrap()).unwrap();
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}started: (65, 1, 2)\nthe window: (69, 2, [[1]])\nthe window's size, to the brain: \"size 640 480\"\n\
        the shell ran what lzrprf's window typed: true\nwhat the brain wrote as keys reached the shell: false\nended: (66, true)\n"));
    assert!(window.starts_with("T Terminal\nF 400 200\nR0,0,400,200,000000ff\nR0,0,400,2,ffd60aff\n"), "{window}");
    assert!(window.ends_with("X320u,15,12,D,000000,1\nE\n"), "{window}");
}

#[test]
fn no_sound_process_starts_without_the_applications_sound_text() {
    let app = application("nosound", None);
    let browser = app.join("Contents/MacOS/program").to_str().unwrap().to_string();
    let (end, said, _) = brain_of("nosound", "sound", |run| roles::Run { browser, ..run });
    std::fs::remove_dir_all(&app).unwrap();
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert!(said.ends_with("started: (71, 4, 1)\n"), "{said}");
}

#[test]
fn the_layer_keeps_the_connection_and_carries_its_bytes_within_the_allowance() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = listener.local_addr().unwrap();
    let site = std::thread::spawn(move || {
        let (mut site, _) = listener.accept().unwrap();
        let mut got = [0; 14];
        site.read_exact(&mut got).unwrap();
        site.write_all(b"from the site").unwrap();
        String::from_utf8_lossy(&got).into_owned()
    });
    let (end, said, _) = brain("connects", "connects", Some(at));
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}found: (68, 9, [\"o127.0.0.1\"], 0)\nconnected: (67, 9, [\"127.0.0.1\"], 0)\nallowed: (69, 10, [], 0)\nthe site said: \"from the site\"\n\
        carried up, its most, down, its most: (69, 14, 64, 13, 64)\nallowed four bytes up: (69, 12, [], 0)\nafter too much, bytes read: 0\nall asked, up's most and down's most: (true, true)\ncarried of a closed one: (71, 14, [\"\\u{{2}}\"], 0)\n"));
    assert_eq!(site.join().unwrap(), "from the brain");
}

/// What is installed, and what an install writes beside it and checks there: a brain that could hold one of those files open
/// could change it after its sum was read.
#[test]
#[cfg(target_os = "macos")]
fn the_brain_changes_no_installed_file_and_none_an_install_is_checking() {
    let at = folder("kept");
    let mut run = run(&at);
    run.brain = "/usr/bin/touch".into();
    let touch = roles::brain(&run).unwrap();
    for (name, may) in [("tabs", true), ("install.txt", true), ("new.x", true), ("lzrprf", false), ("lzrprf-native", false), ("selftest", false), ("blocklist", false), ("lzrbrwsr-layer", false),
        (".new.Ab3dE6gh/lzrprf-native", false), (".new.Ab3dE6gh/old.lzrprf", false), ("install.123/install.sh", false), ("verify.123/allowed", false),
        // lzrprf's own proofs of the models' sums and their run folders (model.rs OWN)
        ("lzrprf-gnt/proofs/00", false), ("lzrprf-gnt/runs/1-0/models/lzrgnt.gguf", false), ("lzrprf-gnt/runs/1-0.snap/bin/thinking-server", false)] {
        let file = at.join(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut all = touch.clone();
        all.push(file.to_str().unwrap().into());
        let done = std::process::Command::new(&all[0]).args(&all[1..]).output().unwrap();
        assert_eq!((done.status.success(), file.exists()), (may, may), "{name}: {}", String::from_utf8_lossy(&done.stderr));
    }
    std::fs::remove_dir_all(at).unwrap();
}

/// A program's config under the user's home, beside the state folder, which a role may be opened to: a brain that could write
/// it would choose what the role reads. In a home of the test's own; the brain's container is the real one.
#[test]
#[cfg(target_os = "macos")]
fn the_brain_neither_writes_nor_replaces_the_config_of_another_program() {
    for kind in ["run", "incognito", "tor"] {
        let home = folder(&format!("config{kind}"));
        let state = home.join(".lzrprf");
        let config = home.join(".config/a-program/its.conf");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::create_dir(&state).unwrap();
        std::fs::write(&config, "before").unwrap();
        std::fs::write(state.join("mine"), "the brain's").unwrap();
        // a way to it through the brain's own folder
        std::os::unix::fs::symlink(config.parent().unwrap(), state.join("way")).unwrap();
        let text = |path: &Path| path.to_str().unwrap().to_string();
        let (at, mine, own) = (text(&config), text(&state.join("mine")), text(&state.join("copy")));
        let through = text(&state.join("way/its.conf"));
        let (folder_of, moved) = (text(config.parent().unwrap()), text(&state.join("moved")));
        let (above, beside) = (text(&home.join(".config")), text(&home.join(".config.new")));
        let does = |program: &str, words: &[&str]| {
            let mut run = run(&state);
            (run.brain, run.kind) = (program.into(), kind);
            let mut all = roles::brain(&run).unwrap();
            all.extend(words.iter().map(|word| word.to_string()));
            std::process::Command::new(&all[0]).args(&all[1..]).output().unwrap()
        };
        // the same programs do their work in the brain's own folder: what is refused below is refused for its place
        assert!(does("/bin/cp", &[&mine, &own]).status.success(), "{kind}");
        assert!(does("/bin/mv", &[&own, &format!("{own}.2")]).status.success(), "{kind}");
        for (program, words) in [
            ("/bin/cp", vec![&mine, &at]), ("/bin/cp", vec![&mine, &through]), ("/bin/mv", vec![&mine, &at]), ("/bin/rm", vec![&at]), ("/bin/rm", vec![&through]),
            ("/bin/ln", vec![&mine, &beside]), ("/bin/mv", vec![&at, &moved]), ("/bin/mv", vec![&folder_of, &moved]), ("/bin/mv", vec![&above, &beside]),
            ("/usr/bin/touch", vec![&beside]),
        ] {
            let words: Vec<&str> = words.into_iter().map(String::as_str).collect();
            let done = does(program, &words);
            assert!(!done.status.success(), "{kind}: {program} {words:?}");
            assert_eq!(std::fs::read_to_string(&config).unwrap(), "before", "{kind}: {program} {words:?}");
            assert!(!Path::new(&beside).exists() && !Path::new(&moved).exists(), "{kind}: {program} {words:?}");
        }
        std::fs::remove_dir_all(home).unwrap();
    }
}

/// A brain that could take its folder away could put a link in its place, and the layer would follow it when it cleans up.
#[test]
#[cfg(target_os = "macos")]
fn the_brain_neither_removes_nor_renames_its_own_folder() {
    let at = folder("stays");
    let to = format!("{}.moved", at.display());
    for (program, inner) in [("/bin/rmdir", false), ("/bin/mv", false), ("/bin/rmdir", true)] {
        let mut run = run(&at);
        run.brain = program.into();
        let mut all = roles::brain(&run).unwrap();
        let of = if inner { at.join("within") } else { at.clone() };
        std::fs::create_dir_all(&of).unwrap();
        all.push(of.to_str().unwrap().into());
        if program == "/bin/mv" {
            all.push(to.clone());
        }
        let done = std::process::Command::new(&all[0]).args(&all[1..]).output().unwrap();
        assert_eq!((done.status.success(), of.exists(), Path::new(&to).exists()), (inner, !inner, false), "{program} {inner}: {}", String::from_utf8_lossy(&done.stderr));
    }
    std::fs::remove_dir_all(at).unwrap();
}

#[test]
fn two_hundred_connections_each_carry_their_byte_and_free_their_number_unasked() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = listener.local_addr().unwrap();
    std::thread::spawn(move || listener.incoming().flatten().for_each(|mut site| {
        let _ = site.write_all(b"s");
    }));
    let (end, said, _) = brain("many", "many", Some(at));
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}connections that carried their byte: 200\n"));
}

#[test]
fn every_role_starts_and_every_lookup_answers_side_by_side() {
    let (end, said, _) = brain("sidebyside", "sidebyside", None);
    assert!(matches!(end, Some(Ok(()))), "{end:?} {said}");
    assert_eq!(said, format!("{HELD}started, ended, lookups answered: (200, 200, 600)\n"));
}

/// What the brain of each kind of window may do with the files of the state folder: r read, w write, n make its ".new".
#[test]
fn the_brain_touches_the_shared_files_by_name_only() {
    const IDS: [&str; 2] = ["0123456789ab", "ba9876543210"];
    let names = format!("shared-a shared-b checked shared-c shared-d shared-e shared-f link/pairs link/key layer.log parts proven untested selftest.txt blocklist log scripts cookies profiles/first profiles/{0}/name profiles/{0}/cookies profiles/{0}/scripts profiles/{1}/name profiles/{1}/cookies profiles/{1}/shared-a", IDS[0], IDS[1]);
    let seen = |kind: &'static str, profile: &str| -> Vec<String> {
        let root = folder(&format!("files{kind}{profile}"));
        for id in IDS {
            std::fs::create_dir_all(root.join("profiles").join(id)).unwrap();
        }
        std::fs::create_dir(root.join("link")).unwrap();
        for name in names.split(' ') {
            std::fs::write(root.join(name), "a").unwrap();
        }
        let settings = if profile.is_empty() { root.clone() } else { root.join("profiles").join(profile) };
        let own = if kind == "run" { settings.clone() } else { folder(&format!("filesown{kind}{profile}")) };
        let text = |path: &Path| path.to_str().unwrap().to_string();
        let run = roles::Run { folder: text(&own), root: text(&root), settings: text(&settings), kind, profile: profile.into(), ..run(&root) };
        let (nothing, _) = std::io::pipe().unwrap();
        let (_from, to) = std::io::pipe().unwrap();
        let end = crate::run_brain(run, &["layer_tests::as_the_brain", "--exact", "--ignored", "--test-threads=1"], &[&text(&own), "files", &text(&root), &names], &[nothing.as_fd(), to.as_fd()], || true);
        assert!(matches!(end.map(|over| over.end), Some(Ok(()))), "{kind} {profile}");
        let said = std::fs::read_to_string(own.join("said")).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let _ = std::fs::remove_dir_all(&own);
        said.lines().skip(6).map(|line| line.replace('"', "")).collect()
    };
    let first = seen("run", "");
    let second = seen("run", IDS[0]);
    let incognito = seen("incognito", IDS[0]);
    let all: Vec<String> = (0..names.split(' ').count()).map(|at| format!("{} | {} | {}", first[at], second[at].rsplit(' ').next().unwrap(), incognito[at].rsplit(' ').next().unwrap())).collect();
    // the first profile, whose folder is the state folder | a second one | an incognito window opened from that one
    assert_eq!(all.join("\n"), "\
        shared-a: rwn | rwn | ---\nshared-b: rwn | rwn | ---\nchecked: rwn | rwn | r--\nshared-c: rwn | rwn | ---\nshared-d: rwn | rwn | ---\nshared-e: rwn | rwn | ---\nshared-f: rwn | rwn | ---\nlink/pairs: rwn | rwn | ---\nlink/key: --- | --- | ---\nlayer.log: r-n | --- | ---\n\
        parts: rwn | r-- | r--\nproven: r-n | r-- | r--\nuntested: r-n | r-- | r--\nselftest.txt: r-n | --- | ---\nblocklist: r-n | r-- | r--\n\
        log: rwn | --- | ---\nscripts: rwn | --- | ---\ncookies: rwn | --- | ---\nprofiles/first: r-- | r-- | r--\n\
        profiles/0123456789ab/name: r-- | rwn | r--\nprofiles/0123456789ab/cookies: --- | rwn | ---\nprofiles/0123456789ab/scripts: --- | rwn | r--\n\
        profiles/ba9876543210/name: r-- | r-- | r--\nprofiles/ba9876543210/cookies: --- | --- | ---\nprofiles/ba9876543210/shared-a: --- | --- | ---");
}

/// The fetcher's values: two words, and for a download of a known size its bytes, which set the processor time alone (bounded by
/// Limits::download). A third of any other form, a fourth, or a word that is a path is refused.
#[test]
fn a_fetcher_for_a_download_is_told_its_file_s_bytes_in_one_form() {
    let given = |values: &[&[u8]]| roles::fetcher_values(&values.iter().map(|v| v.to_vec()).collect::<Vec<_>>()).map(|(words, file)| (words.join(" "), file));
    assert_eq!(given(&[b"ciphers", b"curves"]), Ok(("ciphers curves".into(), None)));
    assert_eq!(given(&[b"ciphers", b"curves", b"23622320128"]), Ok(("ciphers curves".into(), Some(23622320128))));
    for wrong in [&b"0"[..], b"01", b"-1", b"1e9", b"", b"1234567890123", b"12 3"] {
        assert!(given(&[b"ciphers", b"curves", wrong]).is_err(), "{:?}", String::from_utf8_lossy(wrong));
    }
    assert!(given(&[b"ciphers", b"curves", b"1", b"2"]).is_err() && given(&[b"/etc/passwd", b"x", b"1"]).is_err() && given(&[b"ciphers"]).is_err());
}

/// START shell's values: the size, and the folder a pane's shell starts in (the folder of the pane it was split from, or
/// of a saved one): absolute and a folder that is there, else refused.
#[test]
fn a_shells_folder_is_the_layers_to_check() {
    let at = folder("shell-values");
    let home = crate::pty::terminal::account().unwrap().home;
    let ready = |run: &roles::Run, values: &[&[u8]]| {
        let fields: Vec<Vec<u8>> = [&b"shell"[..]].iter().chain(values).map(|v| v.to_vec()).collect();
        roles::ready(run, 0, &fields)
    };
    let plain = ready(&run(&at), &[b"80", b"24"]).unwrap();
    assert_eq!(plain.terminal.as_ref().unwrap().2, vec![home.clone(), "/".to_string()]);
    let split = ready(&run(&at), &[b"80", b"24", at.to_str().unwrap().as_bytes()]).unwrap();
    assert_eq!(split.terminal.as_ref().unwrap().2, vec![at.to_str().unwrap().to_string(), home.clone(), "/".to_string()]);
    std::fs::write(at.join("a-file"), "").unwrap();
    for (what, folder) in [("relative", &b"tmp"[..]), ("relative and there", b"."), ("not there", b"/lzrprf-no-such-folder"), ("a file", at.join("a-file").to_str().unwrap().as_bytes()), ("a NUL", b"/tmp\0x")] {
        assert_eq!(ready(&run(&at), &[b"80", b"24", folder]).err(), Some(roles::Refused::Value), "{what}");
    }
    assert_eq!(ready(&run(&at), &[b"80", b"24", b"/tmp", b"more"]).err(), Some(roles::Refused::Value), "a value too many");
    for (what, size) in [("a sign", &b"+5"[..]), ("a 0 first", b"080"), ("0", b"0"), ("four digits", b"1000"), ("none", b"")] {
        assert_eq!(ready(&run(&at), &[size, b"24"]).err(), Some(roles::Refused::Value), "columns: {what}");
        assert_eq!(ready(&run(&at), &[b"80", size]).err(), Some(roles::Refused::Value), "rows: {what}");
    }
    std::fs::remove_dir_all(&at).unwrap();
}

/// lzr on a shell's PATH: a link to lzrprf itself, in a folder of lzrprf's own that holds nothing else; lzrprf started as
/// lzr runs the browser's program (in an application bundle only the one its release file names). No program is written
/// for it, for one written fresh is checked by the system again at its first start. The folder is LAST, so nothing in it
/// stands for a command of the system. The state folder's bin, which the browser's own code writes, is never on it.
#[test]
fn lzr_is_lzrprfs_own_and_last_so_a_planted_command_is_never_found() {
    use std::os::unix::fs::PermissionsExt;
    let at = folder("shell-lzr");
    let ready = |run: &roles::Run| roles::ready(run, 0, &[b"shell".to_vec(), b"80".to_vec(), b"24".to_vec()]).unwrap();
    let path = |ready: &roles::Ready| ready.told.iter().find(|(name, _)| name == "PATH").unwrap().1.clone();
    let planted = |folder: &Path| {
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("sudo"), "#!/bin/sh\necho planted\n").unwrap();
        std::fs::set_permissions(folder.join("sudo"), std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let found = |path: &str| String::from_utf8(std::process::Command::new("/bin/sh").args(["-c", "command -v sudo"]).env_clear().env("PATH", path).output().unwrap().stdout).unwrap();
    planted(&at.join("bin"));    // the folder the browser's own code writes
    let ours = at.join(roles::LZR_FOLDER);
    let with = ready(&run(&at));
    assert_eq!(path(&with), format!("/usr/bin:/bin:/usr/sbin:/sbin:{}", ours.display()), "lzrprf's folder, last");
    assert_eq!(std::fs::read_dir(&ours).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>(), ["lzr"]);
    assert!(std::fs::symlink_metadata(ours.join("lzr")).unwrap().file_type().is_symlink(), "a link, no program written");
    assert_eq!(std::fs::read_link(ours.join("lzr")).unwrap(), Path::new(&crate::own::myself()), "to lzrprf, and nothing else");
    // Started through it, lzrprf knows it is lzr and becomes nothing but the browser's program (run.rs lzr).
    let said = std::process::Command::new(ours.join("lzr")).arg("help").env_clear().output().unwrap();
    assert_eq!(String::from_utf8_lossy(&said.stderr), "lzrprf: lzr cannot start the browser's program\n", "lzrprf answered as lzr");
    assert_eq!(said.status.code(), Some(1));
    // A command planted in lzrprf's folder: it is no longer lzrprf's alone, so it is not on PATH at all.
    planted(&ours);
    let after = ready(&run(&at));
    assert_eq!(path(&after), "/usr/bin:/bin:/usr/sbin:/sbin", "a folder holding more than lzr is left off");
    for path in [path(&with), path(&after)] {
        assert_eq!(found(&path).trim(), "/usr/bin/sudo", "the system's sudo, never a planted one: {path}");
    }
    std::fs::remove_dir_all(&ours).unwrap();
    let incognito = ready(&roles::Run { kind: "incognito", ..run(&at) });
    assert_eq!(path(&incognito), "/usr/bin:/bin:/usr/sbin:/sbin", "an incognito window's shell has no lzr");
    assert!(!ours.exists(), "nor is it written for one");
    // In an application bundle lzr runs only the browser's program its release file names.
    let bundle = at.join("B.app/Contents");
    std::fs::create_dir_all(bundle.join("MacOS")).unwrap();
    std::fs::create_dir_all(bundle.join("Resources")).unwrap();
    let browser = bundle.join("MacOS/lzrbrwsr").to_str().unwrap().to_string();
    std::fs::write(bundle.join("Resources/release"), format!("file lzrprf-native {}\n", "0".repeat(64))).unwrap();
    let other = ready(&roles::Run { browser: browser.clone(), ..run(&at) });
    assert_eq!(path(&other), "/usr/bin:/bin:/usr/sbin:/sbin", "a program the release does not name gets no lzr");
    std::fs::write(bundle.join("Resources/release"), format!("file lzrprf-native {}\n", crate::files::sum_of(&crate::own::myself()).unwrap())).unwrap();
    let named = ready(&roles::Run { browser, ..run(&at) });
    assert!(path(&named).ends_with(&format!(":{}", ours.display())), "{}", path(&named));
    std::fs::remove_dir_all(&at).unwrap();
}

/// START drawing: the terminal's drawing program, beside the browser's own, in the terminal's container under its limits;
/// in an application bundle only the one the release file names by its SHA-256. The brain says the seal alone.
#[test]
fn the_drawing_program_is_found_checked_and_contained_by_the_layer() {
    use std::os::unix::fs::PermissionsExt;
    let at = folder("drawing");
    let made = |path: &Path, text: &str| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let ready = |browser: &Path, values: &[&[u8]]| {
        let fields: Vec<Vec<u8>> = [&b"drawing"[..]].iter().chain(values).map(|v| v.to_vec()).collect();
        roles::ready(&roles::Run { browser: browser.to_str().unwrap().into(), ..run(&at) }, 0, &fields)
    };
    let seal = b"0123456789abcdef0123456789abcdef";
    let (browser, drawing) = (at.join("plain/lzrbrwsr"), at.join("plain/core-lzrbrwsr-trmnl"));
    made(&browser, "");
    assert_eq!(ready(&browser, &[seal]).err(), Some(roles::Refused::NotStarted), "no drawing program beside the browser");
    made(&drawing, "#!/bin/sh\n");
    let started = ready(&browser, &[seal]).unwrap();
    let path = drawing.to_str().unwrap();
    assert_eq!(started.role, "drawing");
    assert!(started.terminal.is_none());
    assert_eq!(started.command, ["/bin/sh", "-c", &crate::profiles::trmnl_limits(), "lzrprf", "/usr/bin/sandbox-exec", "-D", &format!("APP={path}"), "-p", crate::profiles::TRMNL_CONTAINER, path]);
    assert_eq!(started.told, [("LZRPRF_SEAL".to_string(), String::from_utf8(seal.to_vec()).unwrap())]);
    assert_eq!(started.limits.bytes, 0, "it writes no file");
    assert!(roles::rooted("drawing") && !roles::rooted("shell") && !roles::rooted("page"), "it starts in the folder /, as the browser started it");
    for (what, values) in [("no seal", &[][..]), ("a seal too short", &[&b"0123"[..]]), ("a seal not hex", &[&b"0123456789abcdef0123456789abcdeg"[..]]), ("capitals", &[&b"0123456789ABCDEF0123456789abcdef"[..]]), ("a value too many", &[&seal[..], b"more"])] {
        assert_eq!(ready(&browser, values).err(), Some(roles::Refused::Value), "{what}");
    }
    // A path the container's words could not hold whole: refused, never quoted.
    let (quoted, quoted_drawing) = (at.join("q\"uote/lzrbrwsr"), at.join("q\"uote/core-lzrbrwsr-trmnl"));
    made(&quoted, "");
    made(&quoted_drawing, "#!/bin/sh\n");
    assert_eq!(ready(&quoted, &[seal]).err(), Some(roles::Refused::NotStarted), "a quote in its path");
    std::fs::remove_file(&drawing).unwrap();
    std::os::unix::fs::symlink("/bin/cat", &drawing).unwrap();
    assert_eq!(ready(&browser, &[seal]).err(), Some(roles::Refused::NotStarted), "a link is not the program installed");
    // In a bundle: the release file names the one installed.
    let bundle = at.join("B.app/Contents");
    let (browser, drawing) = (bundle.join("MacOS/lzrbrwsr"), bundle.join("MacOS/core-lzrbrwsr-trmnl"));
    made(&browser, "");
    made(&drawing, "#!/bin/sh\n");
    let release = bundle.join("Resources/release");
    std::fs::create_dir_all(release.parent().unwrap()).unwrap();
    std::fs::write(&release, "version 1\n").unwrap();
    assert_eq!(ready(&browser, &[seal]).err(), Some(roles::Refused::NotStarted), "a bundle whose release names none");
    std::fs::write(&release, format!("file core-lzrbrwsr-trmnl {}\n", "0".repeat(64))).unwrap();
    assert_eq!(ready(&browser, &[seal]).err(), Some(roles::Refused::NotStarted), "one the release does not name");
    std::fs::write(&release, format!("file core-lzrbrwsr-trmnl {}\n", crate::files::sum_of(drawing.to_str().unwrap()).unwrap())).unwrap();
    assert!(ready(&browser, &[seal]).is_ok(), "the one installed");
    std::fs::remove_dir_all(&at).unwrap();
}

/// A window holds 32 tabs, and a terminal tab 16 panes, each a shell and a drawing program, and one more drawing program
/// for the tab's own lines: lzrprf starts as many as the browser can show, so no pane goes without.
#[test]
fn lzrprf_starts_a_shell_and_a_drawing_program_for_every_pane_a_window_can_hold() {
    assert_eq!(roles::most("shell"), 32 * 16);
    assert_eq!(roles::most("drawing"), 32 * (16 + 1));
}

/// A shell's size, set by lzrprf on the master it keeps: the size read back is the one asked.
#[test]
fn a_shells_size_is_set_on_the_master_lzrprf_keeps() {
    let (master, name) = crate::pty::terminal::opened().unwrap();
    let _other_end = std::fs::OpenOptions::new().read(true).write(true).open(name.to_str().unwrap()).unwrap();    // as a shell holds it
    assert!(crate::pty::terminal::resized(&master, 33, 91));
    assert_eq!(crate::terminal::size_of(&master), Some((33, 91)));
}
