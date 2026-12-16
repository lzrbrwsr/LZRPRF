// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What reaches a shell from you, byte for byte: each key form, a paste that tries to act as a key, and a press.
//! SYNC: src/keys.rs
use crate::keys::{key_bytes, pasted, reported};

#[test]
fn a_key_line_becomes_exactly_the_bytes_a_terminal_sends() {
    let cases: [(&[u8], bool, Option<&[u8]>); 12] = [
        (b"key a", false, Some(b"a")),
        (b"key Enter\n", false, Some(b"\r")),
        (b"key Tab shift", false, Some(b"\x1b[Z")),
        (b"key ArrowUp", false, Some(b"\x1b[A")),
        (b"key ArrowUp", true, Some(b"\x1bOA")),
        (b"key Delete", false, Some(b"\x1b[3~")),
        (b"ctrl c", false, Some(b"\x03")),
        (b"ctrl 1", false, None),
        (b"text h\xc3\xa4", false, Some(b"text h\xc3\xa4".split_at(5).1)),
        (b"text \x1b[2J", false, None),    // a control character is no text
        (b"text \xed\xa0\x80", false, None),    // a surrogate is never typed
        (b"key Unknown", false, None),
    ];
    for (line, ckm, want) in cases {
        assert_eq!(key_bytes(line, ckm).as_deref(), want, "{:?}", String::from_utf8_lossy(line));
    }
}

#[test]
fn a_paste_is_text_alone_and_cannot_end_its_own_brackets() {
    assert_eq!(pasted(b"ls%0D%0Apwd%0A", 100, false).as_deref(), Some(&b"ls\rpwd\r"[..]));
    // ESC ends a bracketed paste: it is taken out, so the pasted "[201~rm" stays text inside the brackets
    assert_eq!(pasted(b"a%1B%5B201~rm", 100, true).as_deref(), Some(&b"\x1b[200~a[201~rm\x1b[201~"[..]));
    assert_eq!(pasted(b"a%09b", 100, false).as_deref(), Some(&b"a\tb"[..]));
    // a right-to-left override and a zero-width space would change what the eye reads in the shell: both go
    assert_eq!(pasted(b"a%E2%80%AEb%E2%80%8Bc", 100, false).as_deref(), Some(&b"abc"[..]));
    assert_eq!(pasted(b"%ED%A0%80", 100, false), None, "a surrogate is never shown, so nothing is left");
    assert_eq!(pasted(b"%1B%07", 100, false), None, "nothing is left");
    assert_eq!(pasted(b"a b", 100, false), None, "a space is no form encodeURIComponent writes");
    assert_eq!(pasted(b"abcd", 3, false), None, "longer than the most");
}

#[test]
fn a_press_is_told_in_the_form_the_shell_asked_for() {
    assert_eq!(reported(3, 4, true).as_deref(), Some(&b"\x1b[<0;3;4M\x1b[<0;3;4m"[..]));
    assert_eq!(reported(3, 4, false).as_deref(), Some(&[0x1b, b'[', b'M', 32, 35, 36, 0x1b, b'[', b'M', 35, 35, 36][..]));
    assert_eq!(reported(224, 4, false), None);
    assert_eq!(reported(224, 4, true).as_deref(), Some(&b"\x1b[<0;224;4M\x1b[<0;224;4m"[..]));
}
