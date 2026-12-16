// VISIBILITY: LZRPRF-OPEN-SOURCE
//! What is said of an error of our own, a panic: its kind and its place, and never its words. The language puts into them what
//! it was cutting ("byte index 5 is not a char boundary ... of `...`", up to 256 bytes) or the value an Err held, and that can
//! be a page's text, a form's or an address, also of an incognito window. The log, the strip, the window and the error output
//! are given this and nothing else.
//! SYNC: main.rs

use std::panic::PanicHookInfo;

/// How the language's own words begin, and what is said for them. None of the second is taken from the first.
const KINDS: [(&str, &str); 17] = [
    ("byte index", "a cut inside a character or past the end"),
    ("start byte index", "a cut inside a character or past the end"),
    ("end byte index", "a cut inside a character or past the end"),
    ("begin <=", "a cut that ends before it begins"),
    ("slice index starts", "a cut that ends before it begins"),
    ("range start index", "a cut past the end"),
    ("range end index", "a cut past the end"),
    ("index out of bounds", "an index past the end"),
    ("called `Option::", "a value that was not there"),
    ("called `Result::", "an error taken for a value"),
    ("attempt to", "a sum that can't be made"),
    ("already", "a thing lent twice"),
    ("RefCell already", "a thing lent twice"),
    ("capacity overflow", "more memory than there can be"),
    ("internal error: entered unreachable", "a place that was never to be reached"),
    ("assertion", "a thing that had to be so and was not"),
    ("failed to spawn thread", "a thread that could not be started"),
];

/// The kind of a panic by what it carries. It takes no memory and no lock.
pub fn kind(payload: &(dyn std::any::Any + Send)) -> &'static str {
    let words = payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&str>().copied()).unwrap_or("");
    if cfg!(test) && words.starts_with("planted") {
        return "planted";    // a test's own; not in a program that is built
    }
    KINDS.iter().find(|(begins, _)| words.starts_with(begins)).map_or("a panic", |(_, kind)| kind)
}

/// The name of the file without its folders, and the line.
pub fn place<'a>(panic: &'a PanicHookInfo) -> (&'a str, u32) {
    panic.location().map_or(("a file not known", 0), |at| (at.file().rsplit('/').next().unwrap_or(""), at.line()))
}

/// What an error of our own ends the process with: no handler, no unwinding, no report of the system's with a page's bytes in it.
pub const ENDED: std::ffi::c_int = 134;

/// The first thing every hook does: a copy made by fork (its number is not the one the program began with) is ended at once, with
/// one line that is a constant. Nothing of the error is looked at there. The language may have made the words of a formatted
/// error before any hook is called; macOS's fork gives the copy an allocator that nobody holds.
pub fn copy_ended(began: u32) {
    const LINE: &[u8] = b"a copy of this process ended by an error of its own\n";
    unsafe extern "C" {
        fn write(fd: std::ffi::c_int, from: *const u8, count: usize) -> isize;
        fn _exit(code: std::ffi::c_int) -> !;
    }
    if std::process::id() != began {
        // SAFETY: a constant and its own length; then this process is over.
        unsafe {
            write(2, LINE.as_ptr(), LINE.len());
            _exit(ENDED);
        }
    }
}

/// One line on the error output, by one write from a room of its own: a copy made by fork can say it too, where a lock or
/// memory another thread was taking would be waited for for ever.
pub fn said(panic: &PanicHookInfo) {
    use std::io::Write;
    unsafe extern "C" {
        fn write(fd: std::ffi::c_int, from: *const u8, count: usize) -> isize;
    }
    let mut room = [0u8; 300];
    let (file, line) = place(panic);
    let mut rest = &mut room[..];
    let _ = writeln!(rest, "an error of our own: {} in {file} line {line}", kind(panic.payload()));
    let left = rest.len();
    // SAFETY: the bytes written above, all inside `room`; a closed error output says no, and nothing is done about it.
    unsafe { write(2, room.as_ptr(), room.len() - left) };
}
