//! A coordinator stands out in herdr's sidebar: its tab's name bold in a colour of its own (every coordinator's, no
//! task's), an older or hand-edited block brought up to that, and a space the board opens for one named with a star,
//! where one that was open keeps its name.
use crate::common;
use common::*;
use serde_json::json;
use sw::board::theme::{greys::{contrast, LEAST}, picks::{coordinator_sky, COORDINATOR_BESIDE}, resolve, Seen, C};
use sw::coordinator::{co::Co, requests::{send, stop}, state};
use sw::flow::{sidebar_coordinators::{space_name, tab_rules}, tabs};
use sw::herdr::{palette::THEME_NAMES, Herdr};
use sw::json::*;

fn coord_world() -> World {
    let w = world_with(Opts { repo: true, settings: json!({ "coordinator.agent": "claude", "review.when": "never" }), ..Default::default() });
    let home = w.base.join("home-coord");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HERDR_PROJECTS_COORDINATOR_DIR", &home) };
    sw::store::repos::repo_of(&w.root).unwrap(); // the board knows the repo
    w.script(json!({ "coordinator": [{ "said": "One." }, { "said": "Two." }, { "said": "Three." }] }));
    w
}
fn set_view(v: &str) { sw::actions::settings::settings_command("set", &["set".into(), "board.sidebar".into()], &sw::actions::settings::Where { task: None, repo: None, automation: None, coord: None }, Some(json!(v))).unwrap(); }
fn drain() { flush(); sw::runner::drain_jobs(&|job, id, extra| { sw::jobs::run_job(job, id, extra); flush(); }); }
fn tell(w: &World, co: &Co) { send(&w.root, "hello", false, "", co).unwrap(); drain(); }
fn api(w: &World) -> Herdr { Herdr::new(Some(w.socket.clone())) }
fn home() -> String { sw::store::files::user_home().display().to_string() }
fn labels(w: &World) -> Vec<String> { w.state().arr("workspaces").iter().map(|x| x.t("label")).collect() }
fn tabs_of(w: &World) -> Vec<String> { w.state().arr("tabs").iter().map(|x| format!("{} {}", x.s("workspace_id"), x.s("label"))).collect() }
fn never_renamed(w: &World) { assert!(!calls(w).iter().any(|c| c.starts_with("workspace rename")), "{:?}", calls(w)); }
/// HERDR_CONFIG_PATH is this test's only while it runs, even when it fails.
struct ConfigPath;
impl Drop for ConfigPath { fn drop(&mut self) { unsafe { std::env::remove_var("HERDR_CONFIG_PATH") } } }

/// The rules of the `tab` value in the block, and how herdr draws a tab of this name by them: hidden, or its colour and
/// whether it is bold.
fn drawn(block: &str, tab: &str) -> (bool, String, bool) {
    let t: toml::Table = block.parse().unwrap();
    let rows = t["ui"]["sidebar"]["agents"]["rows"].as_array().unwrap().clone();
    let token = rows[0].as_array().unwrap().iter().find(|x| x.get("token").and_then(|v| v.as_str()) == Some("tab")).unwrap().clone();
    let is = |r: &toml::Value, k: &str, f: &dyn Fn(&str) -> bool| r.get(k).and_then(|v| v.as_str()).is_some_and(f);
    let rule = token["rules"].as_array().unwrap().iter().find(|r| is(r, "equals", &|x| tab == x) || is(r, "contains", &|x| tab.contains(x)) || is(r, "starts_with", &|x| tab.starts_with(x))).cloned();
    let Some(r) = rule else { return (false, String::new(), false) };
    let yes = |k: &str| r.get(k).and_then(|v| v.as_bool()) == Some(true);
    (yes("hide"), r.get("fg").and_then(|v| v.as_str()).unwrap_or("").to_string(), yes("bold"))
}

#[test]
fn every_coordinators_tab_is_bold_in_its_own_colour_in_both_views_and_no_tasks_tab_is() {
    let w = world();
    for view in ["default", "agents"] {
        set_view(view);
        let b = sw::extras::block_text("sidebar", "");
        for name in [Co::top(&w.socket).name(), Co::machine(&w.socket).name(), Co::project(&w.socket, "proj").name(), "another-machine coordinator".into(), "~ coordinator".into()] {
            assert_eq!(drawn(&b, &name), (false, "#89dceb".into(), true), "{view}: {name}");
        }
        assert!(drawn(&b, tabs::AGENT_TAB).0 && drawn(&b, &tabs::reviewer_tab(2, "codex")).0, "{b}");
        for name in ["Agent B", "Agent (codex)", tabs::PLANNER_TAB, tabs::PLAN_REVIEW_TAB, tabs::PICKER_TAB, "notes", "1"] { assert_eq!(drawn(&b, name), (false, String::new(), false), "{view}: {name}"); }
    }
}

#[test]
fn the_colour_is_told_apart_from_the_mark_and_the_waiting_tasks_and_reads_on_every_themes_ground() {
    for name in THEME_NAMES {
        let r = resolve(&toml::Table::new(), None, name, Seen::default());
        let c = coordinator_sky(&r.pal, r.ground);
        for k in COORDINATOR_BESIDE { assert_ne!(c, r.pal.get(k), "{name}: {k}"); }
        if let (C::Rgb(x), C::Rgb(g)) = (c, r.ground) { assert!(contrast(x, g) >= LEAST, "{name}: #{x:06x} on #{g:06x}"); }
    }
}

#[test]
fn an_old_block_and_one_edited_by_hand_get_the_rule_once_the_rest_of_the_file_is_kept_and_it_comes_out_cleanly() {
    let w = world();
    let file = w.base.join("fake").join("config.toml");
    let _env = ConfigPath;
    unsafe { std::env::set_var("HERDR_CONFIG_PATH", &file) }
    let now = sw::extras::block_text("sidebar", "");
    let old = now.replace(&format!(", {}", tab_rules()), "");
    let by_hand = now.replace(&tab_rules(), "{ equals = \"Coordinator\", fg = \"#89dceb\", bold = true }");
    assert!(!old.contains("oordinator\"") && by_hand != now && by_hand != old);
    let (head, tail) = ("# mine\n[keys]\nx = \"prefix+x\"\n\n", "\n\n[ui]\nmouse_capture = true # and mine\n");
    for was in [&old, &by_hand] {
        std::fs::write(&file, format!("{head}{was}{tail}")).unwrap();
        assert!(sw::extras::refresh_sidebar());
        let text = read(&file);
        assert_eq!(text, format!("{head}{now}{tail}"));
        assert_eq!(text.matches("equals = \"Coordinator\"").count(), 1);
        assert!(!sw::extras::refresh_sidebar(), "up to date: nothing written");
        assert!(sw::extras::config::remove_blocks(None));
        assert_eq!(read(&file), format!("{head}[ui]\nmouse_capture = true # and mine\n"));
    }
}

#[test]
fn a_space_the_board_opens_for_a_coordinator_is_named_after_it_with_a_star_and_found_again_by_it() {
    let w = coord_world();
    let (top, machine, proj) = (Co::top(&w.socket), Co::machine(&w.socket), Co::project(&w.socket, "proj"));
    for co in [&top, &machine, &proj] { tell(&w, co); }
    // each has a space of its own, never another's, whose name would be wrong for it
    assert_eq!(labels(&w), vec!["★ Coordinator".to_string(), format!("★ {}", machine.name()), "★ proj coordinator".into()]);
    assert_eq!(labels(&w), [&top, &machine, &proj].map(space_name));
    // stopped and started again, also with where it was forgotten and a home space of the human's there meanwhile
    api(&w).workspace_create(&home(), "", &[]).unwrap();
    for co in [&top, &proj] {
        stop(co).unwrap(); drain();
        state::change(co, |c| { c.shift_remove("space"); true }).unwrap();
        tell(&w, co);
    }
    assert_eq!(labels(&w).len(), 4);
    assert!(tabs_of(&w).contains(&"w1 Coordinator".into()) && tabs_of(&w).contains(&"w3 proj coordinator".into()), "{:?}", tabs_of(&w));
    // a name the human gives it is kept, and it is still the one it goes back to
    let id = w.state().arr("workspaces")[2].t("workspace_id");
    w.patch(|st| st["workspaces"][2]["label"] = json!("my corner"));
    stop(&proj).unwrap(); drain(); tell(&w, &proj);
    assert_eq!(labels(&w)[2], "my corner"); assert!(tabs_of(&w).contains(&format!("{id} proj coordinator")));
    never_renamed(&w);
}

#[test]
fn a_space_that_was_open_keeps_its_name_a_default_one_a_humans_and_one_with_other_tabs() {
    // herdr's default names: nothing says whether a human typed them
    let w = coord_world();
    api(&w).workspace_create(&home(), "", &[]).unwrap();
    api(&w).workspace_create(&w.root_str(), "", &[]).unwrap();
    tell(&w, &Co::top(&w.socket)); tell(&w, &Co::project(&w.socket, "proj"));
    assert_eq!(labels(&w), vec!["~", "proj"]); assert_eq!(tabs_of(&w), vec!["w1 1", "w2 1", "w1 Coordinator", "w2 proj coordinator"]);
    never_renamed(&w);
    drop(w);
    // the home space with other work in it, and one with a human's own name, which is not the home space
    let w = coord_world();
    let mine = api(&w).workspace_create(&home(), "", &[]).unwrap().at("workspace").t("workspace_id");
    api(&w).tab_create(&mine, &home(), "notes", &[]).unwrap();
    api(&w).workspace_create(&home(), "Ops", &[]).unwrap();
    tell(&w, &Co::top(&w.socket));
    assert_eq!(labels(&w), vec!["~", "Ops"]); assert_eq!(tabs_of(&w), vec!["w1 1", "w1 notes", "w2 1", "w1 Coordinator"]);
    never_renamed(&w);
}
