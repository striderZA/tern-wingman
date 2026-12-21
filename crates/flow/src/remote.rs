//! Where the repo's remote points: its host, its owner and name, and whether it is reached over ssh. Read from the URL.
pub struct Remote { pub host: String, pub repo: String, pub ssh: bool }
pub fn remote_of(url: &str) -> Option<Remote> {
    let u = url.trim().trim_end_matches('/');
    let u = u.strip_suffix(".git").unwrap_or(u);
    // The part before the path is the host with its user and port: after `scheme://`, or before the first `:` of the scp form.
    let (ssh, authority, path) = match u.split_once("://") {
        Some((scheme, rest)) => { let (a, p) = rest.split_once('/')?; (scheme.eq_ignore_ascii_case("ssh"), a, p) }
        None => { let (a, p) = u.split_once(':')?; (true, a, p) }
    };
    let host = authority.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    // One letter before the colon is a Windows drive (`C:/a/b`), not a host.
    if host.len() < 2 || host.contains(['/', '\\']) { return None; }
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !name.is_empty()).then(|| Remote { host, repo: format!("{owner}/{name}"), ssh })
}
/// `owner/name` of a GitHub remote URL (github.com, or ssh.github.com), or None for any other host.
pub fn repo_of_remote(url: &str) -> Option<String> {
    remote_of(url).filter(|r| matches!(r.host.as_str(), "github.com" | "ssh.github.com")).map(|r| r.repo)
}
