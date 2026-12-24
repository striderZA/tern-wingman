//! The key that opens the selected task's link: its report when it has one, else its pull request. A web address opens with
//! this machine's own opener (a job: core/opener.rs). A report on this machine is shown by Tern itself: an HTML page in a
//! browser block (its relative assets load beside it), any other report in a file block (Markdown as formatted text). Where
//! Tern cannot show it, the link is copied and the board says why (serve.rs).
use super::Effect;
use crate::board::job::Job;
use crate::board::state::State;
use crate::json::*;
use crate::shown::ink::Ink;

/// The task's link, and what it is: ("report", its link), else ("pull request", its address).
pub fn of(r: &Obj) -> Option<(&'static str, String)> {
    let rep = r.at("report");
    if rep.is_object() && rep.b("link") { return Some(("report", rep.t("link"))); }
    if r.b("pr") { return Some(("pull request", r.t("pr"))); }
    None
}
/// Which of Tern's viewers shows a report on this machine.
#[derive(Debug, PartialEq, Eq)]
pub enum Viewer { Browser, File }
/// An HTML page is shown in a browser block; anything else (Markdown, PDF, text) in a file block.
pub fn viewer(path: &str) -> Viewer {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()) {
        Some(e) if e == "html" || e == "htm" => Viewer::Browser,
        _ => Viewer::File,
    }
}
/// The `file://` address of a local path, so that the page's relative assets (styles, images, scripts beside it) load with
/// it. A Windows drive path (`C:\a b\r.html`) is `file:///C:/a%20b/r.html`; a UNC share (`\\host\share\r.html`) is
/// `file://host/share/r.html`; a Unix path is `file:///home/me/r.html`.
pub fn file_url(path: &str) -> String {
    let p = path.replace('\\', "/");
    let (host, rest) = match p.strip_prefix("//") {
        Some(unc) => { let (h, r) = unc.split_once('/').unwrap_or((unc, "")); (h.to_string(), format!("/{r}")) }
        None => (String::new(), if p.starts_with('/') { p } else { format!("/{p}") }),
    };
    format!("file://{host}{}", encode(&rest))
}
fn encode(s: &str) -> String {
    s.bytes().map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' | b':' => (b as char).to_string(),
        _ => format!("%{b:02X}"),
    }).collect()
}
/// A web address (the opener's), as opposed to a file on this machine or another.
pub fn web(link: &str) -> bool { link.starts_with("http://") || link.starts_with("https://") }
/// The key: a task with nothing to open says so; a report on another machine is copied; a local report goes to Tern's
/// viewer; a web address goes to the opener.
pub fn open(s: &mut State, r: &Obj, fx: &mut Vec<Effect>) {
    let Some((what, link)) = of(r) else { return s.flash("This task has no report or pull request to open yet.", Ink::Muted) };
    // Another machine's file is not here to open: its path is copied.
    if r.b("host") && !web(&link) { fx.push(copy(&link)); return s.flash(format!("Its {what} is a file on {}: copied its path. {link}", r.s("host")), Ink::Yellow); }
    if web(&link) { return fx.push(Effect::Run(Job::OpenLink { link, what: what.into() })); }
    fx.push(Effect::Show { path: link, what: what.into() });
}
/// The terminal's clipboard code for this text, as the board's copy writes it (run/mouse.rs).
pub fn copy(text: &str) -> Effect { Effect::Osc(format!("\x1b]52;c;{}\x07", crate::util::base64(text.as_bytes()))) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewer_by_extension() {
        assert_eq!(viewer(r"C:\Users\me\reports\1\index.html"), Viewer::Browser);
        assert_eq!(viewer("/home/me/report.HTM"), Viewer::Browser);
        assert_eq!(viewer(r"C:\Users\me\reports\1\report.md"), Viewer::File);
        assert_eq!(viewer(r"C:\Users\me\reports\1\README"), Viewer::File);
        assert_eq!(viewer(r"C:\Users\me.html\reports\1\report.pdf"), Viewer::File);
    }
    #[test]
    fn file_url_keeps_the_path_and_encodes_the_rest() {
        assert_eq!(file_url(r"C:\Users\u086578\.herdr-wingman\reports\tern-wingman\22\index.html"), "file:///C:/Users/u086578/.herdr-wingman/reports/tern-wingman/22/index.html");
        assert_eq!(file_url(r"C:\My Reports\r 1#2%3?.html"), "file:///C:/My%20Reports/r%201%232%253%3F.html");
        assert_eq!(file_url("/home/me/r.html"), "file:///home/me/r.html");
        assert_eq!(file_url(r"\\srv\share\r.html"), "file://srv/share/r.html");
        assert_eq!(file_url(r"C:\Düsseldorf\r.html"), "file:///C:/D%C3%BCsseldorf/r.html");
    }
    #[test]
    fn only_web_addresses_go_to_the_opener() {
        assert!(web("https://github.com/striderZA/tern-wingman/pull/9"));
        assert!(!web(r"C:\Users\me\r.md") && !web("/home/me/r.md"));
    }
}
