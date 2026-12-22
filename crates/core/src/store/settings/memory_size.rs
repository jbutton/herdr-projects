//! What `limit.memory` may be (`Ty::Memory`, docs/limits.md): a size with its unit (`16g`, `512m`), `auto` (half of this
//! machine's memory) or `none`. A value is kept in one plain spelling (`16384m` is `16g`), or refused with the nearest
//! right one.
use super::values::{nearest, NONE};
use crate::err::{Error, Res};
use crate::json::*;
use crate::memory::{of_machine, GB, MB};

pub const AUTO: &str = "auto";

fn unit(u: &str) -> Option<u64> { match u { "m" => Some(MB), "g" => Some(GB), "t" => Some(1024 * GB), _ => None } }
fn number(w: &str) -> Option<(f64, &str)> {
    let n = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').len();
    w[..n].parse::<f64>().ok().filter(|_| !w.starts_with('.') && !w[..n].ends_with('.')).map(|x| (x, &w[n..]))
}
/// `16g` in bytes; None for anything that is not a size.
fn size(w: &str) -> Option<u64> { let (n, u) = number(w)?; Some((n * unit(u)? as f64) as u64).filter(|b| *b >= MB) }
/// A size as it is kept: whole gigabytes, else a fraction that is exact, else megabytes.
pub fn spell(bytes: u64) -> String {
    let g = bytes as f64 / GB as f64;
    if bytes >= GB && (g * 100.0).fract() == 0.0 { format!("{g}g") } else { format!("{}m", bytes / MB) }
}
/// The nearest right value to one that is refused, where one is near enough to be meant.
fn meant(w: &str) -> Option<String> {
    if let Some((n, rest)) = number(&w.replace(',', ".")) {
        if n == 0.0 { return Some(NONE.into()); }
        // A bare number is gigabytes, and so is a unit that is none of the three.
        let u = match rest.chars().next() { Some(c @ ('m' | 't')) => c.to_string(), Some('k') => return size(&format!("{}m", (n / 1024.0).max(1.0))).map(spell), _ => "g".into() };
        return size(&format!("{n}{u}")).map(spell);
    }
    if ["no", "off", "never", "unlimited"].contains(&w) { return Some(NONE.into()); }
    if ["half", "default"].contains(&w) { return Some(AUTO.into()); }
    nearest(w, &[AUTO, NONE])
}
pub fn check(name: &str, v: &Value) -> Res<Value> {
    let typed = text(v);
    let w: String = typed.trim().to_lowercase();
    if [AUTO, NONE].contains(&w.as_str()) { return Ok(json!(w)); }
    if let Some(b) = size(&w) { return Ok(json!(spell(b))); }
    let hint = meant(&w.split_whitespace().collect::<String>()).map(|m| format!(" Did you mean {m}?")).unwrap_or_default();
    Err(Error::refused(format!("{name} is a size with a unit, such as 16g or 512m (m, g or t), auto (half of this machine's memory) or none, not \"{}\".{hint}", typed.trim())))
}
/// A kept value in bytes. None: no limit (`none`, or a machine that does not say how much it has).
pub fn bytes(value: &str) -> Option<u64> {
    match value { NONE => None, AUTO => Some(of_machine() / 2).filter(|b| *b > 0), v => size(v) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_size_auto_or_none_and_the_nearest_right_one_for_the_rest() {
        let ok = |v: Value| check("limit.memory", &v, ).map(|v| text(&v)).unwrap_or_else(|e| e.msg);
        for (typed, kept) in [("16g", "16g"), (" 16G ", "16g"), ("16384m", "16g"), ("1.5g", "1.5g"), ("512m", "512m"), ("0.5g", "512m"), ("1t", "1024g"), ("Auto", "auto"), ("None", "none")] { assert_eq!(ok(json!(typed)), kept, "{typed}"); }
        for (typed, near) in [("16", "16g"), ("16gb", "16g"), ("16 GB", "16g"), ("1,5g", "1.5g"), ("500 mb", "500m"), ("2097152k", "2g"), ("0", "none"), ("0g", "none"), ("off", "none"), ("half", "auto"), ("atuo", "auto")] {
            assert!(ok(json!(typed)).ends_with(&format!("not \"{typed}\". Did you mean {near}?")), "{typed}: {}", ok(json!(typed)));
        }
        assert!(ok(json!(16)).ends_with("Did you mean 16g?"));
        assert!(ok(json!("a lot of it")).ends_with("not \"a lot of it\"."), "{}", ok(json!("a lot of it")));
        assert_eq!((bytes("none"), bytes("16g"), bytes("auto")), (None, Some(16 * GB), Some(of_machine() / 2)));
    }
}
