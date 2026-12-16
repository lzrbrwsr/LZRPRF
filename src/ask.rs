// VISIBILITY: LZRPRF-OPEN-SOURCE
//! A question to the user in the layer's own words, before something no container can keep in: a yes drawn by the closed
//! program's window proves nothing. The dialog is the system's, shown by osascript in the window's container. What is not
//! the one button's own answer is a no: a dialog that could not be shown, was closed, or waited five minutes.
//! SYNC: README.md (ASK)
use crate::{profiles, started};
use std::sync::Mutex;

const SECONDS: u32 = 300;

/// The words of the dialog, as AppleScript. The texts are the layer's; what stands in them is numbers and plain names.
pub fn script(says: &str, button: &str) -> String {
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    format!("display dialog {} with title \"LZRBRWSR\" buttons {{\"No\", {}}} default button \"No\" with icon caution giving up after {SECONDS}", quoted(says), quoted(button))
}

pub fn pressed(said: &[u8], button: &str) -> bool {
    said == format!("button returned:{button}, gave up:false\n").as_bytes()
}

static ONE: Mutex<()> = Mutex::new(());

/// The longest an answer takes; the brain's own limit on such an ask must be longer.
pub const MOST: f64 = SECONDS as f64 + 10.0;

/// None when a question is open already: it is refused at once, not queued. Not shown on a screen in any test.
pub fn yes(says: &str, button: &str) -> Option<bool> {
    let _alone = match ONE.try_lock() {
        Ok(alone) => alone,
        Err(std::sync::TryLockError::Poisoned(alone)) => alone.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return None,
    };
    Some(asked(says, button))
}

fn asked(says: &str, button: &str) -> bool {
    let Ok(home) = std::env::var("HOME") else { return false };
    if home.contains(['"', '\\', '\n']) {
        return false;
    }
    let (home, script) = (format!("HOME={home}"), script(says, button));
    let command = ["/usr/bin/sandbox-exec", "-D", &home, "-p", profiles::WINDOW_CONTAINER, "/usr/bin/osascript", "-e", &script];
    let (said, well) = started::said(MOST, &started::Run::free(&command));
    well && pressed(&said, button)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_question_is_refused_at_once() {
        let _open = ONE.lock().unwrap();
        assert_eq!(yes("a", "b"), None);
    }

    #[test]
    fn a_question_is_one_text_and_only_its_button_is_a_yes() {
        assert!(script("a \"b\" \\ c", "Install").starts_with("display dialog \"a \\\"b\\\" \\\\ c\" with title"));
        assert!(pressed(b"button returned:Install, gave up:false\n", "Install"));
        for no in [&b""[..], b"button returned:No, gave up:false\n", b"button returned:, gave up:true\n", b"button returned:Install, gave up:true\n"] {
            assert!(!pressed(no, "Install"));
        }
    }
}
