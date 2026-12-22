//! A review's own limits: how long it may take (`review.timeout`), a reviewer that never starts or stands still, and
//! that no text is cut on its way to the reviewer without saying so.
/// What it is told is all there: in the brief, or whole in a file the brief names.
mod in_full;
/// A reviewer that shows nothing, or stands still before its first work.
mod stuck;
/// How long it may take.
mod timeout;
