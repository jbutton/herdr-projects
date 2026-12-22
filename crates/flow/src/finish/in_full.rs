//! A text for a reviewer, never cut without saying so: one that fits is given as it is; a longer one is written whole
//! to a file in the folder of its review (`in-full/`), which the brief names, saying that it must be read and that what
//! the brief shows is not everything. That folder is the board's own, outside the repo, and the reviewer writes its
//! verdict there: every program that reviews can read it, in a read-only mount too. It goes when the review's does.
use std::path::{Path, PathBuf};

/// Where they are, in the review's folder: apart from the evidence the reviewer saves beside them.
pub fn folder(dir: &Path) -> PathBuf { dir.join("in-full") }
/// The whole text in its file. None where it could not be written.
pub fn keep(dir: &Path, name: &str, text: &str) -> Option<PathBuf> {
    let file = folder(dir).join(name);
    crate::store::files::write_atomic(&file, text.as_bytes()).ok().map(|_| file)
}
/// The words that send the reviewer to the file. `what`: what the file has.
pub fn pointer(file: &Path, what: &str) -> String { format!("What is shown here is not everything. {what} is in the file {}: you must read that whole file before you judge anything.", file.display()) }
/// The text, or its first `most` characters under a line that says so and names the file with all of it. Where that
/// file cannot be written, the whole text all the same.
pub fn given(dir: &Path, name: &str, text: &str, most: usize) -> String {
    let n = text.chars().count();
    if n <= most { return text.to_string(); }
    let Some(file) = keep(dir, name, text) else { return text.to_string() };
    format!("({} Below are only the first {most} of its {n} characters.)\n{}", pointer(&file, "All of it"), crate::text::start(text, most))
}
/// The task's description, as every reviewer's brief has it: nothing for a task without one.
pub fn details(dir: &Path, description: &str) -> String {
    if description.is_empty() { String::new() } else { format!("Details:\n{}", given(dir, "description.md", description, 3000)) }
}
