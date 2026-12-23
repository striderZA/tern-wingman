//! What a login shell has that Tern's server may not pass on to the board's processes: the user's PATH, gh's login
//! (`GH_TOKEN`, `GH_HOST`, …) and the SSH agent (`SSH_AUTH_SOCK`). Tern starts plugin commands, the keeper among them,
//! with its server's environment; started at boot or by a systemd user service that one may have none of them, and
//! then every gh call of the keeper's jobs fails ("gh auth login") and so does its `git fetch` and `git push` over SSH.
//! Used by runner.rs (`user_env`).
use crate::clock::now;
use crate::sys::socket_exists;
use crate::json::*;
use crate::store::files::{data_dir, read_obj, write_json};
use crate::util::env_set;
#[cfg(not(windows))]
use std::process::{Command, Stdio};

/// What gh reads its login and its host from.
pub const GH_VARS: [&str; 6] = ["GH_TOKEN", "GITHUB_TOKEN", "GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN", "GH_HOST", "GH_CONFIG_DIR"];
/// What ssh (and so git over SSH) finds its agent by.
pub const SSH_VARS: [&str; 2] = ["SSH_AUTH_SOCK", "SSH_AGENT_PID"];
/// Those of `names` a login shell's `env` sets to something, for a process that has none of them: one that has any
/// keeps its own (an agent's pane, a shell the human started it from).
fn taken(env_out: &str, names: &[&str], has: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    if names.iter().any(|k| has(k)) { return vec![]; }
    env_out.lines().filter_map(|l| l.split_once('=')).filter(|(k, v)| names.contains(k) && !v.is_empty()).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
/// gh's variables a login shell's `env` sets, for a process that has none of them.
pub fn gh_login(env_out: &str, has: impl Fn(&str) -> bool) -> Vec<(String, String)> { taken(env_out, &GH_VARS, has) }
/// The SSH agent a login shell's `env` names, for a process that has none of its own: only when its socket is there.
pub fn ssh_agent(env_out: &str, has: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let all = taken(env_out, &SSH_VARS, has);
    if all.iter().any(|(k, v)| k == "SSH_AUTH_SOCK" && socket_exists(v)) { all } else { vec![] }
}
/// The PATH a login shell's `env` gives, empty if none.
pub fn path_of(env_out: &str) -> String { env_out.lines().find_map(|l| l.strip_prefix("PATH=")).unwrap_or("").trim().to_string() }
/// What `env.json` keeps of a login shell's `env`: when, its PATH (or `fallback`), and only the names of gh's login and
/// of the SSH agent it has, never their values.
pub fn remembered(env_out: &str, fallback: &str) -> Obj {
    let path = Some(path_of(env_out)).filter(|p| !p.is_empty()).unwrap_or_else(|| fallback.to_string());
    let names = |v: Vec<(String, String)>| v.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
    obj(json!({ "at": now(), "PATH": path, "gh": names(gh_login(env_out, |_| false)), "ssh": names(ssh_agent(env_out, |_| false)) }))
}
/// What Tern itself runs to learn the user's environment (docs: guides/shell, "The environment capture"): a login and
/// interactive shell, its output between two marks, as `env -0` entries. The same line, so the same startup files run.
pub const CAPTURE: &str = "printf MARK; /usr/bin/env -0; printf MARK";
/// The `env -0` output between Tern's marks as `NAME=value` lines (what the functions above read); what the shell
/// printed outside them (a greeting) is ignored, and so is an entry that is no assignment. None when the marks are not there.
/// A newline inside a value becomes a space: none of the names kept here has one.
pub fn captured(out: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(out);
    let (_, rest) = text.split_once("MARK")?;
    let (body, _) = rest.rsplit_once("MARK")?;
    let lines: Vec<String> = body.split('\0').filter(|e| e.contains('=')).map(|e| e.replace('\n', " ")).collect();
    Some(lines.join("\n"))
}
/// Whether this process runs as a Tern plugin command: Tern's daemon starts a plugin's processes with its own environment
/// plus `TERN_PLUGIN_DATA` (docs: concepts/security, "What a plugin can reach"), which nothing else sets. Never inside the
/// capture shell itself (`TERN_ENV_CAPTURE`, which Tern sets for it alone).
pub fn applies(has: impl Fn(&str) -> bool) -> bool { has("TERN_PLUGIN_DATA") && !has("TERN_ENV_CAPTURE") }
#[cfg(windows)]
pub fn login_shell() -> Option<String> { None } // Windows has no login shell: the process environment is what there is
#[cfg(not(windows))]
pub fn login_shell() -> Option<String> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "/bin/sh".into());
    let mut cmd = Command::new(shell);
    // Tern's own: login and interactive, from the home folder, no terminal, a session of its own (so that what it started can be stopped with it).
    cmd.args(["-l", "-i", "-c", CAPTURE]).env("TERN_ENV_CAPTURE", "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    if let Some(h) = std::env::var_os("HOME") { cmd.current_dir(h); }
    unsafe { cmd.pre_exec(|| { libc::setsid(); Ok(()) }); }
    let mut child = cmd.spawn().ok()?;
    let mut stdout = child.stdout.take()?;
    // Read as it comes: a background job a start-up file left holding the pipe must not keep us waiting for its end.
    let got = std::sync::Arc::new(std::sync::Mutex::new(Vec::<u8>::new()));
    let sink = got.clone();
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = stdout.read(&mut buf) { if n == 0 { break; } sink.lock().unwrap().extend_from_slice(&buf[..n]); }
    });
    // A start-up file that waits (a password prompt, a network mount) is no reason to hang every job: five seconds, unless
    // a test says otherwise.
    let ms = crate::util::env_val("TERN_WINGMAN_LOGIN_SHELL_MS").and_then(|v| v.parse::<i64>().ok()).unwrap_or(5000).max(1);
    let until = std::time::Instant::now() + std::time::Duration::from_millis(ms as u64);
    // The shell's session is its process id (setsid): stopping it stops everything the shell started, as Tern does once the capture has answered.
    let stop = |child: &mut std::process::Child| { unsafe { libc::killpg(child.id() as i32, libc::SIGKILL); } let _ = child.kill(); let _ = child.wait(); };
    let ok = loop {
        match child.try_wait() { Ok(Some(st)) => break st.success(), Ok(None) => {}, Err(_) => break false }
        if std::time::Instant::now() >= until { stop(&mut child); break false; }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    unsafe { libc::killpg(child.id() as i32, libc::SIGKILL); }
    if !ok { return None; }
    // What was started and is gone now closes the pipe; a job that left its session still holds it, and is not waited for.
    let end = std::time::Instant::now() + std::time::Duration::from_millis(500);
    while !reader.is_finished() && std::time::Instant::now() < end { std::thread::sleep(std::time::Duration::from_millis(10)); }
    let out = got.lock().unwrap().clone();
    captured(&out)
}

/// A login shell is asked once and its PATH remembered for a while (`env.json`); the PATH of this process takes it in.
/// gh's login and the SSH agent are never written down: where the login shell has one (the names are remembered) and
/// this process has none, the shell is asked for it, and this process and all it starts take it in.
pub fn user_env() {
    if cfg!(windows) || env_set("TERN_WINGMAN_ENV_OK") || !applies(env_set) { return; } // Windows: no login shell, and its PATH is ';'-separated
    let file = data_dir().join("env.json");
    let mut cached = read_obj(&file);
    let stale = cached.as_ref().map(|c| now() - c.i("at") > 600000 || !c.b("PATH") || !c.has("gh") || !c.has("ssh")).unwrap_or(true);
    let wants = |vars: &[&str], key: &str| !vars.iter().any(|k| env_set(k)) && cached.as_ref().map(|c| !strings(c.at(key)).is_empty()).unwrap_or(false);
    let shell = if stale || wants(&GH_VARS, "gh") || wants(&SSH_VARS, "ssh") { login_shell() } else { None };
    if stale {
        let c = remembered(&shell.clone().unwrap_or_default(), &std::env::var("PATH").unwrap_or_default());
        let _ = write_json(&file, &Value::Object(c.clone()));
        cached = Some(c);
    }
    let mut seen = std::collections::HashSet::new();
    let mut all = vec![];
    for p in cached.map(|c| c.t("PATH")).unwrap_or_default().split(':').chain(std::env::var("PATH").unwrap_or_default().split(':').map(|s| s.to_owned()).collect::<Vec<_>>().iter().map(|s| s.as_str())) {
        if !p.is_empty() && seen.insert(p.to_string()) { all.push(p.to_string()); }
    }
    let login: Vec<_> = shell.map(|out| [gh_login(&out, env_set), ssh_agent(&out, env_set)].concat()).unwrap_or_default();
    unsafe {
        std::env::set_var("PATH", all.join(":"));
        for (k, v) in login { std::env::set_var(k, v); }
        std::env::set_var("TERN_WINGMAN_ENV_OK", "1");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plugin_gate_is_terns() {
        let env = |v: &'static [&'static str]| move |k: &str| v.contains(&k);
        assert!(applies(env(&["TERN_PLUGIN_DATA"])));
        assert!(!applies(env(&["HERDR_PLUGIN_ID"])) && !applies(env(&[])));
        assert!(!applies(env(&["TERN_PLUGIN_DATA", "TERN_ENV_CAPTURE"])));
    }
    #[test]
    fn capture_reads_between_the_marks() {
        let out = b"welcome\nMARKPATH=/opt/homebrew/bin:/usr/bin\0GH_TOKEN=t\0MOTD=a\nb\0junk\0SSH_AUTH_SOCK=/s\0MARKbye";
        let got = captured(out).unwrap();
        assert_eq!(path_of(&got), "/opt/homebrew/bin:/usr/bin");
        assert_eq!(gh_login(&got, |_| false), vec![("GH_TOKEN".to_string(), "t".to_string())]);
        assert!(!got.contains("junk") && !got.contains("welcome") && got.contains("MOTD=a b"));
        assert!(captured(b"no marks").is_none() && captured(b"MARK only one").is_none());
    }
    #[test]
    fn remembered_keeps_names_never_values() {
        let got = captured(b"MARKPATH=/bin\0GH_TOKEN=sekrit-value\0SSH_AUTH_SOCK=/tmp/sekrit-sock\0MARK").unwrap();
        let kept = Value::Object(remembered(&got, "")).to_string();
        assert!(kept.contains("GH_TOKEN") && !kept.contains("sekrit"));
    }
    /// The child of `tern_plugin_recovers_login_env`: runs `user_env` in a process of its own (it changes its environment).
    #[cfg(unix)]
    #[test]
    fn recovery_child() {
        if !env_set("TW_RECOVERY_CHILD") { return; }
        user_env();
        let dir = data_dir();
        let kept = std::fs::read_to_string(dir.join("env.json")).unwrap_or_default();
        println!("RESULT PATH={}|GH={}|SOCK={}|GUARD={}|KEPT_SECRET={}", std::env::var("PATH").unwrap_or_default(), std::env::var("GH_TOKEN").unwrap_or_default(),
            std::env::var("SSH_AUTH_SOCK").unwrap_or_default(), std::env::var("TERN_WINGMAN_ENV_OK").unwrap_or_default(), kept.contains("sentinel-secret"));
    }
    /// A process Tern starts for a plugin (a minimal environment, `TERN_PLUGIN_DATA`, no `HERDR_PLUGIN_ID`) takes in the
    /// PATH, gh's login and the SSH agent of the user's login and interactive shell; without Tern's marker it takes nothing.
    /// The values are sentinels; none of them is written to env.json.
    #[cfg(unix)]
    #[test]
    fn tern_plugin_recovers_login_env() {
        use std::os::unix::net::UnixListener;
        let home = std::env::temp_dir().join(format!("tw-login-env-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let sock = home.join("agent.sock");
        let _l = UnixListener::bind(&sock).unwrap();
        // Set in .bashrc only (a login shell without -i would not read it; bash reads it from .bash_profile only when asked to, as here).
        std::fs::write(home.join(".bash_profile"), "[ -f ~/.bashrc ] && . ~/.bashrc\n").unwrap();
        std::fs::write(home.join(".bashrc"), format!("[ -n \"$TERN_ENV_CAPTURE\" ] || exit 0\necho greeting\nsleep 20 &\nexport PATH=/sentinel/bin:$PATH GH_TOKEN=sentinel-secret SSH_AUTH_SOCK={}\n", sock.display())).unwrap();
        let run = |plugin: bool| -> String {
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.args(["--exact", "login_env::tests::recovery_child", "--nocapture"]).env_clear().env("TW_RECOVERY_CHILD", "1").env("HOME", &home).env("SHELL", "/bin/bash")
                .env("PATH", "/usr/bin:/bin").env("TERN_WINGMAN_HOME", home.join("tw")).env("TERN_WINGMAN_TESTING", "1").env("TERN_WINGMAN_LOGIN_SHELL_MS", "2000");
            if plugin { c.env("TERN_PLUGIN_DATA", home.join("plugin-data")); }
            String::from_utf8_lossy(&c.output().unwrap().stdout).lines().find(|l| l.starts_with("RESULT ")).unwrap_or("").to_string()
        };
        let began = std::time::Instant::now();
        let with = run(true);
        assert!(began.elapsed().as_secs() < 10, "a background job of a start-up file must not hold the capture: {:?}", began.elapsed());
        assert!(with.contains("PATH=/sentinel/bin:") && with.contains("GH=sentinel-secret") && with.contains(&format!("SOCK={}", sock.display())) && with.contains("GUARD=1") && with.contains("KEPT_SECRET=false"), "{with}");
        let without = run(false);
        assert!(without.contains("PATH=/usr/bin:/bin|GH=|SOCK=|GUARD=|"), "{without}");
        let _ = std::fs::remove_dir_all(&home);
    }
}
