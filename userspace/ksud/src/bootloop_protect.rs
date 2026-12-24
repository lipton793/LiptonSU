#![allow(clippy::all, clippy::pedantic, clippy::nursery)]
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const ROOT_DIR: &str = "/data/adb/ksu/bootloop_protect";
const CONFIG_FILE: &str = "/data/adb/ksu/bootloop_protect/config.json";
const STATE_FILE: &str = "/data/adb/ksu/bootloop_protect/state.json";
const QUARANTINE_FILE: &str = "/data/adb/ksu/bootloop_protect/quarantine.json";
const BREADCRUMB_FILE: &str = "/data/adb/ksu/bootloop_protect/running_script";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootDecision {
    Continue,
    Quarantined,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootloopConfig {
    pub enabled: bool,
    pub max_failed_boots: u32,
    pub boot_timeout_secs: u64,
    /// "smart" (isolate script-crash culprit or recently modified modules first, then all) or "disable_all"
    pub mode: String,
    #[serde(default)]
    pub whitelist: Vec<String>,
}

impl Default for BootloopConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_failed_boots: 3,
            boot_timeout_secs: 120,
            mode: "smart".to_string(),
            whitelist: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BootloopState {
    pub pending_boots: u32,
    pub smart_attempted: bool,
    pub last_good_unix_ms: u64,
    pub last_good_modules: Vec<String>,
    pub last_event: String,
    pub last_event_unix_ms: u64,
    pub last_boot_id: String,
    pub recovery_boot_active: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuarantineRecord {
    pub active: bool,
    pub reason: String,
    pub unix_ms: u64,
    pub modules: Vec<String>,
    pub culprit: Option<String>,
}

fn ensure_dir() -> Result<()> {
    crate::workbench::private_dir(Path::new(ROOT_DIR))
}

pub fn load_config() -> BootloopConfig {
    let p = Path::new(CONFIG_FILE);
    if !p.exists() {
        return BootloopConfig::default();
    }
    crate::workbench::load::<BootloopConfig>(p).unwrap_or_default()
}

pub fn save_config(mut cfg: BootloopConfig) -> Result<Value> {
    ensure_dir()?;
    cfg.max_failed_boots = cfg.max_failed_boots.clamp(2, 6);
    cfg.boot_timeout_secs = cfg.boot_timeout_secs.clamp(45, 360);
    if cfg.mode != "smart" && cfg.mode != "disable_all" {
        cfg.mode = "smart".to_string();
    }
    crate::workbench::atomic(Path::new(CONFIG_FILE), &serde_json::to_value(&cfg)?)?;
    let _ = crate::workbench::event("bootloop_protect_config", serde_json::to_value(&cfg)?);
    status()
}

pub fn configure_from_file(file: &Path) -> Result<Value> {
    let raw = fs::read_to_string(file).context("Failed to read bootloop config payload")?;
    let incoming: Value = serde_json::from_str(&raw).context("Invalid bootloop config JSON")?;
    let mut cfg = load_config();
    if let Some(b) = incoming.get("enabled").and_then(Value::as_bool) {
        cfg.enabled = b;
    }
    if let Some(n) = incoming.get("max_failed_boots").and_then(Value::as_u64) {
        cfg.max_failed_boots = n as u32;
    }
    if let Some(t) = incoming.get("boot_timeout_secs").and_then(Value::as_u64) {
        cfg.boot_timeout_secs = t;
    }
    if let Some(m) = incoming.get("mode").and_then(Value::as_str) {
        cfg.mode = m.to_string();
    }
    if let Some(arr) = incoming.get("whitelist").and_then(Value::as_array) {
        cfg.whitelist = arr
            .iter()
            .filter_map(Value::as_str)
            .filter(|s| crate::workbench::valid_id(s).is_ok())
            .map(ToString::to_string)
            .collect();
    }
    save_config(cfg)
}

fn load_state() -> BootloopState {
    let p = Path::new(STATE_FILE);
    if !p.exists() {
        return BootloopState::default();
    }
    crate::workbench::load::<BootloopState>(p).unwrap_or_default()
}

fn save_state(st: &BootloopState) -> Result<()> {
    ensure_dir()?;
    crate::workbench::atomic(Path::new(STATE_FILE), &serde_json::to_value(st)?)
}

fn load_quarantine() -> QuarantineRecord {
    let p = Path::new(QUARANTINE_FILE);
    if !p.exists() {
        return QuarantineRecord::default();
    }
    crate::workbench::load::<QuarantineRecord>(p).unwrap_or_default()
}

fn save_quarantine(q: &QuarantineRecord) -> Result<()> {
    ensure_dir()?;
    crate::workbench::atomic(Path::new(QUARANTINE_FILE), &serde_json::to_value(q)?)
}

fn active_enabled_modules() -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let dir = Path::new(crate::defs::MODULE_DIR);
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_dir() {
            continue;
        }
        let path = entry.path();
        if !path.join("module.prop").is_file() {
            continue;
        }
        if path.join(crate::defs::DISABLE_FILE_NAME).exists()
            || path.join(crate::defs::REMOVE_FILE_NAME).exists()
        {
            continue;
        }
        let Some(id) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let mtime_ms = fs::metadata(path.join("module.prop"))
            .or_else(|_| fs::metadata(&path))
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        out.push((id.to_string(), mtime_ms));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn disable_modules(ids: &[String], reason: &str, culprit: Option<String>) -> Result<Vec<String>> {
    let mut disabled = Vec::new();
    let base = Path::new(crate::defs::MODULE_DIR);
    for id in ids {
        let mod_dir = base.join(id);
        if !mod_dir.is_dir() {
            continue;
        }
        let flag = mod_dir.join(crate::defs::DISABLE_FILE_NAME);
        if !flag.exists() {
            if let Ok(f) = OpenOptions::new().create(true).write(true).truncate(true).open(&flag) {
                let _ = f.sync_all();
                disabled.push(id.clone());
            }
        }
    }
    if !disabled.is_empty() {
        let mut q = load_quarantine();
        let mut combined: BTreeSet<String> = if q.active {
            q.modules.into_iter().collect()
        } else {
            BTreeSet::new()
        };
        for m in &disabled {
            combined.insert(m.clone());
        }
        q = QuarantineRecord {
            active: true,
            reason: reason.to_string(),
            unix_ms: (crate::workbench::now_ms() as u64),
            modules: combined.into_iter().collect(),
            culprit: culprit.clone().or(q.culprit),
        };
        save_quarantine(&q)?;
        crate::flight_recorder::record(
            "bootloop_quarantine",
            json!({"reason": reason, "disabled": disabled, "culprit": culprit}),
        );
        let _ = crate::workbench::event(
            "bootloop_quarantine",
            json!({"reason": reason, "disabled": disabled, "culprit": culprit}),
        );
    }
    Ok(disabled)
}

fn is_kernel_rescue_active() -> bool {
    if let Ok(cmd) = fs::read_to_string("/proc/cmdline")
        && (cmd.contains("lipton_rescue=1") || cmd.contains("androidboot.safe_mode=1"))
    {
        return true;
    }
    false
}

/// Write durable script breadcrumb right before running a blocking boot script for a module.
pub fn begin_script(module_id: &str, stage: &str) {
    if ensure_dir().is_err() {
        return;
    }
    if let Ok(mut f) = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(BREADCRUMB_FILE)
    {
        let _ = write!(f, "{module_id}:{stage}");
        let _ = f.sync_all();
    }
}

/// Clear script breadcrumb right after the module script returns normally.
pub fn end_script() {
    let _ = fs::remove_file(BREADCRUMB_FILE);
}

fn read_and_clear_breadcrumb() -> Option<(String, String)> {
    let p = Path::new(BREADCRUMB_FILE);
    let raw = fs::read_to_string(p).ok()?;
    let _ = fs::remove_file(p);
    let (id, stage) = raw.trim().split_once(':')?;
    if crate::workbench::valid_id(id).is_ok() {
        Some((id.to_string(), stage.to_string()))
    } else {
        None
    }
}

/// Runs in `on_post_fs_data` AFTER `module_sets::boot()` and `safe_mode` check,
/// BEFORE mounting modules or running module scripts. Never conflicts with Safe Mode, LRM, or Module Sets.
pub fn on_post_fs_data(safe_mode: bool) -> Result<BootDecision> {
    ensure_dir()?;
    let cfg = load_config();
    let mut st = load_state();
    let boot_id = crate::workbench::boot_id().unwrap_or_default();
    st.recovery_boot_active = false;

    // Defer cleanly to hardware Safe Mode, Lipton Rescue Mode, or active Module Set recovery
    if safe_mode || is_kernel_rescue_active() || !crate::module_sets::execution_allowed() {
        let _ = read_and_clear_breadcrumb();
        st.pending_boots = 0;
        st.smart_attempted = false;
        st.last_event = "deferred_to_system_rescue".to_string();
        st.last_event_unix_ms = (crate::workbench::now_ms() as u64);
        st.last_boot_id = boot_id;
        let _ = save_state(&st);
        return Ok(BootDecision::Continue);
    }

    if !cfg.enabled {
        let _ = read_and_clear_breadcrumb();
        st.pending_boots = 0;
        let _ = save_state(&st);
        return Ok(BootDecision::Continue);
    }

    let enabled = active_enabled_modules();
    if enabled.is_empty() {
        let _ = read_and_clear_breadcrumb();
        st.pending_boots = 0;
        st.smart_attempted = false;
        st.last_boot_id = boot_id;
        let _ = save_state(&st);
        return Ok(BootDecision::Continue);
    }

    let whitelist: BTreeSet<&str> = cfg.whitelist.iter().map(String::as_str).collect();

    // Layer 1: Surgical single-culprit isolation if previous boot died mid-script
    if cfg.mode == "smart"
        && let Some((culprit_id, stage)) = read_and_clear_breadcrumb()
        && !whitelist.contains(culprit_id.as_str())
        && enabled.iter().any(|(id, _)| id == &culprit_id)
    {
        let reason = format!("script_crash:{stage}");
        let disabled = disable_modules(std::slice::from_ref(&culprit_id), &reason, Some(culprit_id.clone()))?;
        if !disabled.is_empty() {
            st.last_event = format!("isolated_culprit:{culprit_id}");
            st.last_event_unix_ms = (crate::workbench::now_ms() as u64);
            st.last_boot_id = boot_id;
            // Keep counting in case another module also crashes, but give the remaining set a chance
            st.pending_boots = st.pending_boots.saturating_add(1);
            save_state(&st)?;
            let _ = crate::module::regenerate_preinit_rc();
            return Ok(BootDecision::Continue);
        }
    } else {
        let _ = read_and_clear_breadcrumb();
    }

    // Layer 2: Consecutive uncompleted boot counter
    if st.last_boot_id != boot_id {
        st.pending_boots = st.pending_boots.saturating_add(1);
        st.last_boot_id = boot_id;
    }

    if st.pending_boots >= cfg.max_failed_boots {
        let good_set: BTreeSet<&str> = st.last_good_modules.iter().map(String::as_str).collect();
        let all_candidates: Vec<String> = enabled
            .iter()
            .map(|(id, _)| id.clone())
            .filter(|id| !whitelist.contains(id.as_str()))
            .collect();

        let (targets, reason) = if cfg.mode == "smart" && !st.smart_attempted && st.last_good_unix_ms > 0 {
            let recent: Vec<String> = enabled
                .iter()
                .filter(|(id, mtime)| {
                    !whitelist.contains(id.as_str())
                        && (!good_set.contains(id.as_str()) || *mtime > st.last_good_unix_ms)
                })
                .map(|(id, _)| id.clone())
                .collect();
            if !recent.is_empty() && recent.len() < all_candidates.len() {
                st.smart_attempted = true;
                (recent, "smart_recent_modules")
            } else {
                st.smart_attempted = false;
                (all_candidates, "threshold_all_modules")
            }
        } else {
            st.smart_attempted = false;
            (all_candidates, "threshold_all_modules")
        };

        let _ = disable_modules(&targets, reason, None)?;
        st.pending_boots = 0;
        st.recovery_boot_active = true;
        st.last_event = format!("quarantined:{reason}");
        st.last_event_unix_ms = (crate::workbench::now_ms() as u64);
        save_state(&st)?;
        return Ok(BootDecision::Quarantined);
    }

    save_state(&st)?;
    Ok(BootDecision::Continue)
}

/// Spawned in `on_services` as a detached background process to guard against Zygote / SystemUI boot hangs.
pub fn spawn_service_watchdog() {
    let cfg = load_config();
    let st = load_state();
    if !cfg.enabled || st.recovery_boot_active || crate::utils::is_safe_mode() {
        return;
    }
    if active_enabled_modules().is_empty() {
        return;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(crate::defs::DAEMON_PATH));
    let _ = Command::new(exe)
        .args(["workbench", "bootloop-watchdog"])
        .stdin( std::process::Stdio::null() )
        .stdout( std::process::Stdio::null() )
        .stderr( std::process::Stdio::null() )
        .spawn();
}

fn get_prop(name: &str) -> String {
    Command::new("getprop")
        .arg(name)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

pub fn run_watchdog_blocking() -> Result<()> {
    let cfg = load_config();
    if !cfg.enabled {
        return Ok(());
    }
    let start = Instant::now();
    let deadline = Duration::from_secs(cfg.boot_timeout_secs.clamp(45, 360));

    while start.elapsed() < deadline {
        if get_prop("sys.boot_completed") == "1" {
            // Confirm Zygote / SystemUI stay alive for 10s without an instant crash-loop
            thread::sleep(Duration::from_secs(10));
            let zygote = get_prop("init.svc.zygote");
            if get_prop("sys.boot_completed") == "1" && (zygote.is_empty() || zygote == "running") {
                mark_boot_healthy()?;
                return Ok(());
            }
        }
        thread::sleep(Duration::from_secs(2));
    }

    // Timeout expired while stuck before boot_completed! Quarantine and trigger clean reboot.
    let whitelist: BTreeSet<&str> = cfg.whitelist.iter().map(String::as_str).collect();
    let enabled = active_enabled_modules();
    let targets: Vec<String> = enabled
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| !whitelist.contains(id.as_str()))
        .collect();

    if !targets.is_empty() {
        let _ = disable_modules(&targets, "boot_timeout_watchdog", None);
        let mut st = load_state();
        st.pending_boots = 0;
        st.smart_attempted = false;
        st.recovery_boot_active = true;
        st.last_event = "watchdog_timeout_reboot".to_string();
        st.last_event_unix_ms = (crate::workbench::now_ms() as u64);
        let _ = save_state(&st);
        let _ = crate::module::regenerate_preinit_rc();
        unsafe { libc::sync() };
        let _ = Command::new("setprop")
            .args(["sys.powerctl", "reboot,bootloop_protect"])
            .status();
    }
    Ok(())
}

pub fn mark_boot_healthy() -> Result<()> {
    ensure_dir()?;
    end_script();
    let mut st = load_state();
    st.pending_boots = 0;
    st.smart_attempted = false;
    st.recovery_boot_active = false;
    st.last_good_unix_ms = (crate::workbench::now_ms() as u64);
    st.last_good_modules = active_enabled_modules().into_iter().map(|(id, _)| id).collect();
    if st.last_event.is_empty() {
        st.last_event = "healthy".to_string();
        st.last_event_unix_ms = st.last_good_unix_ms;
    }
    save_state(&st)
}

pub fn restore_quarantined() -> Result<Value> {
    ensure_dir()?;
    let q = load_quarantine();
    if !q.active || q.modules.is_empty() {
        bail!("No quarantined modules to restore");
    }
    let base = Path::new(crate::defs::MODULE_DIR);
    let mut restored = Vec::new();
    for id in &q.modules {
        // Keep known single-script culprit disabled unless there was only 1 module, or restore all?
        // User explicitly tapped Restore: re-enable every module in the quarantine set cleanly.
        let flag = base.join(id).join(crate::defs::DISABLE_FILE_NAME);
        if flag.exists() && fs::remove_file(&flag).is_ok() {
            restored.push(id.clone());
        }
    }
    save_quarantine(&QuarantineRecord::default())?;
    let mut st = load_state();
    st.pending_boots = 0;
    st.smart_attempted = false;
    st.recovery_boot_active = false;
    st.last_event = "quarantine_restored".to_string();
    st.last_event_unix_ms = (crate::workbench::now_ms() as u64);
    save_state(&st)?;
    let _ = crate::module::regenerate_preinit_rc();
    let _ = crate::workbench::event("bootloop_restore", json!({"restored": restored}));
    status()
}

pub fn clear_quarantine() -> Result<Value> {
    ensure_dir()?;
    save_quarantine(&QuarantineRecord::default())?;
    let mut st = load_state();
    st.pending_boots = 0;
    st.smart_attempted = false;
    st.recovery_boot_active = false;
    save_state(&st)?;
    status()
}

pub fn status() -> Result<Value> {
    let cfg = load_config();
    let st = load_state();
    let q = load_quarantine();
    Ok(json!({
        "config": cfg,
        "state": st,
        "quarantine": q,
        "active_modules_count": active_enabled_modules().len(),
    }))
}
