//! Autopilot: a switch on a coordinator (docs/autopilot.md). While it is on, the board sends that coordinator a short
//! wake message in the chat it already has whenever its timer or a board event says there may be something to do, and
//! the coordinator works toward its goal with ordinary tasks, within its limits. Off, the coordinator is exactly as it
//! always was. One area per file: its record (record.rs), switching it (switch.rs, command.rs), waking it (tick.rs,
//! events.rs, asks.rs, reviewed.rs, look.rs, idle.rs, wake.rs, half_typed.rs, lost.rs), what its turn may do and read
//! (turn.rs, allow.rs, add.rs, after_yours.rs, limits.rs, care.rs, history.rs, yours.rs, moves.rs), what the board shows of it
//! (shown.rs, spent.rs), and other machines' (far.rs, heard.rs).
pub mod add;
pub mod after_yours;
pub mod allow;
pub mod asks;
pub mod care;
pub mod command;
pub mod events;
pub mod far;
pub mod half_typed;
pub mod heard;
pub mod history;
pub mod idle;
pub mod limits;
pub mod look;
pub mod lost;
pub mod moves;
pub mod record;
pub mod reviewed;
pub mod shown;
pub mod spent;
pub mod switch;
pub mod tick;
pub mod turn;
pub mod wake;
pub mod yours;
