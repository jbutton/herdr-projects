//! The coordinators' look in herdr's sidebar: the rules that draw a coordinator's tab name bold and in a colour of its
//! own (part of the config block, extras/config.rs), and the starred name of a space the board opens for one
//! (`★ Coordinator`). herdr matches a rule on the value's text (0.9.3: `equals`, `contains`, `starts_with`), so the
//! names are co.rs's: `Coordinator`, and `<machine or project> coordinator` for the others, also another machine's.
use crate::board::theme::{picks::coordinator_sky, read_config, resolve, Seen};
use crate::coordinator::co::{named, Co};
use crate::status_words::COORDINATOR;

/// Before the name of a space the board opened for a coordinator.
pub const STAR: &str = "★";
/// A space's name is given as the space is opened, never later: herdr says only what a space is called, not whether
/// that is its default (the folder's name) or was typed by a human, so an open space is never renamed.
pub fn space_name(co: &Co) -> String { format!("{STAR} {}", co.name()) }

/// The rules on the `tab` value, after those that hide a task's own tabs. No task's tab (flow/tabs.rs) matches one.
pub fn tab_rules() -> String {
    let want = crate::store::settings::lookup::setting("board.theme", None).as_str().unwrap_or("herdr").to_string();
    let r = resolve(&read_config(), None, &want, Seen::default());
    let ink = coordinator_sky(&r.pal, r.ground).drawn().map(|x| format!("fg = \"#{x:06x}\", ")).unwrap_or_default();
    format!("{{ equals = \"{COORDINATOR}\", {ink}bold = true }}, {{ contains = \"{}\", {ink}bold = true }}", named(""))
}
