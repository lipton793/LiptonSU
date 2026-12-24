//! Managed operations only. No shell execution, ambient module sandbox claim,
//! or automatic arbitrary-root rollback is provided by this workbench.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const ROOT: &str = "/data/adb/ksu/workbench";
pub const MAX_JSON: usize = 1024 * 1024;
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn id() -> String {
    format!("{}-{}-{}", SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(),
        std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed))
}

pub fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis()
}

pub fn same_binary(left: &Path, right: &Path) -> bool {
    let compare = || -> Result<bool> {
        let mut left = File::open(left)?;
        let mut right = File::open(right)?;
        ensure!(left.metadata()?.is_file() && right.metadata()?.is_file(), "Not executable files");
        if left.metadata()?.len() != right.metadata()?.len() { return Ok(false); }
        let mut a = [0_u8; 65536];
        let mut b = [0_u8; 65536];
        loop {
            let count = left.read(&mut a)?;
            if count == 0 { return Ok(right.read(&mut b[..1])? == 0); }
            right.read_exact(&mut b[..count])?;
            if a[..count] != b[..count] { return Ok(false); }
        }
    };
    compare().unwrap_or(false)
}

pub fn boot_daemon_ready() -> bool {
    let daemon = Path::new("/data/adb/lsud");
    if !fs::metadata(daemon).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0) {
        return false;
    }
    #[cfg(target_os = "android")]
    if !crate::restorecon::lgetfilecon(daemon).is_ok_and(|context| context.trim_end_matches('\0') == crate::restorecon::KSU_CON) {
        return false;
    }
    std::env::current_exe().is_ok_and(|current| same_binary(&current, daemon))
}

pub fn valid_id(value: &str) -> Result<()> {
    ensure!(!value.is_empty() && value.len() <= 96
        && value.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'), "Invalid identifier");
    Ok(())
}

pub fn private_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path)?;
    ensure!(!fs::symlink_metadata(path)?.file_type().is_symlink(), "Symlink directory refused");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

pub fn load<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T> {
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(path)?;
    ensure!(file.metadata()?.len() <= MAX_JSON as u64, "JSON file too large");
    let mut bytes = Vec::new();
    file.take(MAX_JSON as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_JSON, "JSON file too large");
    Ok(serde_json::from_slice(&bytes)?)
}

pub fn atomic<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    ensure!(bytes.len() <= MAX_JSON, "JSON file too large");
    let parent = path.parent().ok_or_else(|| anyhow::anyhow!("No parent"))?;
    private_dir(parent)?;
    let temporary = parent.join(format!(".{}.tmp", id()));
    let mut file = OpenOptions::new().create_new(true).write(true).mode(0o600).open(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    fs::rename(&temporary, path)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}

pub fn remove_durable(path: &Path) -> Result<()> {
    fs::remove_file(path)?;
    File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}

pub fn lock(root: &Path) -> Result<File> {
    use std::os::unix::io::AsRawFd;
    private_dir(root)?;
    let file = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600)
        .custom_flags(libc::O_NOFOLLOW).open(root.join("operations.lock"))?;
    let fd = file.as_raw_fd();
    for _ in 0..60 {
        if unsafe { libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(file);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    anyhow::bail!("Workbench lock busy; retry in a moment")
}

pub fn boot_id() -> Result<String> {
    Ok(fs::read_to_string("/proc/sys/kernel/random/boot_id")?.trim().to_string())
}

pub fn root() -> Result<PathBuf> {
    ensure!(unsafe { libc::geteuid() } == 0, "Root required");
    let root = PathBuf::from(ROOT);
    private_dir(&root)?;
    Ok(root)
}

pub fn event(kind: &str, data: Value) -> Result<()> {
    crate::flight_recorder::record("workbench_event", json!({"kind": kind, "data": data}));
    let root = Path::new(ROOT).join("events");
    private_dir(&root)?;
    let guard = lock(&root)?;
    let mut paths: Vec<_> = fs::read_dir(&root)?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
    paths.sort();
    // Bounded metadata history; session undo records are retained separately.
    while paths.len() >= 256 {
        remove_durable(&paths.remove(0))?;
    }
    let result = atomic(&root.join(format!("{}.json", id())), &json!({
        "kind": kind, "unix_ms": now_ms(), "boot_id": boot_id().unwrap_or_default(), "data": data
    }));
    drop(guard);
    result
}

pub fn output(value: &Value) -> Result<()> {
    println!("{}", serde_json::to_string(value)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_cannot_escape_storage() {
        for value in ["", "..", "a/b", "/tmp", "a.b", "x\n"] { assert!(valid_id(value).is_err()); }
        assert!(valid_id("games-1").is_ok());
    }
    #[test]
    fn durable_json_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("state.json");
        atomic(&p, &json!({"state": 1})).unwrap();
        atomic(&p, &json!({"state": 2})).unwrap();
        assert_eq!(load::<Value>(&p).unwrap()["state"], 2);
    }
    #[test]
    fn daemon_identity_checks_contents_not_just_name_or_length() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        fs::write(&a, "one").unwrap();
        fs::write(&b, "one").unwrap();
        assert!(same_binary(&a, &b));
        fs::write(&b, "two").unwrap();
        assert!(!same_binary(&a, &b));
        assert!(!same_binary(&a, &dir.path().join("missing")));
    }
}
