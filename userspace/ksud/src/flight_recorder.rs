//! Opt-in, bounded observations. Global snapshot differences are correlations,
//! never proof that one module caused a change.
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const ROOT: &str = "/data/adb/ksu/flight-recorder";
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const MAX_EVENT_BYTES: usize = 64 * 1024;

pub fn enabled() -> bool {
    Path::new(ROOT).join("enabled").is_file()
}

fn prepare(root: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(root)?;
    fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

pub fn set_enabled(value: bool) -> Result<()> {
    ensure!(rustix::process::getuid().is_root(), "Root is required");
    let root = Path::new(ROOT);
    prepare(root)?;
    let marker = root.join("enabled");
    if value {
        OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(marker)?.sync_all()?;
        record("recorder_toggled", json!({"enabled": true}));
    } else if marker.exists() {
        fs::remove_file(marker)?;
    }
    Ok(())
}

pub fn clear() -> Result<()> {
    ensure!(rustix::process::getuid().is_root(), "Root is required");
    let root = Path::new(ROOT);
    for name in ["events.jsonl", "events.previous.jsonl"] {
        let p = root.join(name);
        if p.exists() {
            let _ = fs::remove_file(p);
        }
    }
    Ok(())
}

fn append(root: &Path, event: &Value) -> Result<()> {
    let mut line = serde_json::to_vec(event)?;
    ensure!(line.len() < MAX_EVENT_BYTES, "Observation is too large");
    line.push(b'\n');
    prepare(root)?;
    let lock = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(root.join("writer.lock"))?;
    lock.lock()?;
    let path = root.join("events.jsonl");
    if fs::metadata(&path).is_ok_and(|m| m.len() + line.len() as u64 > MAX_LOG_BYTES) {
        fs::rename(&path, root.join("events.previous.jsonl"))?;
    }
    let mut file = OpenOptions::new().create(true).append(true).mode(0o600).open(path)?;
    file.write_all(&line)?;
    file.flush()?;
    Ok(())
}

pub fn record(kind: &str, data: Value) {
    if !enabled() {
        return;
    }
    let boot = fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
    let event = json!({
        "schema": 1,
        "boot_id": boot.trim(),
        "unix_ms": SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis(),
        "kind": kind,
        "data": data
    });
    if let Err(error) = append(Path::new(ROOT), &event) {
        log::warn!("Flight Recorder could not write observation: {error:#}");
    }
}

#[derive(Default)]
pub struct Snapshot {
    mounts: BTreeSet<String>,
    processes: BTreeSet<String>,
    settings: BTreeMap<String, String>,
    errors: Vec<String>,
}

pub fn snapshot(stage: &str) -> Option<Snapshot> {
    if !enabled() {
        return None;
    }
    let mut result = Snapshot::default();
    match fs::read_to_string("/proc/self/mountinfo") {
        Ok(text) => {
            for line in text.lines().take(2048) {
                let columns: Vec<_> = line.split_whitespace().collect();
                if let Some((_, filesystem)) = line.split_once(" - ")
                    && columns.len() > 5
                {
                    result.mounts.insert(format!("{} {}", columns[4], filesystem));
                }
            }
        }
        Err(e) => result.errors.push(format!("mountinfo: {e}")),
    }
    match fs::read_dir("/proc") {
        Ok(entries) => {
            for entry in entries.flatten().take(8192) {
                let name = entry.file_name();
                if name.to_string_lossy().parse::<u32>().is_ok()
                    && let Ok(comm) = fs::read_to_string(entry.path().join("comm"))
                {
                    result.processes.insert(format!("{} {}", name.to_string_lossy(), comm.trim()));
                }
            }
        }
        Err(e) => result.errors.push(format!("proc: {e}")),
    }
    // Framework settings are not queried during early boot. Each query is bounded
    // by busybox timeout; no arbitrary app/user settings or command lines are logged.
    if stage == "boot-completed" {
        for key in ["window_animation_scale", "transition_animation_scale", "animator_duration_scale"] {
            let output = Command::new(crate::assets::BUSYBOX_PATH)
                .args(["timeout", "1", "/system/bin/settings", "get", "global", key])
                .output();
            match output {
                Ok(out) if out.status.success() => {
                    result.settings.insert(key.into(), String::from_utf8_lossy(&out.stdout).trim().into());
                }
                Ok(out) => result.errors.push(format!("settings {key}: {}", out.status)),
                Err(e) => result.errors.push(format!("settings {key}: {e}")),
            }
        }
    }
    Some(result)
}

pub fn finish_stage(stage: &str, before: Option<Snapshot>) {
    let Some(before) = before else { return };
    let Some(after) = snapshot(stage) else { return };
    let settings: Vec<_> = after.settings.iter()
        .filter(|(key, value)| before.settings.get(*key) != Some(*value))
        .map(|(key, value)| json!({"key": key, "before": before.settings.get(key), "after": value}))
        .collect();
    record("stage_observation", json!({
        "stage": stage,
        "attribution": "global_correlation_only",
        "mount_namespace": "daemon_current_namespace",
        "mounts_added": after.mounts.difference(&before.mounts).take(128).collect::<Vec<_>>(),
        "mounts_removed": before.mounts.difference(&after.mounts).take(128).collect::<Vec<_>>(),
        "processes_appeared": after.processes.difference(&before.processes).take(128).collect::<Vec<_>>(),
        "settings_changed": settings,
        "errors_before": before.errors,
        "errors_after": after.errors,
        "limits": "Snapshots miss short-lived processes, later asynchronous work, other mount namespaces and unselected settings; process PIDs may be reused. Differences are capped at 128 entries per category."
    }));
}

pub fn report() -> Result<()> {
    ensure!(rustix::process::getuid().is_root(), "Root is required");
    let path = Path::new(ROOT).join("events.jsonl");
    let mut events = Vec::new();
    let mut size_bytes = 0_u64;
    if path.exists() {
        let file = File::open(&path)?;
        size_bytes = file.metadata()?.len();
        ensure!(size_bytes <= MAX_LOG_BYTES, "Log exceeded size limit");
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                events.push(value);
            }
        }
    }
    println!("{}", serde_json::to_string(&json!({
        "enabled": enabled(),
        "size_bytes": size_bytes,
        "events": events,
        "limitations": [
            "Only script invocations through the instrumented daemon path are attributed to a module.",
            "Spawned PIDs and synchronous exit statuses are recorded, not a complete descendant-process tree.",
            "Stage snapshot differences are global correlations, not module attribution.",
            "Only three global animation settings are sampled, at boot-completed.",
            "No filesystem-write tracing, rollback or tamper resistance against root.",
            "Current log is capped at 2 MiB; one previous segment is retained."
        ]
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_parseable_events_and_rotates() {
        let temp = tempfile::tempdir().unwrap();
        append(temp.path(), &json!({"kind": "test", "data": "one"})).unwrap();
        let event: Value = serde_json::from_str(fs::read_to_string(temp.path().join("events.jsonl")).unwrap().trim()).unwrap();
        assert_eq!(event["kind"], "test");
        let file = OpenOptions::new().write(true).open(temp.path().join("events.jsonl")).unwrap();
        file.set_len(MAX_LOG_BYTES).unwrap();
        append(temp.path(), &json!({"kind": "after_rotation"})).unwrap();
        assert!(temp.path().join("events.previous.jsonl").exists());
        assert!(fs::metadata(temp.path().join("events.jsonl")).unwrap().len() < 1024);
    }

    #[test]
    fn rejects_oversized_event_without_creating_log() {
        let temp = tempfile::tempdir().unwrap();
        assert!(append(temp.path(), &json!({"data": "x".repeat(MAX_EVENT_BYTES)})).is_err());
        assert!(!temp.path().join("events.jsonl").exists());
    }

    #[test]
    fn concurrent_writers_preserve_complete_json_lines() {
        let temp = tempfile::tempdir().unwrap();
        let workers: Vec<_> = (0..8).map(|writer| {
            let path = temp.path().to_path_buf();
            std::thread::spawn(move || {
                for sequence in 0..50 {
                    append(&path, &json!({"writer": writer, "sequence": sequence})).unwrap();
                }
            })
        }).collect();
        for worker in workers {
            worker.join().unwrap();
        }
        let text = fs::read_to_string(temp.path().join("events.jsonl")).unwrap();
        assert_eq!(text.lines().count(), 400);
        for line in text.lines() {
            assert!(serde_json::from_str::<Value>(line).is_ok());
        }
    }

    #[test]
    fn storage_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        append(temp.path(), &json!({"kind": "test"})).unwrap();
        assert_eq!(fs::metadata(temp.path()).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(temp.path().join("events.jsonl")).unwrap().permissions().mode() & 0o777, 0o600);
    }
}
