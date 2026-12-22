//! A later review reads only what came after the last one (finish/review_since.rs), whether or not somebody replied in
//! between: what its brief names, which new findings count, a merge of main in between, and what still gets a full one.
use crate::common;
use common::*;
use serde_json::{json, Value};
use std::path::Path;
use sw::gate as g;
use sw::json::*;

const FULL: &str = "The change is everything on this branch since it started";
fn finding(severity: &str, subject: &str, extra: Value) -> Value { let mut f = json!({ "severity": severity, "subject": subject, "where": "f.txt", "proof": "ran it" }); for (k, v) in extra.as_object().cloned().unwrap_or_default() { f[k] = v; } f }
fn verdict(findings: Vec<Value>) -> Value { json!({ "verdict": { "meets": true, "text": "Looked at it.", "findings": findings } }) }
fn settled(id: &str) -> Obj { let mut t = settle(id); for _ in 0..3 { if t.s("stage") != "approval" { t = settle(id); } } assert_eq!(t.s("stage"), "approval", "{}", t.at("failure")); t }
/// The agent is told something (every count of rounds starts over) and does `work`; the reviewers after it say `says`.
fn told(w: &World, id: &str, work: Vec<Value>, says: Vec<Value>) -> Obj {
    w.script(json!({ "worker": work, "reviewer": says }));
    sw::actions::talk::tell(id, "One more thing.", false).unwrap();
    settled(id)
}
/// A task whose first review passed with one minor finding, and the commit it read.
fn passed(w: &World) -> (String, String) {
    w.script(json!({ "worker": [step(1)], "reviewer": [verdict(vec![finding("minor", "A name is unclear", json!({}))])] }));
    let id = w.add("Make f");
    delegate(&id);
    let t = settled(&id);
    (id, t.t("reviewedHead"))
}
fn last(w: &World) -> String { briefs(w).last().cloned().unwrap() }
fn is_full(brief: &str) -> bool { brief.contains(FULL) && !brief.contains("This is a later round") }
/// What the command the brief names shows, run in the task's worktree as the reviewer would.
fn shown(brief: &str, t: &Obj) -> String {
    let cmd = regex::Regex::new(r"`git ((?:diff|log) [^`]*)`").unwrap().captures(brief).unwrap_or_else(|| panic!("no command in {brief}"))[1].to_string();
    git(Path::new(t.s("worktree")), &cmd.split(' ').collect::<Vec<_>>())
}

#[test]
fn after_a_pass_and_a_reply_the_brief_names_only_the_new_range_and_the_earlier_findings() {
    let w = world();
    let (id, first) = passed(&w);
    assert!(is_full(&briefs(&w)[0]), "{}", briefs(&w)[0]);
    let small = json!({ "files": { "g.txt": "new\n" }, "commit": "g", "note": "Added g." });
    let t = told(&w, &id, vec![small], vec![verdict(vec![])]);
    let (b, head) = (last(&w), t.t("reviewedHead"));
    assert_eq!(briefs(&w).len(), 2);
    assert!(b.contains(&format!("`git diff {first}..{head}`")), "{b}");
    assert!(!b.contains(FULL) && !b.contains("...HEAD"), "the whole branch is not named: {b}");
    assert!(b.contains("This is a later round") && b.contains("- F1 [minor] A name is unclear (f.txt)"), "{b}");
    let s = shown(&b, &t);
    assert!(s.contains("+new") && !s.contains("f.txt"), "{s}");
}

#[test]
fn a_minor_finding_in_old_code_does_not_send_the_work_back_and_one_in_the_new_code_does() {
    let w = world_with(Opts { repo: true, settings: json!({ "review.mustFix": "minor" }), ..Default::default() });
    w.script(json!({ "worker": [step(1)], "reviewer": [verdict(vec![])] }));
    let id = w.add("Make f");
    delegate(&id); settled(&id);
    // in code the last review passed: left out, and only counted
    let t = told(&w, &id, vec![step(2)], vec![verdict(vec![finding("minor", "An old name is unclear", json!({ "outside": true }))])]);
    assert_eq!((t.arr("reviews").len(), t.at("review").at("pass"), t.at("review").arr("findings").len(), t.at("review").i("left")), (2, &json!(true), 0, 1));
    // in what is new: it goes back, as in any review
    let t = told(&w, &id, vec![step(3), step(4)], vec![verdict(vec![finding("minor", "The new name is unclear", json!({ "outside": false }))]), verdict(vec![])]);
    let passes: Vec<Value> = t.arr("reviews").iter().map(|e| e.at("pass").clone()).collect();
    assert_eq!(passes, vec![json!(true), json!(true), json!(false), json!(true)]);
    // a critical one counts wherever it is, and one that does not say where it is counts as in the new code
    let some = g::read_findings(&json!([finding("critical", "Deletes the data", json!({ "outside": true })), finding("major", "Crashes", json!({ "outside": true })), finding("minor", "A nit", json!({}))]));
    let (kept, left) = g::settle(Some(true), &some, Some(&[]), &[]);
    assert_eq!((kept.iter().map(|f| f.t("subject")).collect::<Vec<_>>(), left), (vec!["Deletes the data".to_string(), "A nit".into()], 1));
}

#[test]
fn a_changed_description_gets_a_full_review_and_the_one_after_it_a_narrow_one() {
    let w = world();
    let (id, _) = passed(&w);
    sw::actions::filing::describe(&id, "Make f, and say why.").unwrap();
    let t = told(&w, &id, vec![step(2)], vec![verdict(vec![])]);
    assert!(is_full(&last(&w)), "{}", last(&w));
    let second = t.t("reviewedHead");
    told(&w, &id, vec![step(3)], vec![verdict(vec![])]);
    assert!(last(&w).contains(&format!("`git diff {second}..")), "{}", last(&w));
}

#[test]
fn a_rewritten_branch_gets_a_full_review_after_a_reply_and_after_a_review_that_sent_it_back() {
    let w = world();
    let (id, _) = passed(&w);
    let rewrite = |n: i64| json!({ "files": { "f.txt": format!("r{n}\n") }, "git": [["-c", "user.email=a@t", "-c", "user.name=a", "commit", "-qa", "--amend", "-m", format!("r{n}")]], "note": format!("Rewrote it {n}.") });
    told(&w, &id, vec![rewrite(1), rewrite(2)], vec![verdict(vec![finding("major", "Crashes", json!({}))]), verdict(vec![])]);
    let b = briefs(&w);
    assert_eq!(b.len(), 3);
    assert!(is_full(&b[1]) && is_full(&b[2]), "{}\n\n{}", b[1], b[2]);
}

#[test]
fn a_merge_of_main_in_between_is_not_new_work_only_how_its_conflict_was_settled_is() {
    let w = world();
    let on_main = |file: &str, words: &str| { std::fs::write(w.root.join(file), words).unwrap(); git(&w.root, &["add", "-A"]); git(&w.root, &["-c", "user.email=m@t", "-c", "user.name=m", "commit", "-qm", "on main"]); };
    let (id, first) = passed(&w);
    // main moves, the board merges it in cleanly, and the agent makes a small change
    on_main("theirs.txt", "from main\n");
    let small = json!({ "files": { "g.txt": "new\n" }, "commit": "g", "note": "Added g." });
    let t = told(&w, &id, vec![small], vec![verdict(vec![])]);
    let b = last(&w);
    assert!(b.contains(&format!("{first}..{}", t.s("reviewedHead"))), "{b}");
    let s = shown(&b, &t);
    assert!(s.contains("+new") && !s.contains("from main"), "main's own change is not shown: {s}");
    // a conflict the agent settles in its merge: that is shown, the rest of the merge is not
    on_main("f.txt", "main's f\n"); on_main("theirs.txt", "from main again\n");
    let main = git(&w.root, &["rev-parse", "HEAD"]);
    let merge = json!({ "merge": main, "files": { "f.txt": "both\n", "h.txt": "more\n" }, "commit": "settled", "note": "Took main in." });
    let t = told(&w, &id, vec![merge], vec![verdict(vec![])]);
    let s = shown(&last(&w), &t);
    assert!(s.contains("+both") && s.contains("+more") && !s.contains("from main again"), "{s}");
}

#[test]
fn work_that_landed_since_its_review_is_not_read_again_and_neither_is_what_main_took_in_after_it() {
    let w = world();
    let (id, first) = passed(&w);
    git(&w.root, &["merge", "-q", "--ff-only", &first]);
    std::fs::write(w.root.join("theirs.txt"), "from main\n").unwrap();
    git(&w.root, &["add", "-A"]); git(&w.root, &["-c", "user.email=m@t", "-c", "user.name=m", "commit", "-qm", "on main"]);
    let main = git(&w.root, &["rev-parse", "HEAD"]);
    // the branch goes on from main as it is now, with no merge commit
    let on = json!({ "git": [["merge", "-q", "--ff-only", main]], "files": { "g.txt": "new\n" }, "note": "Went on." });
    let t = told(&w, &id, vec![on], vec![verdict(vec![])]);
    assert!(is_full(&last(&w)), "{}", last(&w));
    let s = shown(&last(&w), &t);
    assert!(s.contains("+new") && !s.contains("from main") && !s.contains("f.txt"), "{s}");
}

#[test]
fn a_full_review_a_person_asks_for_runs_at_once_on_work_that_waits_and_counts_once() {
    let w = world();
    let (id, first) = passed(&w);
    assert_eq!(sw::cli::main(vec!["review".into(), id.clone(), "--full".into()]), 0);
    let t = settled(&id);
    assert_eq!((briefs(&w).len(), t.t("reviewedHead"), t.at("review").b("stale")), (2, first.clone(), false));
    assert!(is_full(&last(&w)), "{}", last(&w));
    // the one after it reads only what is new again
    told(&w, &id, vec![step(2)], vec![verdict(vec![])]);
    assert!(last(&w).contains(&format!("`git diff {first}..")), "{}", last(&w));
    // asked for while the agent works: its next review
    w.script(json!({ "worker": [{ "status": "working", "then": step(3) }] }));
    sw::actions::talk::tell(&id, "And this.", false).unwrap(); settle(&id);
    assert!(sw::actions::full_review::full_review(&id).unwrap().msg.ends_with("its next review is a full one"));
    assert_eq!((task(&id).t("stage"), briefs(&w).len()), ("working".into(), 3));
    w.go_on(&task(&id));
    settled(&id);
    assert_eq!(briefs(&w).len(), 4);
    assert!(is_full(&last(&w)), "{}", last(&w));
}
