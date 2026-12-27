//! Copies of a program that a test then starts, made so that they can be started at once.
use std::path::Path;

/// Copies the program `from` to `to`. `cp` writes it, not this process: while this process held the copy open to write
/// it, a program another test started at that moment would take that open file along, and until it let go Linux would
/// refuse to run the copy ("Text file busy").
pub fn copy_program(from: impl AsRef<Path>, to: &Path) {
    let done = std::process::Command::new("cp").arg(from.as_ref()).arg(to).status().unwrap();
    assert!(done.success(), "cp {} {}: {done}", from.as_ref().display(), to.display());
}
