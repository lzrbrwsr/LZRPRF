// VISIBILITY: LZRPRF-OPEN-SOURCE
//! lzrprf's terminal window, run in its check mode: no window, no screen. It draws into an image in memory and says
//! what was asked: a point's colour, the line a key is said as, and every line it refused.
//! SYNC: window/terminal.js ; src/lines.rs ; src/keys.rs
use std::io::Write;

fn checked(input: &str) -> String {
    checked_in(&[input.as_bytes()])
}

/// As `checked`, with the input written in pieces, a moment apart: as lzrprf's lines may come to the window.
fn checked_in(pieces: &[&[u8]]) -> String {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/window/terminal.js");
    let mut window = std::process::Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", script, "check"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut to = window.stdin.take().unwrap();
    for piece in pieces {
        to.write_all(piece).unwrap();
        to.flush().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
    drop(to);
    let out = window.wait_with_output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_frame_is_drawn_and_only_its_two_forms_are() {
    let said = checked("F 200 100\nR0,0,200,90,204080ff\nR10,10,20,20,ff0000ff\nX0u,60,13,D,00ff00,hello\nG0,0,1,1\nR0,0,10,10,1E1E1EFF\nE\nP 15 15\nP 150 80\nP 5 5\nP 150 95\n");
    assert_eq!(said, "refused G0,0,1,1\nrefused R0,0,10,10,1E1E1EFF\ndrew 2 1\nP 15 15 ff0000ff\nP 150 80 204080ff\nP 5 5 204080ff\nP 150 95 000000ff\n");
}

#[test]
fn a_key_is_said_in_the_one_form_lzrprf_takes_and_nothing_else_is() {
    let keys = [
        ("0 0 a a", r#"["key a"]"#),
        ("131072 0 A a", r#"["key A shift"]"#),
        ("0 126 %EF%9C%80 %EF%9C%80", r#"["key ArrowUp"]"#),
        ("0 36 %0D %0D", r#"["key Enter"]"#),
        ("262144 8 %03 c", r#"["ctrl c"]"#),
        ("1048576 12 q q", "[]"),    // Command is the window's own
        // The terminal's shortcuts: the name of the action, never the key (Command c, Control t, Option o, Shift s)
        ("1048576 42 %5C %5C", r#"["action split-right"]"#),
        ("1179648 2 D d", r#"["action split-down"]"#),
        ("1179648 13 W w", r#"["action close-pane"]"#),
        ("1179648 124 %EF%9C%83 %EF%9C%83", r#"["action focus-right"]"#),
        ("1310720 123 %EF%9C%82 %EF%9C%82", r#"["action size-left"]"#),
        ("1310720 24 %3D %3D", r#"["action equalise"]"#),
        ("393216 17 %14 T", r#"["action tab-new"]"#),
        ("262144 121 %EF%9C%AD %EF%9C%AD", r#"["action tab-next"]"#),
        ("393216 116 %EF%9C%AC %EF%9C%AC", r#"["action tab-left"]"#),
        ("1048576 1 s s", r#"["action save"]"#),
        ("1572864 1 s s", "[]"),    // Command and Option: no shortcut, and Command is the window's own
        ("0 0 %C3%A4 %C3%A4", r#"["text ä"]"#),
        ("0 0 %E2%80%AE %E2%80%AE", "[]"),    // a right-to-left override is never typed
        ("0 0 a%E2%80%8Bb a", r#"["text ab"]"#),    // nor a zero-width space
        ("0 0 a%F0%9F%98%80b a", r#"["text a😀b"]"#),    // an emoji is text: both its halves are typed
    ];
    let input: String = keys.iter().map(|(key, _)| format!("K {key}\n")).collect();
    let want: String = keys.iter().map(|(_, said)| format!("K {said}\n")).collect();
    assert_eq!(checked(&input), want);
}

#[test]
fn a_long_typing_is_said_in_lines_of_at_most_1024_bytes() {
    let said = checked(&format!("K 0 0 {} a\n", "%C3%A4".repeat(600)));
    let lines: Vec<String> = serde_free(&said);
    assert_eq!(lines.iter().map(|l| l.len() - 5).collect::<Vec<_>>(), [1024, 176]);
}

/// The lines of a "K [...]" answer, without a JSON reader: each is "text " and only ä.
fn serde_free(said: &str) -> Vec<String> {
    said.trim_end().strip_prefix("K [").and_then(|s| s.strip_suffix(']')).unwrap().split(',').map(|l| l.trim_matches('"').to_string()).collect()
}

#[test]
fn a_line_or_a_character_that_comes_in_two_reads_is_read_whole() {
    let all = "F 20 10\nR0,0,20,10,ff0000ff\nX0u,9,9,@,ffffff,a\u{e4}\nE\nP 15 5\nK 0 0 %C3%A4 %C3%A4\n".as_bytes();
    let cut = all.iter().position(|&b| b == 0xc3).unwrap() + 1;    // between the two bytes of the run's ä
    assert_eq!(checked_in(&[&all[..14], &all[14..cut], &all[cut..]]), "drew 1 1\nP 15 5 ff0000ff\nK [\"text \u{e4}\"]\n");
}

/// lzrprf's copy reaches the window as one "C" line, read whole; in check mode it is said back and the clipboard is not
/// touched. A "C" line of another form is refused.
#[test]
fn a_copy_lzrprf_built_reaches_the_window_whole() {
    assert_eq!(checked("C world%0Asec\nC two words\n"), "copied \"world\\nsec\"\nrefused C two words\n");
}
