use crate::workbench as wb;
use anyhow::{Result, ensure, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleSet {
    pub id: String,
    pub name: String,
    pub enabled: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pending {
    profile: ModuleSet,
    before: BTreeMap<String, bool>,
    requested_boot: String,
    active_boot: Option<String>,
    applied: bool,
}

pub struct Sets {
    pub root: PathBuf,
    pub modules: PathBuf,
}

impl Sets {
    pub fn system() -> Self {
        Self { root: PathBuf::from(wb::ROOT), modules: PathBuf::from("/data/adb/modules") }
    }
    fn pending(&self) -> PathBuf { self.root.join("module-set-pending.json") }
    pub fn state(&self) -> Result<BTreeMap<String, bool>> {
        let mut state = BTreeMap::new();
        if !self.modules.exists() { return Ok(state); }
        for entry in fs::read_dir(&self.modules)? {
            let entry = entry?;
            let ft = entry.file_type()?;
            if ft.is_symlink() {
                log::warn!("module_sets: skipping symlink entry {}", entry.path().display());
                continue;
            }
            if !ft.is_dir() { continue; }
            let id = entry.file_name().to_string_lossy().to_string();
            if id.starts_with('.') || id == "lost+found" { continue; }
            if id.is_empty() || id.len() > 128 || !id.bytes().all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x)) {
                log::warn!("module_sets: skipping invalid module dir name: {id}");
                continue;
            }
            state.insert(id, !entry.path().join("disable").exists());
        }
        Ok(state)
    }
    pub fn delete(&self, id: &str) -> Result<()> {
        wb::valid_id(id)?;
        let path = self.root.join("sets").join(format!("{id}.json"));
        ensure!(path.exists(), "Module set not found");
        wb::remove_durable(&path)
    }
    pub fn save(&self, profile: ModuleSet) -> Result<()> {
        wb::valid_id(&profile.id)?;
        ensure!(profile.name.chars().count() <= 64 && !profile.name.is_empty(), "Invalid name");
        let state = self.state()?;
        ensure!(profile.enabled.iter().all(|id| state.contains_key(id)), "Unknown module");
        let directory = self.root.join("sets");
        wb::private_dir(&directory)?;
        ensure!(directory.join(format!("{}.json", profile.id)).exists() || fs::read_dir(&directory)?.count() < 32, "Profile limit reached");
        wb::atomic(&directory.join(format!("{}.json", profile.id)), &profile)
    }
    pub fn report(&self) -> Result<Value> {
        let mut profiles = Vec::new();
        let directory = self.root.join("sets");
        if directory.exists() {
            for entry in fs::read_dir(directory)? {
                let path = entry?.path();
                if path.extension().is_some_and(|x| x == "json") {
                    profiles.push(serde_json::to_value(wb::load::<ModuleSet>(&path)?)?);
                }
            }
        }
        let pending = if self.pending().exists() { serde_json::to_value(wb::load::<Pending>(&self.pending())?)? } else { Value::Null };
        let state = self.state()?;
        let mut details = BTreeMap::new();
        for id in state.keys() {
            let mut properties = BTreeMap::new();
            if let Ok(file) = File::open(self.modules.join(id).join("module.prop")) {
                let mut text = String::new();
                if file.take(65536).read_to_string(&mut text).is_ok() {
                    for line in text.lines() {
                        if let Some((key, value)) = line.split_once('=') {
                            if ["name", "version", "author"].contains(&key.trim()) {
                                properties.insert(key.trim().to_string(), value.trim().chars().take(200).collect::<String>());
                            }
                        }
                    }
                }
            }
            details.insert(id.clone(), properties);
        }
        let receipt = self.root.join("last-set-result.json");
        let last_result = if receipt.exists() { wb::load::<Value>(&receipt)? } else { Value::Null };
        Ok(json!({"profiles": profiles, "modules": state, "module_details": details,
            "pending": pending, "last_result": last_result,
            "execution_blocked": self.root.join("module-execution-blocked").exists(),
            "contract": "Only disable markers. Activation on next boot; boot-completed confirms. No rollback of module writes. Initrc-bearing modules and pending installs/removals are refused."}))
    }
    pub fn queue(&self, id: &str, boot: &str) -> Result<()> {
        wb::valid_id(id)?;
        ensure!(!self.pending().exists(), "A transaction is already pending");
        let profile: ModuleSet = wb::load(&self.root.join("sets").join(format!("{id}.json")))?;
        let before = self.state()?;
        ensure!(profile.enabled.iter().all(|id| before.contains_key(id)), "Profile contains missing module");
        for module in before.keys() {
            let directory = self.modules.join(module);
            ensure!(!directory.join("remove").exists() && !directory.join("update").exists(), "Pending module update/removal");
            let initrc = directory.join("initrc");
            let has_initrc = initrc.is_dir() && fs::read_dir(&initrc).map_or(false, |mut d| d.next().is_some());
            ensure!(!has_initrc, "Custom module initrc cannot be transactionally switched at this boot phase");
        }
        let updates = self.modules.with_file_name("modules_update");
        ensure!(!updates.exists() || fs::read_dir(updates)?.next().is_none(), "Pending module installation");
        wb::atomic(&self.pending(), &Pending { profile, before, requested_boot: boot.into(), active_boot: None, applied: false })
    }
    fn apply(&self, state: &BTreeMap<String, bool>) -> Result<()> {
        ensure!(self.state()?.keys().eq(state.keys()), "Installed module membership changed; automatic switch refused");
        for (id, enabled) in state {
            let marker = self.modules.join(id).join("disable");
            if *enabled {
                if marker.exists() { wb::remove_durable(&marker)?; }
            } else {
                let file = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&marker)?;
                file.sync_all()?;
                File::open(self.modules.join(id))?.sync_all()?;
            }
        }
        Ok(())
    }
    pub fn boot(&self, boot: &str) -> Result<&'static str> {
        if !self.pending().exists() { return Ok("none"); }
        let mut pending: Pending = wb::load(&self.pending())?;
        if let Some(active) = &pending.active_boot {
            if active == boot && pending.applied { return Ok("already_active"); }
            // Restore the complete old flag set before any module code runs.
            self.apply(&pending.before)?;
            wb::atomic(&self.root.join("last-set-result.json"), &json!({"state": "rolled_back", "profile": pending.profile.id, "before": pending.before}))?;
            wb::remove_durable(&self.pending())?;
            return Ok("rolled_back");
        }
        if pending.requested_boot == boot { return Ok("queued"); }
        // Persist rollback intent BEFORE the first module marker changes.
        pending.active_boot = Some(boot.into());
        wb::atomic(&self.pending(), &pending)?;
        let desired = pending.before.keys().map(|id| (id.clone(), pending.profile.enabled.contains(id))).collect();
        self.apply(&desired)?;
        pending.applied = true;
        wb::atomic(&self.pending(), &pending)?;
        Ok("activated")
    }
    pub fn confirm(&self, boot: &str) -> Result<()> {
        if !self.pending().exists() { return Ok(()); }
        let pending: Pending = wb::load(&self.pending())?;
        if pending.active_boot.as_deref() == Some(boot) {
            ensure!(pending.applied, "Activation did not complete; refusing boot confirmation");
            let desired: BTreeMap<_, _> = pending.before.keys().map(|id| (id.clone(), pending.profile.enabled.contains(id))).collect();
            ensure!(self.state()? == desired, "Module flags changed during trial boot; no confirmation");
            wb::atomic(&self.root.join("last-set-result.json"), &json!({"state": "confirmed", "profile": pending.profile, "before": pending.before}))?;
            wb::remove_durable(&self.pending())?;
        }
        Ok(())
    }
    pub fn cancel(&self, boot: &str) -> Result<()> {
        ensure!(self.pending().exists(), "No pending transaction");
        let pending: Pending = wb::load(&self.pending())?;
        ensure!(pending.active_boot.is_none() && pending.requested_boot == boot, "Active transaction is recovered at next boot, not during active execution");
        wb::remove_durable(&self.pending())
    }
}

pub fn mutation_guard() -> Result<File> {
    let root = wb::root()?;
    let guard = wb::lock(&root)?;
    ensure!(!Sets::system().pending().exists(), "Module-set transaction pending; cancel or complete it before other module changes");
    Ok(guard)
}

pub fn boot() -> Result<()> {
    let root = wb::root()?;
    let _guard = wb::lock(&root)?;
    let result = Sets::system().boot(&wb::boot_id()?);
    match result {
        Ok(state) => {
            let block = root.join("module-execution-blocked");
            if block.exists() { wb::remove_durable(&block)?; }
            if state == "activated" || state == "rolled_back" {
                if let Err(error) = crate::module::regenerate_preinit_rc() {
                    wb::atomic(&block, &json!({"error": format!("initrc refresh: {error:#}")}))?;
                    return Err(error);
                }
                if let Err(error) = wb::event("module_set_boot", json!({"state": state})) {
                    log::warn!("Module-set state persisted, but event metadata could not be stored: {error:#}");
                }
            }
            Ok(())
        }
        Err(error) => {
            wb::atomic(&root.join("module-execution-blocked"), &json!({"error": format!("{error:#}")}))?;
            Err(error)
        }
    }
}

pub fn execution_allowed() -> bool {
    let root = Path::new(wb::ROOT);
    if root.join("module-execution-blocked").exists() { return false; }
    let pending = root.join("module-set-pending.json");
    if !pending.exists() { return true; }
    match wb::load::<Pending>(&pending) {
        Ok(pending) => match pending.active_boot {
            None => true, // Queued for a later boot; the current set is unchanged.
            Some(active) => pending.applied && wb::boot_id().is_ok_and(|boot| active == boot),
        },
        Err(_) => false,
    }
}

pub fn confirm_boot() -> Result<()> {
    if !execution_allowed() { bail!("Module-set recovery failed; execution is blocked"); }
    let root = wb::root()?;
    let _guard = wb::lock(&root)?;
    Sets::system().confirm(&wb::boot_id()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, Sets) {
        let dir = tempfile::tempdir().unwrap();
        let sets = Sets { root: dir.path().join("state"), modules: dir.path().join("modules") };
        fs::create_dir_all(sets.modules.join("a")).unwrap();
        fs::create_dir_all(sets.modules.join("b")).unwrap();
        sets.save(ModuleSet { id: "games".into(), name: "Games".into(), enabled: ["a".into()].into() }).unwrap();
        (dir, sets)
    }
    #[test]
    fn queues_without_changing_modules_then_confirms_on_boot() {
        let (_temp, sets) = fixture();
        sets.queue("games", "boot1").unwrap();
        assert!(sets.state().unwrap()["b"]);
        assert_eq!(sets.boot("boot1").unwrap(), "queued");
        assert_eq!(sets.boot("boot2").unwrap(), "activated");
        assert!(!sets.state().unwrap()["b"]);
        sets.confirm("boot2").unwrap();
        assert!(!sets.pending().exists());
    }
    #[test]
    fn unfinished_boot_restores_previous_configuration() {
        let (_temp, sets) = fixture();
        sets.queue("games", "boot1").unwrap();
        sets.boot("boot2").unwrap();
        assert_eq!(sets.boot("boot3").unwrap(), "rolled_back");
        assert!(sets.state().unwrap()["b"]);
    }
    #[test]
    fn repeated_boot_event_does_not_rollback_and_active_cancel_is_rejected() {
        let (_temp, sets) = fixture();
        sets.queue("games", "boot1").unwrap();
        sets.boot("boot2").unwrap();
        assert_eq!(sets.boot("boot2").unwrap(), "already_active");
        assert!(sets.cancel("boot2").is_err());
    }
    #[test]
    fn membership_drift_and_pending_removals_fail_closed() {
        let (_temp, sets) = fixture();
        File::create(sets.modules.join("a/remove")).unwrap();
        assert!(sets.queue("games", "boot1").is_err());
        fs::remove_file(sets.modules.join("a/remove")).unwrap();
        sets.queue("games", "boot1").unwrap();
        fs::create_dir(sets.modules.join("c")).unwrap();
        assert!(sets.boot("boot2").is_err());
    }
    #[test]
    fn interrupted_marker_application_restores_before_any_further_activation() {
        let (_temp, sets) = fixture();
        sets.queue("games", "boot1").unwrap();
        let mut pending: Pending = wb::load(&sets.pending()).unwrap();
        pending.active_boot = Some("boot2".into());
        wb::atomic(&sets.pending(), &pending).unwrap();
        File::create(sets.modules.join("b/disable")).unwrap();
        assert!(sets.confirm("boot2").is_err());
        assert_eq!(sets.boot("boot2").unwrap(), "rolled_back");
        assert!(sets.state().unwrap()["b"]);
    }
}
