//! Git in a test world: run with the test environment (identity and no global config), panicking on failure.
use std::path::Path;
pub fn git(cwd: &Path, a: &[&str]) -> Result<String, String> {
    let o = std::process::Command::new("git").args(a).current_dir(cwd).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { let err = String::from_utf8_lossy(&o.stderr).trim().to_string(); Err(if err.is_empty() { format!("exit {} with nothing on stderr", o.status) } else { err }) }
}
use tw_flow::json::*;
use std::path::PathBuf;
use tw_core::tern::cli::{err, TernRes};
/// The repo a folder belongs to: a checkout's own folder, or the main checkout of a linked worktree.
fn repo_of(cwd: &Path) -> PathBuf {
    let dirs = git(cwd, &["rev-parse", "--path-format=absolute", "--git-dir", "--git-common-dir", "--show-toplevel"]).unwrap_or_default();
    let l: Vec<&str> = dirs.lines().collect();
    if l.len() < 3 { return cwd.to_path_buf(); }
    if l[0] == l[1] { PathBuf::from(l[2]) } else { PathBuf::from(l[1]).parent().map(|p| p.to_path_buf()).unwrap_or_default() }
}
fn workspace_for(st: &mut Value, cwd: &str, label: &str, worktree: Value) -> Value {
    let made = super::peer::FakePeer::make_workspace(st, cwd, label, worktree);
    json!({ "workspace": made.0, "tab": made.1, "root_pane": made.2 })
}
/// The worktree operations of the Tern plugin, on the fake's state: git does the work, in the test's own folders.
pub fn op(st: &mut Value, op: &str, req: &Value) -> TernRes<Value> {
    match op {
        "worktree.create" => {
            let cwd = PathBuf::from(req.s("cwd"));
            let branch = req.s("branch").to_string();
            let base = if req.s("base").is_empty() { "HEAD".to_string() } else { req.s("base").to_string() };
            let root = repo_of(&cwd);
            let safe: String = branch.chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' }).collect();
            let dest = tw_flow::store::files::data_dir().join("worktrees").join(root.file_name().unwrap_or_default()).join(safe);
            let ds = dest.display().to_string();
            let rs = root.display().to_string();
            let exists = git(&root, &["rev-parse", "--verify", &format!("refs/heads/{branch}")]).is_ok();
            let r = if exists { git(&root, &["worktree", "add", &ds, &branch]) } else { git(&root, &["worktree", "add", "-b", &branch, &ds, &base]) };
            if let Err(e) = r { return Err(err("worktree_create_failed", e)); }
            if !st.arr("workspaces").iter().any(|w| w.s("cwd") == rs) { workspace_for(st, &rs, root.file_name().and_then(|x| x.to_str()).unwrap_or(""), Value::Null); }
            let mut made = workspace_for(st, &ds, req.s("label"), json!({ "checkout_path": ds, "repo_root": rs, "is_linked_worktree": true }));
            made["worktree"] = json!({ "path": ds, "branch": branch, "open_workspace_id": made.at("workspace").at("workspace_id") });
            Ok(made)
        }
        "worktree.open" => {
            let dest = req.s("path").to_string();
            if let Some(w) = st.arr("workspaces").iter().find(|x| x.s("cwd") == dest).cloned() {
                let p = st.arr("panes").iter().find(|p| p.at("workspace_id") == w.at("workspace_id")).cloned().unwrap_or(Value::Null);
                return Ok(json!({ "workspace": w, "root_pane": p, "already_open": true }));
            }
            let root = repo_of(Path::new(&dest)).display().to_string();
            let mut made = workspace_for(st, &dest, req.s("label"), json!({ "checkout_path": dest, "repo_root": root, "is_linked_worktree": true }));
            made["already_open"] = json!(false);
            Ok(made)
        }
        "worktree.remove" => {
            let wid = req.s("workspace_id").to_string();
            let Some(w) = st.arr("workspaces").iter().find(|x| x.s("workspace_id") == wid).cloned().filter(|w| w.at("worktree").b("is_linked_worktree")) else { return Err(err("workspace_not_found", "not a linked worktree workspace")) };
            let mut a = vec!["worktree", "remove"]; if req.b("force") { a.push("--force"); } a.push(w.at("worktree").s("checkout_path"));
            if let Err(e) = git(Path::new(w.at("worktree").s("repo_root")), &a) { return Err(err("worktree_remove_failed", e)); }
            let arr = |v: &mut Value, k: &str| v[k].as_array_mut().unwrap().retain(|x| x.s("workspace_id") != wid);
            arr(st, "workspaces"); arr(st, "panes");
            st["tabs"].as_array_mut().unwrap().retain(|t| t.s("workspace_id") != wid);
            Ok(json!({ "ok": true }))
        }
        _ => Err(err("unknown_op", format!("fake Tern does not know: {op}"))),
    }
}
