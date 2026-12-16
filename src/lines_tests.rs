// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What the terminal window may be told to draw: each form held, and every other refused.
//! SYNC: src/lines.rs
use crate::lines::{checked, Screen};

#[test]
fn a_rectangle_inside_the_window_is_drawn_and_one_outside_is_refused() {
    let mut screen = Screen::new(800, 600);
    assert_eq!(checked("R0,0,800,600,1e1e1eff", &mut screen).as_deref(), Some("R0,0,800,600,1e1e1eff"));
    for refused in ["R0,0,801,600,1e1e1eff", "R0,0,0,10,1e1e1eff", "R0,0,10,10,1e1e1e", "R0,0,10,10,1E1E1EFF", "R01,0,10,10,1e1e1eff", "R0,0,10,10", "R-1,0,10,10,1e1e1eff"] {
        assert_eq!(checked(refused, &mut screen), None, "{refused}");
    }
}

#[test]
fn a_run_of_text_is_drawn_and_a_character_never_shown_becomes_a_replacement() {
    let mut screen = Screen::new(800, 600);
    assert_eq!(checked("X64u,12,13,E,00ff00,user@mac", &mut screen).as_deref(), Some("X64u,12,13,E,00ff00,user@mac"));
    assert_eq!(checked("X0u,12,13,@,ffffff~40,ab", &mut screen).as_deref(), Some("X0u,12,13,@,ffffff~40,ab"));
    // a right-to-left override and a zero-width space would change what the eye reads: each is shown as U+FFFD
    assert_eq!(checked("X0u,12,13,@,ffffff,a\u{202e}b\u{200b}c", &mut screen).as_deref(), Some("X0u,12,13,@,ffffff,a\u{fffd}b\u{fffd}c"));
    assert_eq!(checked("X0u,12,13,@,ffffff,h\u{e4}", &mut screen).as_deref(), Some("X0u,12,13,@,ffffff,h\u{e4}"));
    for refused in [
        "X64,12,13,E,00ff00,a",            // x in whole points, not 1/64
        "X51200u,12,13,E,00ff00,a",        // x past the window
        "X0u,601,13,E,00ff00,a",           // y past the window
        "X0u,12,5,E,00ff00,a",             // too small
        "X0u,12,97,E,00ff00,a",            // too large
        "X0u,12,13,P,00ff00,a",            // no such looks
        "X0u,12,13,E,00FF00,a",            // a colour of another form
        "X0u,12,13,E,00ff00,",             // no text
        "X0u,12,13,E,00ff00~0,ab",         // a span of nothing
        "X0u,12,13,E,00ff00~40,a",         // a span for one character
        "X0u,12,13,E,00ff00~800,ab",       // a span past the window
    ] {
        assert_eq!(checked(refused, &mut screen), None, "{refused}");
    }
    let long = format!("X0u,12,13,E,00ff00,{}", "a".repeat(2001));
    assert_eq!(checked(&long, &mut screen), None, "a run longer than 2000 characters");
}

#[test]
fn only_a_rectangle_and_a_run_of_text_are_drawn() {
    let mut screen = Screen::new(800, 600);
    for refused in ["G0,0,10,10", "I0,0,10,10,0", "M0,0,10,10,1,1", "Q0,0,10,10,1,1,1,1,1,1,1,1", "S0,0,0,10", "V0,0,10,10,0", "K0,0,0,256,256", "J0,0,0", "", "x0u,12,13,E,00ff00,a"] {
        assert_eq!(checked(refused, &mut screen), None, "{refused:?}");
    }
}

#[test]
fn the_window_s_lines_have_limits() {
    let mut screen = Screen::new(800, 600);
    assert!((0..20_000).all(|_| checked("R0,0,1,1,000000ff", &mut screen).is_some()));
    assert_eq!(checked("R0,0,1,1,000000ff", &mut screen), None, "20000 rectangles at most");
    let mut screen = Screen::new(800, 600);
    let run = format!("X0u,12,13,E,00ff00,{}", "a".repeat(2000));
    assert!((0..500).all(|_| checked(&run, &mut screen).is_some()));
    assert_eq!(checked("X0u,12,13,E,00ff00,a", &mut screen), None, "1000000 characters at most");
}
