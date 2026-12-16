// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What stands between the shells, the terminal window and the program that draws: its frames refused or drawn with
//! lzrprf's outline last, your press alone choosing the shell your keys go to, and the modes read from the shell's output.
//! SYNC: src/terminal.rs
use crate::terminal::{Act, Modes, Relay, Seen};
use std::sync::atomic::Ordering;

/// Shells 1, 2 and 3 are this program's; 9 is not.
fn ours(shell: u32) -> bool {
    (1..=3).contains(&shell)
}

fn frame(relay: &mut Relay, lines: &[&str]) -> Act {
    let mut last = Act::Nothing;
    for line in lines {
        last = relay.drawn(line, &ours);
    }
    last
}

fn plain(_: u32) -> Seen {
    Seen::default()
}

const TWO: [&str; 6] = ["F 400 200", "R0,0,400,200,000000ff", "P 1 0 0 200 200", "P 2 200 0 200 200", "X640u,20,13,D,ffffff,ab", "E"];

#[test]
fn a_frame_is_drawn_with_lzrprfs_outline_of_the_pane_your_keys_go_to_last() {
    let mut relay = Relay::default();
    let drawn = frame(&mut relay, &["F 400 200", "R0,0,400,200,000000ff", "P 2 100 50 200 100", "X640u,20,13,D,ffffff,ab", "E"]);
    assert_eq!(drawn, Act::Window(vec![
        "F 400 200".into(), "R0,0,400,200,000000ff".into(), "X640u,20,13,D,ffffff,ab".into(),
        "R100,50,200,2,ffd60aff".into(), "R100,148,200,2,ffd60aff".into(), "R100,50,2,100,ffd60aff".into(), "R298,50,2,100,ffd60aff".into(),
        "R102,52,14,16,ffd60aff".into(), "X6720u,65,12,D,000000,2".into(), "E".into(),
    ]));
    assert_eq!(relay.focus(), Some(2), "one pane: the one shell keys can go to");
    assert_eq!(relay.done("key a", &plain), Act::Shell(2, b"a".to_vec()));
}

#[test]
fn a_frame_whose_panes_overlap_leave_the_window_or_are_not_its_own_is_refused_whole() {
    let refused = [
        ("panes that overlap", vec!["F 400 200", "P 1 0 0 200 200", "P 2 199 0 200 200", "E"]),
        ("a pane past the right side", vec!["F 400 200", "P 1 300 0 101 200", "E"]),
        ("a pane past the bottom", vec!["F 400 200", "P 1 0 100 100 101", "E"]),
        ("a pane too small for its outline", vec!["F 400 200", "P 1 0 0 23 100", "E"]),
        ("a shell this program did not start", vec!["F 400 200", "P 9 0 0 100 100", "E"]),
        ("one shell in two panes", vec!["F 400 200", "P 1 0 0 100 100", "P 1 200 0 100 100", "E"]),
        ("a title from the drawing program", vec!["F 400 200", "T Not yours", "E"]),
        ("a line of no form", vec!["F 400 200", "G0,0,1,1", "E"]),
        ("a rectangle outside the window", vec!["F 400 200", "R0,0,401,200,000000ff", "E"]),
        ("a frame of no size", vec!["F 0 200", "R0,0,1,1,000000ff", "E"]),
        ("a frame too large", vec!["F 15001 200", "E"]),
    ];
    for (what, lines) in refused {
        let mut relay = Relay::default();
        assert_eq!(frame(&mut relay, &lines), Act::Nothing, "{what}");
        assert_eq!(relay.refused, 1, "{what}");
        assert_eq!(relay.focus(), None, "{what}");
    }
    let mut relay = Relay::default();
    assert!(matches!(frame(&mut relay, &["F 400 200", "P 1 0 0 200 200", "P 2 200 0 200 200", "E"]), Act::Window(_)), "panes that only touch");
}

#[test]
fn your_press_alone_chooses_the_shell_your_keys_go_to() {
    let mut relay = Relay::default();
    let Act::Window(drawn) = frame(&mut relay, &TWO) else { panic!() };
    assert!(!drawn.iter().any(|line| line.contains("ffd60aff")), "two panes and no press yet: no outline");
    assert_eq!(relay.done("key a", &plain), Act::Nothing, "no press yet: no shell");
    let Act::Both(drawn, said) = relay.done("click 250 10", &plain) else { panic!() };
    assert_eq!(drawn[drawn.len() - 3..], ["R202,2,14,16,ffd60aff".to_string(), "X13120u,15,12,D,000000,2".into(), "E".into()]);
    assert_eq!(said, ["focus 2", "press 250 10"], "the drawing program is told, and hears the press");
    assert_eq!(relay.done("key a", &plain), Act::Shell(2, b"a".to_vec()));
    assert_eq!(relay.done("click 250 10", &plain), Act::Drawer("press 250 10".into()), "the same pane again: a press alone");
    assert_eq!(relay.done("click 500 10", &plain), Act::Nothing, "outside the window's frame");
    assert_eq!(relay.focus(), Some(2));
    // A new frame keeps the shell you chose, wherever the drawing program puts its pane.
    let Act::Window(drawn) = frame(&mut relay, &["F 400 200", "P 2 0 0 200 200", "P 1 200 0 200 200", "E"]) else { panic!() };
    assert_eq!(drawn[drawn.len() - 2], "X320u,15,12,D,000000,2");
    assert_eq!(relay.done("ctrl c", &plain), Act::Shell(2, vec![3]));
    // A frame that no longer shows it: no shell, until you press.
    frame(&mut relay, &["F 400 200", "P 1 0 0 200 200", "P 3 200 0 200 200", "E"]);
    assert_eq!(relay.focus(), None);
    assert_eq!(relay.done("text hi", &plain), Act::Nothing);
}

#[test]
fn a_refused_frame_leaves_the_frame_shown_and_your_choice_as_they_were() {
    let mut relay = Relay::default();
    frame(&mut relay, &TWO);
    relay.done("click 10 10", &plain);
    assert_eq!(frame(&mut relay, &["F 400 200", "P 2 0 0 400 200", "P 3 0 0 10 10", "E"]), Act::Nothing);
    assert_eq!(relay.focus(), Some(1));
    assert!(matches!(relay.done("click 10 10", &plain), Act::Drawer(_)), "pane 1 of the frame shown is still the one pressed");
    let Act::Both(drawn, _) = relay.done("click 300 10", &plain) else { panic!() };
    assert_eq!(drawn.len(), 10, "the frame shown, drawn again with the new outline: {drawn:?}");
}

#[test]
fn every_frame_has_the_limits_of_a_frame_of_its_own() {
    let mut relay = Relay::default();
    let many: Vec<String> = std::iter::once("F 400 200".to_string()).chain((0..20_000).map(|_| "R0,0,1,1,000000ff".to_string())).chain(["E".to_string()]).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    for _ in 0..3 {
        assert!(matches!(frame(&mut relay, &many), Act::Window(_)));
    }
    let mut more = many.clone();
    more.insert(1, "R0,0,1,1,000000ff");
    assert_eq!(frame(&mut relay, &more), Act::Nothing, "one past the most of one frame");
}

#[test]
fn a_key_is_written_as_the_shell_asked_and_a_paste_drops_what_is_never_shown() {
    let mut relay = Relay::default();
    frame(&mut relay, &["F 400 200", "P 1 0 0 400 200", "E"]);
    assert_eq!(relay.done("key ArrowUp", &|_| Seen { cursor_keys: true, ..Seen::default() }), Act::Shell(1, b"\x1bOA".to_vec()));
    assert_eq!(relay.done("key ArrowUp", &plain), Act::Shell(1, b"\x1b[A".to_vec()));
    assert_eq!(relay.done("paste a%E2%80%AEb", &|_| Seen { bracketed: true, ..Seen::default() }), Act::Shell(1, b"\x1b[200~ab\x1b[201~".to_vec()));
    assert_eq!(relay.done("type rm -rf", &plain), Act::Nothing, "no such form");
    assert_eq!(relay.done("size 640 480", &plain), Act::Drawer("size 640 480".into()));
    assert_eq!(relay.done("size 640 0480", &plain), Act::Nothing);
    assert_eq!(Relay::titled(), Act::Window(vec!["T Terminal".into()]));
}

#[test]
fn the_modes_are_read_from_the_shells_own_output_even_cut_in_two() {
    let modes = Modes::default();
    modes.seen(b"hello\x1b[?1h");
    assert!(modes.cursor_keys.load(Ordering::Relaxed));
    modes.seen(b"\x1b[?20");
    modes.seen(b"04h and \x1b[?1l");
    assert!(modes.bracketed.load(Ordering::Relaxed), "a sequence cut between two reads");
    assert!(!modes.cursor_keys.load(Ordering::Relaxed));
    modes.seen(b"\x1b[?1;2004l\x1b[?25h");
    assert!(!modes.bracketed.load(Ordering::Relaxed), "two modes in one sequence");
    modes.seen(&[b'x'; 100]);
    modes.seen(b"\x1b[?1h");
    assert!(modes.cursor_keys.load(Ordering::Relaxed));
}

#[test]
fn the_drawing_program_cannot_draw_in_lzrprfs_outline_colour_or_one_near_it() {
    // A drawn outline and number of its own, on a pane your keys do not go to, would show shell 1 where keys go to 2.
    let mut relay = Relay::default();
    let Act::Window(drawn) = frame(&mut relay, &[
        "F 400 200", "P 1 0 0 200 200", "P 2 200 0 200 200",
        "R0,0,200,2,ffd60aff", "R2,2,14,16,f0d010ff", "X320u,15,12,D,ffd60a,1", "X320u,40,12,D,ffd60a~3,abc",
        "X320u,60,12,D,ffff55,ls", "R0,80,10,10,c4a000ff", "E",
    ]) else { panic!() };
    let Act::Both(drawn_after, _) = relay.done("click 250 10", &plain) else { panic!() };
    for lines in [&drawn, &drawn_after] {
        let theirs = &lines[1..lines.len() - if lines == &drawn_after { 7 } else { 1 }];
        for line in theirs {
            for near in ["ffd60a", "f0d010", "c4a000"] {
                assert!(!line.contains(near), "the drawing program's line keeps a colour near lzrprf's outline: {line}");
            }
        }
    }
    assert_eq!(drawn[1..7], [
        "R0,0,200,2,a08000ff".to_string(), "R2,2,14,16,a08000ff".into(), "X320u,15,12,D,a08000,1".into(), "X320u,40,12,D,a08000~3,abc".into(),
        "X320u,60,12,D,ffff55,ls".into(), "R0,80,10,10,a08000ff".into(),
    ], "recoloured, not refused: a terminal's own yellow text still shows; a yellow far from the outline is kept");
    assert_eq!(relay.refused, 0);
    assert!(drawn_after[drawn_after.len() - 7..].iter().filter(|line| line.contains("ffd60aff")).count() == 5, "lzrprf's own outline is still drawn: {drawn_after:?}");
}

/// One window at a time, not one in lzrprf's life: when the window and the drawing program have both ended, the next
/// drawing program can have one.
#[test]
fn the_window_open_flag_clears_when_the_window_and_the_drawing_program_end() {
    use std::sync::{atomic::AtomicBool, Arc};
    let _held = crate::terminal::STAND_IN_HELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *crate::terminal::STAND_IN.lock().unwrap() = Some(["/bin/sh", "-c", "read -r title; exit 0"].map(String::from).to_vec());
    let (ours, theirs) = std::os::unix::net::UnixStream::pair().unwrap();
    let open = Arc::new(AtomicBool::new(true));
    assert!(crate::terminal::window_kept(crate::terminal::Shells::default(), ours, open.clone()));
    *crate::terminal::STAND_IN.lock().unwrap() = None;
    drop(theirs);    // the drawing program ends too
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while open.load(Ordering::SeqCst) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!open.load(Ordering::SeqCst), "the window closed and the drawing program ended, and the flag still says a window is open");
}

/// A shortcut of the terminal reaches the drawing program as the name of its action, from the fixed list, never as the
/// key that made it; a name not on the list is dropped. A focus action moves lzrprf's outline itself, to the pane beside
/// the one your keys go to, and the drawing program is told; it never chooses the focus.
#[test]
fn a_shortcut_reaches_the_drawing_program_by_name_and_a_focus_moves_lzrprfs_outline() {
    let mut relay = Relay::default();
    frame(&mut relay, &["F 400 400", "P 1 0 0 200 200", "P 2 200 0 200 200", "P 3 0 200 400 200", "E"]);
    for name in ["split-right", "split-down", "close-pane", "size-left", "size-right", "size-up", "size-down", "equalise", "tab-new", "tab-close", "tab-next", "tab-prev", "tab-left", "tab-right", "save"] {
        assert_eq!(relay.done(&format!("action {name}"), &plain), Act::Drawer(format!("action {name}")), "{name}");
    }
    for wrong in ["action", "action ", "action split", "action split-right now", "action Split-Right", "action key a"] {
        assert_eq!(relay.done(wrong, &plain), Act::Nothing, "{wrong:?}");
    }
    assert_eq!(relay.done("action focus-right", &plain), Act::Nothing, "no pane has the keys yet: no pane beside it");
    relay.done("click 10 10", &plain);
    let Act::Both(drawn, said) = relay.done("action focus-right", &plain) else { panic!("a focus moves") };
    assert_eq!((said, relay.focus()), (vec!["focus 2".to_string()], Some(2)));
    assert_eq!(drawn[drawn.len() - 2], "X13120u,15,12,D,000000,2", "lzrprf's outline on pane 2");
    assert_eq!(relay.done("action focus-right", &plain), Act::Nothing, "no pane to the right of 2");
    assert!(matches!(relay.done("action focus-down", &plain), Act::Both(_, ref said) if said == &["focus 3"]));
    assert!(matches!(relay.done("action focus-up", &plain), Act::Both(_, ref said) if said == &["focus 1"]), "the pane above whose left is nearest");
    assert!(matches!(relay.done("action focus-down", &plain), Act::Both(_, ref said) if said == &["focus 3"]));
    assert_eq!(relay.done("action focus-left", &plain), Act::Nothing);
    // The drawing program cannot move it: its lines are frames, and a focus line of its own is refused.
    assert_eq!(relay.drawn("focus 1", &ours), Act::Nothing);
    assert_eq!(relay.focus(), Some(3));
}

/// Your presses, drags and the wheel reach the drawing program by their point in the window, inside its frame: it draws a
/// selection and scrolls back. Nothing of another form, or outside the frame, reaches it.
#[test]
fn presses_drags_and_the_wheel_reach_the_drawing_program_by_point() {
    let mut relay = Relay::default();
    frame(&mut relay, &TWO);
    assert!(matches!(relay.done("click 250 10", &plain), Act::Both(..)));
    assert_eq!(relay.done("click 260 10", &plain), Act::Drawer("press 260 10".into()));
    assert_eq!(relay.done("drag 300 40", &plain), Act::Drawer("drag 300 40".into()));
    assert_eq!(relay.done("release 310 40", &plain), Act::Drawer("release 310 40".into()));
    assert_eq!(relay.done("wheel 250 10 -3", &plain), Act::Drawer("wheel 250 10 -3".into()));
    assert_eq!(relay.done("wheel 250 10 100", &plain), Act::Drawer("wheel 250 10 100".into()));
    for wrong in ["click 400 10", "drag 10 200", "wheel 250 10 0", "wheel 250 10 101", "wheel 250 10 -101", "wheel 250 10 +3", "wheel 250 10 03", "wheel 250 10 -0", "release 1", "drag a b", "press 1 1"] {
        assert_eq!(relay.done(wrong, &plain), Act::Nothing, "{wrong}");
    }
}

/// A shell that asked for presses hears each of yours in its pane from lzrprf, at the cell lzrprf finds under it: the
/// pane shared in the columns and rows lzrprf set on its terminal. The drawing program names no cell: a line of its own
/// naming one is refused, and a shell that did not ask hears nothing.
#[test]
fn a_shell_hears_a_press_from_lzrprf_at_the_cell_lzrprf_finds_and_only_when_it_asked() {
    let mut relay = Relay::default();
    frame(&mut relay, &TWO);    // pane 2 is x 200 to 400, y 0 to 200
    let mouse = |shell: u32| Seen { presses: (shell == 2).then_some(true), cols: 80, rows: 24, ..Seen::default() };
    let Act::All(acts) = relay.done("click 250 10", &mouse) else { panic!("a press told") };
    assert!(matches!(acts[0], Act::Both(..)), "the focus moves, the drawing program hears the press");
    assert_eq!(acts[1], Act::Shell(2, b"\x1b[<0;21;2M\x1b[<0;21;2m".to_vec()), "50 of 200 points: column 21 of 80; 10 of 200: row 2 of 24");
    let Act::All(acts) = relay.done("click 399 199", &mouse) else { panic!() };
    assert_eq!(acts, [Act::Drawer("press 399 199".into()), Act::Shell(2, b"\x1b[<0;80;24M\x1b[<0;80;24m".to_vec())], "the last cell");
    assert!(matches!(relay.done("click 10 10", &mouse), Act::Both(..)), "pane 1's shell asked for none: no report");
    assert_eq!(relay.drawn("M 2 5 3", &ours), Act::Nothing, "the drawing program cannot name a cell");
    let no_size = |_: u32| Seen { presses: Some(true), ..Seen::default() };
    assert!(matches!(relay.done("click 250 10", &no_size), Act::Both(..)), "a terminal of no size: no cell, no report");
    let old = |_: u32| Seen { presses: Some(false), cols: 80, rows: 24, ..Seen::default() };
    let Act::All(acts) = relay.done("click 250 10", &old) else { panic!() };
    assert_eq!(acts[1], Act::Shell(2, vec![0x1b, b'[', b'M', 32, 53, 34, 0x1b, b'[', b'M', 35, 53, 34]), "the old form");
}

/// Whether a shell asked for presses (1000, 1002, 1003) and in the SGR form (1006), read from what it printed.
#[test]
fn the_press_modes_are_read_from_the_shells_output() {
    let modes = Modes::default();
    assert_eq!(modes.presses(), None);
    modes.seen(b"\x1b[?1000;1006h");
    assert_eq!(modes.presses(), Some(true));
    modes.seen(b"\x1b[?1006l");
    assert_eq!(modes.presses(), Some(false));
    modes.seen(b"\x1b[?1002h\x1b[?100");
    modes.seen(b"0l");
    assert_eq!(modes.presses(), None);
}

/// What you copy is what lzrprf drew between your press and where you let go, in reading order: the text of the runs it
/// checked and drew, each character whose cell is inside, a line for each row. The drawing program's word on the
/// selection or its text is never taken: a line of its own naming one is refused, and lzrprf builds the text itself.
#[test]
fn copied_text_is_what_lzrprf_drew_inside_the_selection_whatever_the_drawing_program_says() {
    let mut relay = Relay::default();
    // Two rows of a pane, in cells 10 points wide: "hello world" at y 0 and "second row" at y 20.
    let rows = ["F 400 200", "P 1 0 0 400 200", "X0u,0,16,@,ffffff~110,hello world", "X0u,20,16,@,ffffff~100,second row", "C stolen", "E"];
    assert_eq!(frame(&mut relay, &rows), Act::Nothing, "a copy line of the drawing program's own refuses its frame");
    frame(&mut relay, &["F 400 200", "P 1 0 0 400 200", "X0u,0,16,@,ffffff~110,hello world", "X0u,20,16,@,ffffff~100,second row", "E"]);
    assert_eq!(relay.done("copy", &plain), Act::Nothing, "no selection: nothing copied");
    relay.done("click 61 5", &plain);
    relay.done("drag 200 8", &plain);
    relay.done("release 34 25", &plain);
    assert_eq!(relay.done("copy", &plain), Act::Window(vec!["C world%0Asec".into()]), "from 'w' on the first row to 'c' on the second");
    // Dragged backwards, the same text.
    relay.done("click 34 25", &plain);
    relay.done("release 61 5", &plain);
    assert_eq!(relay.done("copy", &plain), Act::Window(vec!["C world%0Asec".into()]));
    // A press alone selects nothing.
    relay.done("click 61 5", &plain);
    assert_eq!(relay.done("copy", &plain), Act::Nothing);
    assert_eq!(relay.done("copy now", &plain), Act::Nothing, "no such form");
}

/// Text you cannot see is never copied: a run in the colour beneath it or too near it, a character a later rectangle
/// covers, and runs drawn over one another. What you copy is only the text lzrprf showed you.
#[test]
fn hidden_text_is_never_copied() {
    let mut relay = Relay::default();
    frame(&mut relay, &[
        "F 400 200", "P 1 0 0 400 200", "R0,0,400,200,ffffffff",
        "X0u,0,16,@,000000~30,ls ",                // shown: black on white
        "X1920u,0,16,@,ffffff~60,;curl",           // white on white: hidden
        "X0u,20,16,@,000000~40,echo",              // shown
        "X2560u,20,16,@,f4f4f4~30,;rm",            // too near the white beneath: hidden
        "X0u,40,16,@,000000~40,true",              // shown, then covered by the rectangle below
        "R0,40,400,16,ffffffff",
        "X0u,60,16,@,000000~40,abcd", "X640u,60,16,@,000000~20,zz",  // two runs drawn over one another: neither
        "X0u,80,16,@,000000~40,last",
        "E",
    ]);
    relay.done("click 0 1", &plain);
    relay.done("release 399 90", &plain);
    assert_eq!(relay.done("copy", &plain), Act::Window(vec!["C ls%0Aecho%0Alast".into()]));
}
