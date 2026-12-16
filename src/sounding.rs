// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The sound process's command: osascript with the sound text, in the sound container, under the page container's
//! limits but for processor time. One command for both who start it: the browser's program without a layer, and the
//! layer's role "sound" (roles.rs) for a contained brain. The sound text is the browser's, not the layer's: the browser
//! holds its own copy, and the layer reads the one in the application's folder (roles.rs `sound_file`), as it runs the browser's
//! program from there, so no text of the sound comes from the brain.
//! SYNC: roles.rs

use crate::begin::SCRIPT;
use crate::contain::PAGE_ROOM;

/// DECLARED( the seconds with nothing playing after which the sound process says it is idle and lzrprf ends it; the next sound starts it again, ready in a tenth of a second)
pub const SOUND_IDLE: i64 = 30;
/// The name the sound process gives itself (the form core-<project>-<purpose>)
pub const SOUND_NAME: &str = "core-lzrbrwsr-sound";

/// The text the sound process runs: the file's text without the comment lines it opens with (a mark, a stamp).
pub fn sound_text_of(file: &str) -> &str {
    let mut text = file;
    while let Some((line, rest)) = text.split_once('\n') {
        if !line.starts_with("// VISIBILITY: ") && !line.starts_with("// CONFORMS(") {
            break;
        }
        text = rest;
    }
    text
}

/// What the sound process may reach beyond the page container: three services of the system by name and no other,
/// measured on macOS build 26B123 (2026-11-24) by playing a second of silence at no volume in this container and taking
/// away one name at a time from the fourteen the process asked for: the register of sound components and the sound server,
/// without either of which its player is not ready and does not play, and the CoreServices daemon, without which osascript
/// finds no JavaScript to run ("no such component"). The window may reach no register of sound components, and without that
/// name macOS plays no sound in a process at all, so the sound plays here, in a process of its own. It reads no file but the
/// system's own, writes none, has no network, starts no program but the one it is and no second process, and sees no
/// variable. It is handed checked samples as text, and the words play, stop and clear; it says back, for each play,
/// whether the system's player played it.
pub const SOUND_CONTAINER: &str = r#"(allow mach-lookup (global-name "com.apple.audio.AudioComponentRegistrar") (global-name "com.apple.audio.audiohald") (global-name "com.apple.CoreServices.coreservicesd"))
"#;

/// The page container's limits but for processor time: ten minutes of it, where a sound looping took a third of a second a
/// minute (measured 2026-11-24: 0.33 s, 22 MiB), so a day of music; the process is ended once nothing played for a while,
/// and the next sound starts a new one. Set by a shell that then runs the command
/// with no variable.
pub fn sound_limits() -> String {
    format!("limit() {{ ulimit -S \"$@\" && ulimit -H \"$@\"; }} && v=$(/bin/ps -o vsz= -p $$) && limit -t {SOUND_SECONDS} && limit -f 0 && limit -c 0 && {{ limit -n 256 2>/dev/null || [ \"$(ulimit -H -n)\" -le 256 ] 2>/dev/null; }} && limit -v $((v + {PAGE_ROOM})) && exec /usr/bin/env -i \"$@\"")
}

/// The command of the sound process, given osascript as it is put in the sound container
/// (`contained`): under its limits, told its name, whether it plays at no volume ("lzrprf try"), and its idle seconds.
pub fn sounding(contained: &[String], quiet: bool, text: &str) -> Vec<String> {
    let mut command: Vec<String> = ["/bin/sh", "-c"].map(String::from).to_vec();
    command.push(sound_limits());
    command.push("lzrprf".into());
    command.extend(sound_words(contained, quiet, text));
    command
}

/// The sound process's words after its limits: osascript in its container, the sound text, its name, quiet or loud and its idle
/// seconds. The layer starts these alone, as it sets the limits itself (SOUND_SECONDS for the processor).
pub fn sound_words(contained: &[String], quiet: bool, text: &str) -> Vec<String> {
    let mut command = contained.to_vec();
    command.extend(["-l", "JavaScript", "-e", text, SOUND_NAME, if quiet { "quiet" } else { "loud" }].map(String::from));
    command.push(SOUND_IDLE.to_string());
    command
}

/// The processor seconds of the sound process, as sound_limits gives them ("limit -t 600").
pub const SOUND_SECONDS: u64 = 600;

/// osascript, the program that is contained for the sound process.
pub const SOUND_PROGRAM: &str = SCRIPT;

/// The sound process's whole command: osascript in the sound container, under its limits; nothing when no container could be made.
pub fn sound_command(quiet: bool, text: &str) -> Option<Vec<String>> {
    Some(sounding(&crate::contain::contain(SOUND_CONTAINER, SOUND_PROGRAM, &[])?, quiet, text))
}
