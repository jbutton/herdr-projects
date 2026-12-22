//! Memory: how much a process really holds, how much this machine has, and a size as the settings and the board's lines
//! say it (`16g`, `16 GB`; a GB is 1024 MB, as the system's own monitors count). What a process holds is not its resident
//! size: under pressure the system compresses or swaps its pages and the resident size shrinks while it goes on
//! growing. macOS counts them all in the physical footprint; on Linux it is the resident size and the swap together.

pub const MB: u64 = 1 << 20;
pub const GB: u64 = 1 << 30;

/// What the process holds, compressed and swapped pages included. None: gone, or another user's.
#[cfg(target_os = "macos")]
pub fn held(pid: i32) -> Option<u64> {
    let mut i: libc::rusage_info_v0 = unsafe { std::mem::zeroed() };
    let got = unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V0, &mut i as *mut _ as *mut libc::rusage_info_t) };
    (got == 0).then_some(i.ri_phys_footprint)
}
#[cfg(not(target_os = "macos"))]
pub fn held(pid: i32) -> Option<u64> { held_in(&std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?) }
/// The same from the text of Linux's /proc/<pid>/status. A process with neither line (a zombie, the kernel's own) holds
/// nothing of its own.
pub fn held_in(status: &str) -> Option<u64> {
    let kb = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)).and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok());
    kb("VmRSS:").map(|r| (r + kb("VmSwap:").unwrap_or(0)) * 1024)
}
/// This machine's memory. 0: the system does not say.
pub fn of_machine() -> u64 {
    let (pages, size) = unsafe { (libc::sysconf(libc::_SC_PHYS_PAGES), libc::sysconf(libc::_SC_PAGESIZE)) };
    if pages <= 0 || size <= 0 { 0 } else { pages as u64 * size as u64 }
}
/// A size in words: `31 GB`, `1.5 GB`, `120 MB`.
pub fn say(bytes: u64) -> String {
    if bytes >= 10 * GB { format!("{:.0} GB", bytes as f64 / GB as f64) }
    else if bytes >= GB { format!("{:.1} GB", bytes as f64 / GB as f64).replace(".0 ", " ") }
    else { format!("{:.0} MB", bytes as f64 / MB as f64) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linux_counts_the_swap_with_the_resident_size() {
        let status = "Name:\tpython3\nVmPeak:\t 9000000 kB\nVmRSS:\t 6291456 kB\nRssAnon:\t 6000000 kB\nVmSwap:\t 180355072 kB\n";
        assert_eq!(held_in(status), Some((6 + 172) * GB));
        assert_eq!(held_in("Name:\tx\nVmRSS:\t 2048 kB\n"), Some(2 * MB));
        assert_eq!(held_in("Name:\tzombie\n"), None);
    }
    #[test]
    fn sizes_in_words() {
        assert_eq!([172 * GB, 16 * GB, GB, GB + GB / 2, 120 * MB].map(say), ["172 GB", "16 GB", "1 GB", "1.5 GB", "120 MB"]);
        assert!(of_machine() > 512 * MB);
    }
}
