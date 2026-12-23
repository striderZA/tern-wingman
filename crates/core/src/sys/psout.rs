//! Reading what `ps` and `lsof` print, for the systems that have no /proc (macOS). Only text goes in, so the reading is the
//! same, and tested, on every host. A missing or unreadable answer is None (unknown), never "none" or "safe".
use std::path::PathBuf;

/// `ps -o lstart= -p PID` (a start time such as `Tue Dec 23 10:00:00 2026`): what identifies the process against a reused
/// number. Empty (no such process, ps could not say) is unknown.
pub fn lstart(out: &str) -> Option<String> { Some(out.trim()).filter(|s| !s.is_empty()).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")) }
/// `ps -o stat= -p PID` (`Ss`, `R+`, `Z`, `Z+`): whether the process is a zombie. Empty is unknown.
pub fn zombie(out: &str) -> Option<bool> { Some(out.trim()).filter(|s| !s.is_empty()).map(|s| s.starts_with('Z')) }
/// `ps -o ppid= -p PID`: the process that started it. A number that is no process (0, 1: launchd, the kernel) or none is unknown.
pub fn ppid(out: &str) -> Option<i64> { out.trim().parse::<i64>().ok().filter(|p| *p > 0) }
/// `lsof -Fpfn` output (`p<pid>`, then for each file `f<fd>` and `n<name>`): the pid and path of each working folder and
/// program file listed. A name lsof prints for what has no path (a bracketed one) or a line it cannot attribute is left out.
pub fn lsof_paths(out: &str) -> Vec<(i64, PathBuf)> {
    let (mut pid, mut keep, mut v) = (None, false, vec![]);
    for l in out.lines() {
        let Some(c) = l.chars().next() else { continue };
        let rest = &l[c.len_utf8()..];
        match c {
            'p' => { pid = rest.parse::<i64>().ok(); keep = false; }
            'f' => keep = rest == "cwd" || rest == "txt",
            'n' if keep && rest.starts_with('/') => { if let Some(p) = pid { v.push((p, PathBuf::from(rest))); } }
            _ => {}
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ps_answers() {
        assert_eq!(lstart("  Tue Dec  23 10:00:00 2026\n").as_deref(), Some("Tue Dec 23 10:00:00 2026"));
        assert_eq!(lstart("\n"), None);
        assert_eq!((zombie("Z+\n"), zombie("Ss\n"), zombie("")), (Some(true), Some(false), None));
        assert_eq!((ppid(" 412\n"), ppid("0"), ppid(""), ppid("x")), (Some(412), None, None, None));
    }
    #[test]
    fn lsof_fields() {
        let out = "p100\nfcwd\nn/Users/me/wt/app\nftxt\nn/usr/bin/node\nf3\nn/ignored/fd\np200\nfcwd\nn/Users/me\nftxt\nn[no path]\n";
        assert_eq!(lsof_paths(out), vec![(100, "/Users/me/wt/app".into()), (100, "/usr/bin/node".into()), (200, "/Users/me".into())]);
        assert!(lsof_paths("").is_empty() && lsof_paths("garbage").is_empty());
    }
}
