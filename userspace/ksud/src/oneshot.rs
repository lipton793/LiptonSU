#![allow(clippy::all, clippy::pedantic, clippy::nursery)]
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const ONESHOT_DIR: &str = "/data/adb/ksu/oneshot";
const STATE_FILE: &str = "/data/adb/ksu/oneshot/state.json";

const KSU_APP_PROFILE_VER: u32 = 4;
const FLAG_KSU_NO_NEW_PRIVS: u64 = 1 << 0;
const FLAG_KSU_ONE_SHOT: u64 = 1 << 1;

fn now_u64() -> u64 {
    crate::workbench::now_ms() as u64
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OneShotGrant {
    pub uid: i32,
    pub package: String,
    pub granted_unix_ms: u64,
    pub expires_unix_ms: u64,
    pub status: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct OneShotStore {
    pub active: Vec<OneShotGrant>,
    pub history: Vec<OneShotGrant>,
}

fn ensure_dir() -> Result<()> {
    crate::workbench::private_dir(Path::new(ONESHOT_DIR))
}

fn load_store() -> OneShotStore {
    let p = Path::new(STATE_FILE);
    if !p.exists() {
        return OneShotStore::default();
    }
    crate::workbench::load::<OneShotStore>(p).unwrap_or_default()
}

fn save_store(mut store: OneShotStore) -> Result<()> {
    ensure_dir()?;
    if store.history.len() > 30 {
        let drop_n = store.history.len() - 30;
        store.history.drain(0..drop_n);
    }
    crate::workbench::atomic(Path::new(STATE_FILE), &serde_json::to_value(&store)?)
}

fn apply_kernel_profile(uid: i32, package: &str, allow_su: bool, one_shot: bool) -> Result<()> {
    let mut profile = crate::ksucalls::new_profile(package, uid)?;
    profile.version = KSU_APP_PROFILE_VER;
    profile.allow_su = allow_su;

    if allow_su {
        profile.__bindgen_anon_1.rp_config.use_default = false;
        let rp = unsafe { &mut profile.__bindgen_anon_1.rp_config.profile };
        rp.uid = 0;
        rp.gid = 0;
        rp.groups_count = 1;
        rp.groups[0] = 0;
        let full_caps: u64 = 0x0000_01ff_ffff_ffff;
        rp.capabilities.effective = full_caps;
        rp.capabilities.permitted = full_caps;
        rp.capabilities.inheritable = 0;
        crate::ksucalls::write_c_str(&mut rp.selinux_domain, "u:r:su:s0")?;
        rp.namespaces = 0;
        rp.flags = FLAG_KSU_NO_NEW_PRIVS | if one_shot { FLAG_KSU_ONE_SHOT } else { 0 };
    } else {
        profile.__bindgen_anon_1.nrp_config.use_default = true;
        unsafe {
            profile.__bindgen_anon_1.nrp_config.profile.umount_modules = true;
        }
    }

    crate::ksucalls::set_app_profile(&profile).context("Failed to update kernel app_profile")
}

fn is_uid_currently_allowed(package: &str, uid: i32) -> bool {
    crate::ksucalls::get_app_profile(package, uid)
        .ok()
        .flatten()
        .is_some_and(|p| p.allow_su)
}

fn reconcile_store() -> Result<OneShotStore> {
    let mut store = load_store();
    let now = now_u64();
    let mut remaining = Vec::new();
    let mut changed = false;

    for mut g in store.active.into_iter() {
        let still_in_kernel = is_uid_currently_allowed(&g.package, g.uid);
        if !still_in_kernel {
            g.status = "consumed".to_string();
            store.history.push(g);
            changed = true;
        } else if now >= g.expires_unix_ms {
            let _ = apply_kernel_profile(g.uid, &g.package, false, false);
            g.status = "expired".to_string();
            store.history.push(g);
            changed = true;
        } else {
            remaining.push(g);
        }
    }
    store.active = remaining;
    if changed {
        save_store(store.clone())?;
    }
    Ok(store)
}

pub fn grant_from_file(file: &Path) -> Result<Value> {
    let raw = fs::read_to_string(file).context("Failed to read oneshot payload")?;
    let v: Value = serde_json::from_str(&raw).context("Invalid oneshot JSON")?;
    let uid = v
        .get("uid")
        .and_then(Value::as_i64)
        .context("Missing uid")? as i32;
    let package = v
        .get("package")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let ttl_secs = v
        .get("ttl_secs")
        .and_then(Value::as_u64)
        .unwrap_or(300)
        .clamp(15, 3600);

    if uid < 2000 || package.is_empty() || package.len() >= 255 {
        bail!("Invalid target application UID or package name");
    }

    apply_kernel_profile(uid, &package, true, true)?;

    let now = now_u64();
    let expires = now + ttl_secs * 1000;
    let mut store = reconcile_store().unwrap_or_default();
    store.active.retain(|g| g.uid != uid);
    store.active.push(OneShotGrant {
        uid,
        package: package.clone(),
        granted_unix_ms: now,
        expires_unix_ms: expires,
        status: "active".to_string(),
    });
    save_store(store)?;

    let _ = crate::workbench::event(
        "oneshot_root_granted",
        json!({"uid": uid, "package": package, "ttl_secs": ttl_secs}),
    );

    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(crate::defs::DAEMON_PATH));
    let mut cmd = Command::new(exe);
    cmd.args([
        "workbench",
        "oneshot-guard",
        &uid.to_string(),
        &expires.to_string(),
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            for fd in 3..256 {
                libc::close(fd);
            }
            Ok(())
        });
    }
    let _ = cmd.spawn();

    status()
}

pub fn revoke(uid: i32) -> Result<Value> {
    let mut store = load_store();
    let mut pkg = format!("uid:{uid}");
    let mut revoked_any = false;
    let mut keep = Vec::new();
    for mut g in store.active.into_iter() {
        if g.uid == uid {
            pkg = g.package.clone();
            g.status = "revoked".to_string();
            store.history.push(g);
            revoked_any = true;
        } else {
            keep.push(g);
        }
    }
    store.active = keep;
    let _ = apply_kernel_profile(uid, &pkg, false, false);
    if revoked_any {
        save_store(store)?;
        let _ = crate::workbench::event("oneshot_root_revoked", json!({"uid": uid, "package": pkg}));
    }
    status()
}

pub fn run_guard_blocking(uid: i32, expires_unix_ms: u64) -> Result<()> {
    let pkg = load_store()
        .active
        .into_iter()
        .find(|g| g.uid == uid)
        .map(|g| g.package)
        .unwrap_or_default();
    loop {
        let now = now_u64();
        if !is_uid_currently_allowed(&pkg, uid) || now >= expires_unix_ms {
            let _ = reconcile_store();
            return Ok(());
        }
        thread::sleep(Duration::from_secs(2));
    }
}

pub fn list_candidate_apps() -> Vec<Value> {
    let mut apps: Vec<(String, i32, bool)> = Vec::new();
    let Ok(txt) = fs::read_to_string("/data/system/packages.list") else {
        return Vec::new();
    };
    for line in txt.lines() {
        let mut parts = line.split_whitespace();
        let Some(pkg) = parts.next() else { continue };
        let Some(uid_str) = parts.next() else { continue };
        let Ok(uid) = uid_str.parse::<i32>() else { continue };
        if uid < 10000 || pkg == "org.liptonkernel.su" {
            continue;
        }
        let has_root = is_uid_currently_allowed(pkg, uid);
        apps.push((pkg.to_string(), uid, has_root));
    }
    apps.sort_by(|a, b| a.0.cmp(&b.0));
    apps.into_iter()
        .map(|(pkg, uid, has_root)| json!({"package": pkg, "uid": uid, "has_root": has_root}))
        .collect()
}

pub fn status() -> Result<Value> {
    let store = reconcile_store()?;
    let mut hist = store.history;
    hist.reverse();
    hist.truncate(12);
    Ok(json!({
        "active": store.active,
        "history": hist,
    }))
}
