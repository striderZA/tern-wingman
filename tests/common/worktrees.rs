//! Git in a test world: run with the test environment (identity and no global config), panicking on failure.
use std::path::Path;
pub fn git(cwd: &Path, a: &[&str]) -> Result<String, String> {
    let o = std::process::Command::new("git").args(a).current_dir(cwd).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { let err = String::from_utf8_lossy(&o.stderr).trim().to_string(); Err(if err.is_empty() { format!("exit {} with nothing on stderr", o.status) } else { err }) }
}
