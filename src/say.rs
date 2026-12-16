// VISIBILITY: LZRPRF-OPEN-SOURCE
//! The log lines. The standard library's eprintln! panics when its line cannot be written, and a panic ends
//! the program: a closed terminal, or a reader of the log that ended, would end the layer. This one drops the line.

macro_rules! eprintln {
    ($($words:tt)*) => {
        drop(std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("{}\n", format_args!($($words)*))))
    };
}
