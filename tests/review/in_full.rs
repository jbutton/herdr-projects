//! No text is cut on its way to a reviewer without saying so (finish/in_full.rs): one that fits is in the brief as it
//! is; a longer one is whole in a file of the review's folder, which the brief names, says must be read, and says that
//! what it shows is not everything. The same for a review of work, a plan, a question's options and several attempts.
use crate::common;
use common::*;
use serde_json::json;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use sw::finish::review_brief::{review_brief, Brief};
use sw::json::*;
use sw::store::said_by::note_told;
use sw::store::settings::lookup::work;

const NOT_ALL: &str = "is not everything";
const MUST: &str = "you must read that whole file";
/// Longer than any cap, each character of three or four bytes, its last words the ones that count.
fn long(end: &str) -> String { format!("{}\n{end}", "ż→🦀é".repeat(1500)) }
fn described(w: &World, text: &str) -> Obj {
    let id = sw::actions::filing::add(&w.root, "Make f", sw::actions::filing::AddOpts { description: text.into(), ..Default::default() }).unwrap().t("id");
    task(&id)
}
fn brief(t: &Obj, said: &str) -> String { review_brief(t, &Brief { text: said, change: None, to_land: false, ch: &work(Some(t)), earlier: None, check: "" }) }
fn in_full(t: &Obj, name: &str) -> PathBuf { sw::flow::task::review_dir(t).join("in-full").join(name) }
/// The brief names the file, says it must be read and that the part shown is not all, and the file has every word.
fn whole_in(b: &str, file: &Path, text: &str) {
    assert!(b.contains(&file.display().to_string()) && b.contains(MUST) && b.contains(NOT_ALL), "{b}");
    assert!(read(file).contains(text), "{} is not whole", file.display());
}

#[test]
fn a_text_that_fits_is_in_the_brief_as_it_is_and_no_file_is_written() {
    let w = world();
    let (desc, said) = ("é".repeat(3000), "→".repeat(2000)); // exactly as many characters as fit, more bytes than that
    let t = described(&w, &desc);
    let b = brief(&t, &said);
    assert!(b.contains(&format!("\n\nDetails:\n{desc}\n\nWhat the agent says it did:\n{said}\n\n")), "{b}");
    assert!(!b.contains(NOT_ALL) && !in_full(&t, "").exists());
}

#[test]
fn a_long_description_and_a_long_summary_are_whole_in_files_the_brief_names() {
    let w = world();
    let (desc, said) = (long("Decided last: keep only A."), long("Left out: B."));
    let t = described(&w, &desc);
    let b = brief(&t, &said);
    whole_in(&b, &in_full(&t, "description.md"), &desc);
    whole_in(&b, &in_full(&t, "summary.md"), &said);
    // the start is still there, cut between two characters, and said to be the start before it is read
    let start: String = desc.chars().take(3000).collect();
    assert!(b.contains(&format!("{start} …")) && !b.contains("Decided last"), "{b}");
    assert!(b.contains("the first 3000 of its") && b.find("description.md").unwrap() < b.find(&start).unwrap(), "{b}");
}

#[test]
fn later_instructions_past_the_cap_are_all_whole_in_a_file_the_brief_names() {
    let w = world();
    // many of them: the oldest are not in the brief
    let t = described(&w, "Make f.");
    for n in 1..=13 { note_told(t.s("id"), "you", &format!("Instruction {n:02}.")); }
    let file = in_full(&t, "later-instructions.md");
    let b = brief(&t, "Did it.");
    assert!(!b.contains("Instruction 01."), "{b}");
    for n in 1..=13 { whole_in(&b, &file, &format!("Instruction {n:02}.")); }
    // one alone longer than the cap
    let t = described(&w, "Make g.");
    note_told(t.s("id"), "you", &"ż🦀".repeat(3000));
    whole_in(&brief(&t, "Did it."), &in_full(&t, "later-instructions.md"), &"ż🦀".repeat(3000));
    // few and short: no file
    let t = described(&w, "Make h.");
    note_told(t.s("id"), "you", "Keep only A.");
    let b = brief(&t, "Did it.");
    assert!(b.contains("Keep only A.") && !b.contains(NOT_ALL) && !in_full(&t, "").exists(), "{b}");
}

#[test]
fn a_plans_review_a_look_at_a_question_and_a_comparison_of_attempts_get_all_of_it_too() {
    let w = world();
    let (desc, said) = (long("Decided last: keep only A."), long("I lean to (b)."));
    let mut t = described(&w, &desc);
    let dir = w.base.join("look");
    whole_in(&sw::plan::review::plan_brief(&t, &dir), &dir.join("in-full/description.md"), &desc);
    std::fs::remove_dir_all(&dir).unwrap();
    t.put("ask", json!({ "msg": "Which? (a) one (b) two", "options": [], "said": said }));
    let b = sw::ask::brief::brief(&t, &dir);
    whole_in(&b, &dir.join("in-full/description.md"), &desc);
    whole_in(&b, &dir.join("in-full/last-message.md"), said.trim());
    let a = obj(json!({ "letter": "A", "agent": "claude", "id": "proj/1a", "summary": said }));
    let b = sw::attempts::compare::compare_brief(&t, &[a], false);
    let dir = sw::attempts::compare::compare_dir(&t).join("in-full");
    whole_in(&b, &dir.join("description.md"), &desc);
    whole_in(&b, &dir.join("attempt-A.md"), &said);
}

#[test]
fn where_the_file_cannot_be_written_the_whole_text_is_in_the_brief() {
    let w = world();
    let desc = long("Decided last: keep only A.");
    let t = described(&w, &desc);
    let not_a_folder = w.base.join("a-file");
    std::fs::write(&not_a_folder, "").unwrap();
    for n in 1..=13 { note_told(t.s("id"), "you", &format!("Instruction {n:02}.")); }
    let b = sw::plan::review::plan_brief(&t, &not_a_folder);
    assert!(b.contains(&desc) && b.contains("Instruction 01.") && !b.contains(NOT_ALL), "{b}");
}

#[test]
fn the_reviewer_finds_the_file_while_it_reviews_and_it_goes_with_the_review_whichever_program_reviews() {
    let w = world_with(Opts { repo: true, settings: json!({ "merge.pr": false }), ..Default::default() });
    for kind in ["codex", "claude", "pi"] {
        w.script(json!({ "worker": [{ "files": { "f.txt": format!("{kind}\n") }, "commit": kind, "note": "Did it." }], "reviewer": [{ "verdict": { "meets": true, "findings": [], "text": "Fine." } }] }));
        let desc = long("Decided last: keep only A.");
        let id = described(&w, &desc).t("id");
        let (file, seen) = (in_full(&task(&id), "description.md"), Rc::new(RefCell::new(String::new())));
        let (f, s) = (file.clone(), seen.clone());
        w.during("tab create", move || { *s.borrow_mut() = std::fs::read_to_string(&f).unwrap_or_default(); });
        delegate_with(&id, json!({ "reviewer.agent": kind }));
        let t = settle(&id);
        assert_eq!((t.s("stage"), t.at("review").s("by")), ("approval", kind), "{}", t.at("failure"));
        assert_eq!(*seen.borrow(), desc, "{kind}");
        assert!(!file.starts_with(t.s("worktree")), "outside what a read-only mount guards, and never in the repo");
        assert!(!file.exists() && !sw::store::files::artifacts_dir(&id).join("in-full").exists(), "gone with the review");
    }
}

#[test]
fn a_findings_words_cut_for_the_next_round_say_so() {
    let f = &sw::gate::read_findings(&json!([{ "id": "F1", "subject": "é".repeat(500), "where": "src/a.rs" }]))[0];
    assert_eq!((f.s("subject"), f.s("where"), f.s("id")), (format!("{} …", "é".repeat(400)).as_str(), "src/a.rs", "F1"));
}
