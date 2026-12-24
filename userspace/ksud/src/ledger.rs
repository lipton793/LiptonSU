use crate::{workbench as wb, lease::{self, Task, Operation}};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub task: Task,
    pub caller_uid: u32,
    pub boot_id: String,
    pub state: String,
    pub started_unix_ms: u128,
    pub finished_unix_ms: Option<u128>,
    pub before: BTreeMap<String, Option<String>>,
    pub after: Option<BTreeMap<String, Option<String>>>,
    pub result: Option<Value>,
    pub undo_of: Option<String>,
    #[serde(default)]
    pub undone_by: Option<String>,
}

fn sessions(root: &Path) -> std::path::PathBuf { root.join("sessions") }

pub fn run(root: &Path, task: Task, undo_of: Option<String>) -> Result<Value> {
    task.validate()?;
    let _guard = wb::lock(root)?;
    run_locked(root, task, undo_of)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovedTask {
    pub task: Task,
    pub expected_before: BTreeMap<String, Option<String>>,
}

pub fn run_approved(root: &Path, approval: ApprovedTask) -> Result<Value> {
    approval.task.validate()?;
    let _guard = wb::lock(root)?;
    ensure!(approval.expected_before.keys().cloned().collect::<std::collections::BTreeSet<_>>() == approval.task.changed_files(),
        "Approval does not cover the task's changed files");
    ensure!(lease::capture(root, &approval.task)? == approval.expected_before,
        "Files changed since preview; review the task again");
    run_locked(root, approval.task, None)
}

fn run_locked(root: &Path, task: Task, undo_of: Option<String>) -> Result<Value> {
    let directory = sessions(root);
    wb::private_dir(&directory)?;
    ensure!(fs::read_dir(&directory)?.count() < 128, "Session quota reached; export/archive history before creating more sessions");
    let mut session = Session {
        id: wb::id(), caller_uid: unsafe { libc::getuid() }, boot_id: wb::boot_id()?,
        state: "started".into(), before: lease::capture(root, &task)?,
        started_unix_ms: wb::now_ms(), finished_unix_ms: None,
        task, after: None, result: None, undo_of, undone_by: None
    };
    let path = directory.join(format!("{}.json", session.id));
    // If the supervisor crashes now, the persisted record remains incomplete.
    // Such records cannot be automatically undone.
    wb::atomic(&path, &session)?;
    wb::event("lease_started", json!({"session": session.id, "scope": session.task.scope,
        "caller_uid": session.caller_uid, "application_label": session.task.application_label,
        "module_id": session.task.module_id, "seconds": session.task.seconds}))?;
    let result = lease::supervise(&session.task);
    session.state = if result.is_ok() { "completed" } else { "failed" }.into();
    session.result = Some(match result {
        Ok(result) => result,
        Err(error) => json!({"error": format!("{error:#}")}),
    });
    match lease::capture(root, &session.task) {
        Ok(after) => session.after = Some(after),
        Err(error) => {
            session.state = "observation_failed".into();
            session.result = Some(json!({"error": format!("{error:#}"), "worker_result": session.result}));
        }
    }
    session.finished_unix_ms = Some(wb::now_ms());
    wb::atomic(&path, &session)?;
    if let Err(error) = wb::event("lease_finished", json!({"session": session.id, "state": session.state,
        "scope": session.task.scope, "module_id": session.task.module_id})) {
        log::warn!("Lease receipt exists, but event metadata could not be written: {error:#}");
    }
    Ok(serde_json::to_value(session)?)
}

pub fn report(root: &Path) -> Result<Value> {
    let _guard = wb::lock(root)?;
    let mut result = Vec::new();
    let directory = sessions(root);
    if directory.exists() {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.extension().is_some_and(|x| x == "json") {
                let session: Session = match wb::load(&path) {
                    Ok(s) => s,
                    Err(e) => {
                        log::warn!("ledger: skipping unreadable session {}: {e:#}", path.display());
                        continue;
                    }
                };
                let has_changes = session.after.as_ref().is_some_and(|after| *after != session.before);
                let undo_reason = if session.undone_by.is_some() { "already_undone" }
                    else if session.state == "started" || session.after.is_none() { "incomplete" }
                    else if !has_changes { "no_changes" }
                    else if !lease::capture(root, &session.task).is_ok_and(|current| Some(current) == session.after) { "files_changed" }
                    else { "ready" };
                result.push(json!({
                    "id": session.id, "state": session.state,
                    "task": {"scope": session.task.scope, "seconds": session.task.seconds,
                        "application_label": session.task.application_label, "module_id": session.task.module_id,
                        "operation_count": session.task.operations.len()},
                    "caller_uid": session.caller_uid, "boot_id": session.boot_id,
                    "started_unix_ms": session.started_unix_ms, "finished_unix_ms": session.finished_unix_ms,
                    "undo_supported": undo_reason == "ready", "undo_reason": undo_reason,
                    "undo_of": session.undo_of, "undone_by": session.undone_by,
                    "error": session.result.as_ref().and_then(|value| value.get("error")),
                    "attribution": "application_label and module_id are declared labels for managed tasks; caller_uid is OS-observed"
                }));
            }
        }
    }
    result.sort_by_key(|value| std::cmp::Reverse(value["started_unix_ms"].as_u64().unwrap_or_default()));
    let mut events = Vec::new();
    let directory = root.join("events");
    if directory.exists() {
        for entry in fs::read_dir(directory)? {
            let path = entry?.path();
            if path.extension().is_some_and(|x| x == "json") {
                if let Ok(v) = wb::load::<Value>(&path) { events.push(v); }
            }
        }
    }
    events.sort_by_key(|value| std::cmp::Reverse(value["unix_ms"].as_u64().unwrap_or_default()));
    Ok(json!({"sessions": result, "events": events,
        "limits": "No arbitrary root-write tracing or rollback; no root tamper resistance. Kernel root events require the existing sulog feature/daemon. Readbacks and undo cover only managed scope text-file operations."}))
}

fn undo_task(session: &Session, current: &BTreeMap<String, Option<String>>) -> Result<Task> {
    ensure!(session.undone_by.is_none(), "This session was already undone");
    let after = session.after.as_ref().ok_or_else(|| anyhow::anyhow!("No complete post-operation snapshot; undo refused"))?;
    ensure!(session.state != "started", "Incomplete session; undo refused");
    ensure!(current == after, "Files changed since the session; refusing to overwrite newer data");
    let operations = session.before.iter().filter(|(file, before)| after.get(*file) != Some(*before))
        .map(|(file, before)| match before {
            Some(text) => Operation::WriteText { file: file.clone(), text: text.clone() },
            None => Operation::RemoveFile { file: file.clone() },
        }).collect::<Vec<_>>();
    ensure!(!operations.is_empty(), "No recorded file changes to undo");
    let task = Task {
        scope: session.task.scope.clone(), seconds: 10,
        application_label: "LiptonSU supported undo".into(), module_id: session.task.module_id.clone(), operations
    };
    task.validate()?;
    Ok(task)
}

pub fn preview(root: &Path, id: &str) -> Result<Value> {
    wb::valid_id(id)?;
    let _guard = wb::lock(root)?;
    let session: Session = wb::load(&sessions(root).join(format!("{id}.json")))?;
    let current = lease::capture(root, &session.task)?;
    let task = undo_task(&session, &current)?;
    Ok(json!({"session": id, "scope": task.scope, "current": current, "restore": session.before,
        "operations": task.operations, "notice": "Apply is separate; current files are checked again under the operation lock."}))
}

pub fn undo(root: &Path, id: &str) -> Result<Value> {
    wb::valid_id(id)?;
    let _guard = wb::lock(root)?;
    let path = sessions(root).join(format!("{id}.json"));
    let mut session: Session = wb::load(&path)?;
    let current = lease::capture(root, &session.task)?;
    let task = undo_task(&session, &current)?;
    let mut result = run_locked(root, task, Some(id.into()))?;
    if result["state"] == "completed" {
        session.undone_by = result["id"].as_str().map(str::to_string);
        if let Err(error) = wb::atomic(&path, &session) {
            result["history_warning"] = json!(format!("Undo finished; original receipt linkage could not be updated: {error:#}"));
        }
    }
    Ok(result)
}

pub fn detail(root: &Path, id: &str) -> Result<Value> {
    wb::valid_id(id)?;
    let _guard = wb::lock(root)?;
    let session: Session = wb::load(&sessions(root).join(format!("{id}.json")))?;
    let mut changes = Vec::new();
    for (name, before) in &session.before {
        let after = session.after.as_ref().and_then(|after| after.get(name));
        if after.is_none() || after != Some(before) {
            changes.push(json!({"file": name, "before": before, "after": after,
                "after_known": after.is_some()}));
        }
    }
    Ok(json!({"session": session, "changes": changes}))
}

pub fn kernel_event(uid: u32, pid: u32, kind: &str, comm: &str, retval: i32) {
    // The existing sulog pipeline controls whether kernel events are collected.
    let packages: Vec<String> = fs::read_to_string("/data/system/packages.list").unwrap_or_default()
        .lines().filter_map(|line| {
            let mut fields = line.split_whitespace();
            let package = fields.next()?;
            let package_uid = fields.next()?.parse::<u32>().ok()?;
            (package_uid == uid).then(|| package.to_string())
        }).take(32).collect();
    if let Err(error) = wb::event("kernel_root_event", json!({
        "uid": uid, "pid": pid, "event": kind, "comm": comm, "retval": retval,
        "packages_for_uid": packages, "module_id": Value::Null,
        "attribution": "kernel UID/PID; package lookup may contain shared-UID packages; no module attribution"
    })) {
        log::warn!("Ledger kernel event could not be stored: {error:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Session {
        Session {
            id: "test".into(), caller_uid: 0, boot_id: "boot".into(), state: "completed".into(),
            started_unix_ms: 0, finished_unix_ms: Some(1),
            task: Task { scope: "test".into(), seconds: 5, application_label: "test".into(), module_id: None,
                operations: vec![Operation::WriteText { file: "a".into(), text: "new".into() }] },
            before: [("a".into(), Some("old".into()))].into(),
            after: Some([("a".into(), Some("new".into()))].into()), result: None, undo_of: None, undone_by: None
        }
    }
    #[test]
    fn undo_refuses_newer_or_incomplete_state() {
        let mut session = sample();
        assert!(undo_task(&session, &[("a".into(), Some("changed".into()))].into()).is_err());
        session.after = None;
        assert!(undo_task(&session, &BTreeMap::new()).is_err());
    }
    #[test]
    fn undo_previews_exact_supported_changes() {
        let session = sample();
        let task = undo_task(&session, session.after.as_ref().unwrap()).unwrap();
        assert!(matches!(&task.operations[0], Operation::WriteText { text, .. } if text == "old"));
    }
    #[test]
    fn old_receipts_load_and_undone_receipts_cannot_be_applied_again() {
        let mut session = sample();
        let mut value = serde_json::to_value(&session).unwrap();
        value.as_object_mut().unwrap().remove("undone_by");
        assert!(serde_json::from_value::<Session>(value).unwrap().undone_by.is_none());
        session.undone_by = Some("restoration".into());
        assert!(undo_task(&session, session.after.as_ref().unwrap()).is_err());
    }
    #[test]
    fn task_confirmation_refuses_a_stale_preview_before_starting_any_worker() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        lease::create_scope(root.path(), "test").unwrap();
        let file = root.path().join("scopes/test/a");
        fs::write(&file, "newer").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let approval = ApprovedTask { task: sample().task, expected_before: [("a".into(), Some("old".into()))].into() };
        assert!(run_approved(root.path(), approval).unwrap_err().to_string().contains("Files changed since preview"));
        assert_eq!(fs::read_to_string(file).unwrap(), "newer");
        assert!(!root.path().join("sessions").exists());
    }
}
