//! Moments as a calendar and a clock say them, on this machine and in UTC: the one file that uses the date library
//! (jiff). Everywhere else a moment is milliseconds since 1970 (clock.rs) and a day is a `Date`. A time the clock skips
//! (the night summer time starts) is no moment; one it repeats (the night it ends) is the first of the two.
pub use jiff::civil::Date;
use jiff::{civil::DateTime, tz::{AmbiguousOffset, TimeZone}, Timestamp, ToSpan};

/// What the calendar and the clock on this machine show at a moment.
#[derive(Clone, Copy, Debug)]
pub struct Shown { pub day: Date, pub hour: u32, pub minute: u32 }
pub fn at(ms: i64) -> Option<Shown> {
    let t = Timestamp::from_millisecond(ms).ok()?.to_zoned_datetime(TimeZone::system());
    Some(Shown { day: t.date(), hour: t.hour() as u32, minute: t.minute() as u32 })
}
/// The day a moment is in, here.
pub fn day(ms: i64) -> Option<Date> { at(ms).map(|x| x.day) }
/// The day `n` days on (before it, for less than 0).
pub fn days_on(d: Date, n: i64) -> Date { d.checked_add(n.days()).unwrap_or(d) }
/// 0 is Monday.
pub fn from_monday(d: Date) -> u32 { d.weekday().to_monday_zero_offset() as u32 }
/// 0 is Sunday.
pub fn from_sunday(d: Date) -> u32 { d.weekday().to_sunday_zero_offset() as u32 }

/// The moment the clock here shows h:m on that day. None: it never does (skipped, or no such time).
pub fn moment(d: Date, h: u32, m: u32) -> Option<i64> { moment_in(&TimeZone::system(), d, h, m) }
fn moment_in(zone: &TimeZone, d: Date, h: u32, m: u32) -> Option<i64> {
    if h > 23 || m > 59 { return None; }
    let t = zone.to_ambiguous_zoned_datetime(DateTime::from_parts(d, jiff::civil::time(h as i8, m as i8, 0, 0)));
    if matches!(t.offset(), AmbiguousOffset::Gap { .. }) { return None; }
    t.earlier().ok().map(|t| t.timestamp().as_millisecond())
}
/// The moment that day's minute `min` begins here (1440: the next day's midnight). One the clock skips: the first moment
/// after the gap. In some countries that is midnight itself.
pub fn moment_from(d: Date, min: u32) -> Option<i64> { moment_from_in(&TimeZone::system(), d, min) }
fn moment_from_in(zone: &TimeZone, d: Date, min: u32) -> Option<i64> { (min..=min + 180).find_map(|m| moment_in(zone, days_on(d, (m / 1440) as i64), m % 1440 / 60, m % 60)) }

/// A moment in words, by strftime's letters (`%H:%M`), here; "" for one no calendar has.
pub fn say(ms: i64, format: &str) -> String { Timestamp::from_millisecond(ms).map(|t| t.to_zoned_datetime(TimeZone::system()).strftime(format).to_string()).unwrap_or_default() }
/// The same in UTC.
pub fn say_utc(ms: i64, format: &str) -> String { Timestamp::from_millisecond(ms).map(|t| t.strftime(format).to_string()).unwrap_or_default() }
/// A time as programs write it (`2026-10-13T10:00:00Z`, or with an offset), as a moment.
pub fn read(text: &str) -> Option<i64> { text.parse::<Timestamp>().ok().map(|t| t.as_millisecond()) }

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;
    #[test]
    fn a_time_the_clock_skips_is_none_and_one_it_repeats_is_the_first() {
        let Ok(warsaw) = TimeZone::get("Europe/Warsaw") else { return }; // no time zones on this machine
        let ms = |s: &str| read(s);
        assert_eq!(moment_in(&warsaw, date(2027, 3, 28), 2, 30), None);
        assert_eq!(moment_in(&warsaw, date(2027, 3, 28), 3, 0), ms("2027-03-28T01:00:00Z"));
        assert_eq!(moment_in(&warsaw, date(2026, 10, 25), 2, 30), ms("2026-10-25T00:30:00Z"), "still summer time");
        assert_eq!(moment_in(&warsaw, date(2026, 10, 25), 3, 0), ms("2026-10-25T02:00:00Z"));
        assert_eq!((moment_in(&warsaw, date(2026, 1, 1), 24, 0), moment_in(&warsaw, date(2026, 1, 1), 0, 60)), (None, None));
    }
    #[test]
    fn a_day_whose_midnight_is_skipped_begins_after_the_gap() {
        let (Ok(beirut), Ok(warsaw)) = (TimeZone::get("Asia/Beirut"), TimeZone::get("Europe/Warsaw")) else { return };
        assert_eq!(moment_in(&beirut, date(2026, 3, 29), 0, 0), None);
        assert_eq!(moment_from_in(&beirut, date(2026, 3, 29), 0), read("2026-03-29T01:00:00+03:00"));
        assert_eq!(moment_from_in(&beirut, date(2026, 3, 28), 1440), read("2026-03-29T01:00:00+03:00"));
        assert_eq!(moment_from_in(&warsaw, date(2027, 3, 28), 150), read("2027-03-28T03:00:00+02:00"));
    }
    #[test]
    fn times_are_read_and_said() {
        assert_eq!(read("2026-10-13T12:00:00.250+02:00"), read("2026-10-13T10:00:00.25Z"));
        assert_eq!((read("yesterday"), read("2026-10-13"), read("2026-10-13T10:00:00")), (None, None, None));
        assert_eq!(say_utc(0, "%Y-%m-%dT%H:%M:%S%.3fZ"), "1970-01-01T00:00:00.000Z");
        let d = day(1_800_000_000_000).unwrap();
        assert_eq!(moment(d, 12, 0).and_then(day), Some(d));
        assert_eq!((from_monday(date(2026, 11, 16)), from_sunday(date(2026, 11, 16)), days_on(date(2026, 3, 1), -1)), (0, 1, date(2026, 2, 28)));
    }
}
