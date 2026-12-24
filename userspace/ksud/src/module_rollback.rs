#![allow(clippy::all, clippy::pedantic, clippy::nursery)]
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const ROLLBACK_ROOT: &str = "/data/adb/ksu/rollback";
const MAX_VERSIONS_PER_MODULE: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackEntry {
    pub seq: u64,
    pub version: String,
    pub version_code: i64,
    pub name: String,
    pub author: String,
    pub tree_sha256: String,
    pub archive_file: String,
    pub size_bytes: u64,
    pub created_unix_ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ModuleRollbackIndex {
    pub module_id: String,
    pub next_seq: u64,
    pub versions: Vec<RollbackEntry>,
}

fn ensure_root() -> Result<()> {
    crate::workbench::private_dir(Path::new(ROLLBACK_ROOT))
}

fn parse_props(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn valid_mod_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn is_transient_flag(rel: &str) -> bool {
    matches!(rel, "disable" | "remove" | "update" | "action.log")
}

fn load_index(module_id: &str) -> ModuleRollbackIndex {
    let p = Path::new(ROLLBACK_ROOT).join(module_id).join("index.json");
    if !p.is_file() {
        return ModuleRollbackIndex {
            module_id: module_id.to_string(),
            next_seq: 1,
            versions: Vec::new(),
        };
    }
    crate::workbench::load::<ModuleRollbackIndex>(&p).unwrap_or(ModuleRollbackIndex {
        module_id: module_id.to_string(),
        next_seq: 1,
        versions: Vec::new(),
    })
}

fn save_index(module_id: &str, idx: &ModuleRollbackIndex) -> Result<()> {
    let dir = Path::new(ROLLBACK_ROOT).join(module_id);
    crate::workbench::private_dir(&dir)?;
    crate::workbench::atomic(&dir.join("index.json"), &serde_json::to_value(idx)?)
}


fn collect_dir_entries(root: &Path) -> Vec<(String, std::path::PathBuf)> {
    fn visit(base: &Path, dir: &Path, out: &mut Vec<(String, std::path::PathBuf)>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(rel_p) = path.strip_prefix(base) else { continue };
            let rel = rel_p.to_string_lossy().replace('\\', "/");
            if is_transient_flag(&rel) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            let is_dir = meta.is_dir() && !meta.file_type().is_symlink();
            out.push((rel, path.clone()));
            if is_dir {
                visit(base, &path, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(root, root, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn compute_tree_sha256(mod_dir: &Path) -> Result<String> {
    let mut manifest = String::new();
    let entries = collect_dir_entries(mod_dir);
    for (rel, path) in entries {
        let Ok(meta) = fs::symlink_metadata(&path) else { continue };
        let mode = meta.permissions().mode() & 0o7777;
        if meta.file_type().is_symlink() {
            let tgt = fs::read_link(&path)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            manifest.push_str(&format!("L:{rel}:{tgt}\n"));
        } else if meta.is_dir() {
            manifest.push_str(&format!("D:{rel}:{mode:o}\n"));
        } else if meta.is_file() {
            let bytes = fs::read(&path)?;
            let h = sha256::digest(&bytes);
            manifest.push_str(&format!("F:{rel}:{mode:o}:{h}\n"));
        }
    }
    Ok(sha256::digest(manifest.as_bytes()))
}

fn pack_dir_to_zip(src_dir: &Path, dst_zip: &Path) -> Result<u64> {
    let f = File::create(dst_zip)?;
    let mut zw = ZipWriter::new(f);
    let entries = collect_dir_entries(src_dir);

    for (rel, path) in entries {
        let meta = fs::symlink_metadata(&path)?;
        let mode = meta.permissions().mode();
        if meta.file_type().is_symlink() {
            let target = fs::read_link(&path)?;
            let opts = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .unix_permissions(0o120777);
            zw.start_file(&rel, opts)?;
            zw.write_all(target.to_string_lossy().as_bytes())?;
        } else if meta.is_dir() {
            let opts = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Stored)
                .unix_permissions(mode & 0o7777);
            zw.add_directory(format!("{rel}/"), opts)?;
        } else if meta.is_file() {
            let opts = SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .unix_permissions(mode & 0o7777);
            zw.start_file(&rel, opts)?;
            let mut rf = File::open(&path)?;
            std::io::copy(&mut rf, &mut zw)?;
        }
    }
    let f = zw.finish()?;
    f.sync_all()?;
    Ok(fs::metadata(dst_zip)?.len())
}

fn unpack_zip_to_dir(zip_path: &Path, dst_dir: &Path) -> Result<()> {
    if dst_dir.exists() {
        fs::remove_dir_all(dst_dir)?;
    }
    fs::create_dir_all(dst_dir)?;
    let f = File::open(zip_path)?;
    let mut za = ZipArchive::new(f)?;

    for i in 0..za.len() {
        let mut entry = za.by_index(i)?;
        let rel = entry.name().trim_start_matches("./").to_string();
        if rel.is_empty() || rel.starts_with('/') || rel.split('/').any(|s| s == "..") {
            continue;
        }
        let out_path = dst_dir.join(rel.trim_end_matches('/'));
        let mode = entry.unix_mode().unwrap_or(0o644);
        if (mode & 0o170000) == 0o120000 {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut target = String::new();
            entry.read_to_string(&mut target)?;
            let _ = fs::remove_file(&out_path);
            std::os::unix::fs::symlink(target, &out_path)?;
        } else if entry.is_dir() || rel.ends_with('/') {
            fs::create_dir_all(&out_path)?;
            fs::set_permissions(&out_path, fs::Permissions::from_mode(mode & 0o7777))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out_f = File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out_f)?;
            out_f.sync_all()?;
            fs::set_permissions(&out_path, fs::Permissions::from_mode(mode & 0o7777))?;
        }
    }
    Ok(())
}

/// Snapshot a module directory into per-module multi-version rollback history (deduplicated by tree SHA-256).
pub fn archive_module_dir(module_id: &str, mod_dir: &Path) -> Result<Option<RollbackEntry>> {
    if !valid_mod_id(module_id) || !mod_dir.is_dir() || !mod_dir.join("module.prop").is_file() {
        return Ok(None);
    }
    ensure_root()?;
    let tree_sha = compute_tree_sha256(mod_dir)?;
    let mut idx = load_index(module_id);

    // Deduplicate identical content tree
    if let Some(existing) = idx.versions.iter().find(|v| v.tree_sha256 == tree_sha) {
        return Ok(Some(existing.clone()));
    }

    let prop_txt = fs::read_to_string(mod_dir.join("module.prop")).unwrap_or_default();
    let props = parse_props(&prop_txt);
    let version = props.get("version").cloned().unwrap_or_else(|| "unknown".to_string());
    let version_code = props
        .get("versionCode")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);
    let name = props.get("name").cloned().unwrap_or_else(|| module_id.to_string());
    let author = props.get("author").cloned().unwrap_or_default();

    let seq = idx.next_seq.max(1);
    idx.next_seq = seq + 1;

    let store_dir = Path::new(ROLLBACK_ROOT).join(module_id);
    crate::workbench::private_dir(&store_dir)?;
    let archive_file = format!("v{seq}_{version_code}.zip");
    let archive_path = store_dir.join(&archive_file);
    let size_bytes = pack_dir_to_zip(mod_dir, &archive_path)?;

    let entry = RollbackEntry {
        seq,
        version,
        version_code,
        name,
        author,
        tree_sha256: tree_sha,
        archive_file,
        size_bytes,
        created_unix_ms: (crate::workbench::now_ms() as u64),
    };
    idx.versions.push(entry.clone());

    // Retain most recent MAX_VERSIONS_PER_MODULE snapshots per module
    while idx.versions.len() > MAX_VERSIONS_PER_MODULE {
        let removed = idx.versions.remove(0);
        let _ = fs::remove_file(store_dir.join(&removed.archive_file));
    }

    save_index(module_id, &idx)?;
    Ok(Some(entry))
}

/// Automatically snapshots all currently installed modules so rollback points exist right away.
pub fn snapshot_all_installed() -> Result<Value> {
    ensure_root()?;
    let base = Path::new(crate::defs::MODULE_DIR);
    let mut snapshotted = Vec::new();
    if let Ok(entries) = fs::read_dir(base) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir()
                && p.join("module.prop").is_file()
                && let Some(id) = p.file_name().and_then(|n| n.to_str())
                && valid_mod_id(id)
                && archive_module_dir(id, &p)?.is_some()
            {
                snapshotted.push(id.to_string());
            }
        }
    }
    let _ = crate::workbench::event("rollback_snapshot_all", json!({"modules": snapshotted}));
    list()
}

/// Roll a module back to a specific saved `seq`, preserving the current version in history first.
pub fn restore_version(module_id: &str, seq: u64) -> Result<Value> {
    ensure!(valid_mod_id(module_id), "Invalid module ID");
    let idx = load_index(module_id);
    let target = idx
        .versions
        .iter()
        .find(|v| v.seq == seq)
        .cloned()
        .context("Requested rollback version not found")?;

    let store_dir = Path::new(ROLLBACK_ROOT).join(module_id);
    let zip_path = store_dir.join(&target.archive_file);
    ensure!(zip_path.is_file(), "Rollback archive file missing on disk");

    let live_dir = Path::new(crate::defs::MODULE_DIR).join(module_id);
    let update_dir = Path::new(crate::defs::MODULE_UPDATE_DIR).join(module_id);

    // Save current live version before rolling back so user can roll forward again if desired
    if live_dir.is_dir() && live_dir.join("module.prop").is_file() {
        let _ = archive_module_dir(module_id, &live_dir);
    }

    if live_dir.is_dir() {
        // Safe transactional KernelSU update staging (activates cleanly on reboot without breaking live OverlayFS)
        fs::create_dir_all(crate::defs::MODULE_UPDATE_DIR)?;
        unpack_zip_to_dir(&zip_path, &update_dir)?;
        let _ = fs::remove_file(live_dir.join(crate::defs::REMOVE_FILE_NAME));
        File::create(live_dir.join(crate::defs::UPDATE_FILE_NAME))?.sync_all()?;
        let _ = crate::id_checker::record_module_baseline_from_dir(module_id, &update_dir, None);
    } else {
        fs::create_dir_all(crate::defs::MODULE_DIR)?;
        unpack_zip_to_dir(&zip_path, &live_dir)?;
        let _ = crate::id_checker::record_module_baseline_from_dir(module_id, &live_dir, None);
    }

    let _ = crate::restorecon::restorecon();
    let _ = crate::module::regenerate_preinit_rc();
    let _ = crate::workbench::event(
        "module_rollback_staged",
        json!({
            "module_id": module_id,
            "seq": seq,
            "target_version": target.version,
            "target_version_code": target.version_code,
        }),
    );

    list()
}

pub fn delete_version(module_id: &str, seq: u64) -> Result<Value> {
    ensure!(valid_mod_id(module_id), "Invalid module ID");
    let mut idx = load_index(module_id);
    let store_dir = Path::new(ROLLBACK_ROOT).join(module_id);
    let before = idx.versions.len();
    idx.versions.retain(|v| {
        if v.seq == seq {
            let _ = fs::remove_file(store_dir.join(&v.archive_file));
            false
        } else {
            true
        }
    });
    if idx.versions.len() == before {
        bail!("Snapshot #{seq} not found");
    }
    save_index(module_id, &idx)?;
    list()
}

pub fn list() -> Result<Value> {
    ensure_root()?;
    let mut module_ids = std::collections::BTreeSet::new();

    if let Ok(entries) = fs::read_dir(crate::defs::MODULE_DIR) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir()
                && p.join("module.prop").is_file()
                && let Some(id) = p.file_name().and_then(|n| n.to_str())
                && valid_mod_id(id)
            {
                module_ids.insert(id.to_string());
            }
        }
    }
    if let Ok(entries) = fs::read_dir(ROLLBACK_ROOT) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir()
                && p.join("index.json").is_file()
                && let Some(id) = p.file_name().and_then(|n| n.to_str())
                && valid_mod_id(id)
            {
                module_ids.insert(id.to_string());
            }
        }
    }

    let mut modules = Vec::new();
    for id in module_ids {
        let live_dir = Path::new(crate::defs::MODULE_DIR).join(&id);
        let update_dir = Path::new(crate::defs::MODULE_UPDATE_DIR).join(&id);
        let live_installed = live_dir.is_dir() && live_dir.join("module.prop").is_file();
        let pending_update = live_dir.join(crate::defs::UPDATE_FILE_NAME).exists() && update_dir.is_dir();

        let (cur_name, cur_ver, cur_vc) = if live_installed {
            let props = parse_props(&fs::read_to_string(live_dir.join("module.prop")).unwrap_or_default());
            (
                props.get("name").cloned().unwrap_or_else(|| id.clone()),
                props.get("version").cloned().unwrap_or_default(),
                props.get("versionCode").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0),
            )
        } else {
            (id.clone(), String::new(), 0)
        };

        let pending_ver = if pending_update {
            parse_props(&fs::read_to_string(update_dir.join("module.prop")).unwrap_or_default())
                .get("version")
                .cloned()
        } else {
            None
        };

        let idx = load_index(&id);
        let mut current_marked = false;
        let mut versions_json = Vec::new();
        for v in idx.versions.iter().rev() {
            let is_current = if !current_marked && live_installed && v.version == cur_ver && v.version_code == cur_vc {
                current_marked = true;
                true
            } else {
                false
            };
            versions_json.push(json!({
                "seq": v.seq,
                "version": v.version,
                "version_code": v.version_code,
                "author": v.author,
                "tree_sha256": v.tree_sha256,
                "size_bytes": v.size_bytes,
                "created_unix_ms": v.created_unix_ms,
                "is_current": is_current,
            }));
        }

        let display_name = if !cur_name.is_empty() && cur_name != id {
            cur_name
        } else {
            idx.versions
                .last()
                .map(|v| v.name.clone())
                .unwrap_or_else(|| id.clone())
        };

        modules.push(json!({
            "id": id,
            "name": display_name,
            "installed": live_installed,
            "current_version": cur_ver,
            "current_version_code": cur_vc,
            "pending_version": pending_ver,
            "versions": versions_json,
        }));
    }

    Ok(json!({ "modules": modules }))
}
