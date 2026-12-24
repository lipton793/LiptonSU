//! Built-in OverlayFS module mounter for LiptonSU.
//!
//! Automatically mounts standard KernelSU/Magisk module trees without requiring
//! an external metamodule (`meta-overlayfs`, `magic-mount-rs`). If an active
//! external metamodule is installed (or `/data/adb/ksu/.disable_builtin_mount`
//! exists), this mounter cleanly defers to it.

use anyhow::{Context, Result};
use jwalk::{Parallelism::Serial, WalkDir};
use log::{info, warn};
use rustix::mount::{MountFlags, mount};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::CString,
    fs,
    path::{Path, PathBuf},
};

use crate::{defs, metamodule, module, restorecon};

const VENDOR_CON: &str = "u:object_r:vendor_file:s0";
const DISABLE_FLAG: &str = "/data/adb/ksu/.disable_builtin_mount";
const STATUS_FILE: &str = "/data/adb/ksu/.liptonsu_mount_status";
const PKG_HASH_FILE: &str = "/data/adb/ksu/.liptonsu_pkg_hash";
const SUB_PARTITIONS: &[&str] = &["system_ext", "product", "vendor", "odm", "oem"];
const TOP_PARTITIONS: &[&str] = &["system", "system_ext", "product", "vendor", "odm", "oem"];

/// Entry point invoked from `init_event::on_post_fs_data()`.
pub fn mount_all_modules(module_dir: &str) -> Result<()> {
    if Path::new(DISABLE_FLAG).exists() {
        info!("builtin_mount: disabled via flag file");
        write_status("disabled", 0, &[]);
        return Ok(());
    }

    if let Some(meta_path) = metamodule::get_metamodule_path()
        && !meta_path.join(defs::DISABLE_FILE_NAME).exists()
        && !meta_path.join(defs::REMOVE_FILE_NAME).exists()
    {
        info!(
            "builtin_mount: active external metamodule found ({}), deferring",
            meta_path.display()
        );
        write_status("metamodule", 0, &[]);
        return Ok(());
    }

    let modules_root = Path::new(module_dir);
    if !modules_root.is_dir() {
        write_status("builtin_overlayfs", 0, &[]);
        return Ok(());
    }

    // Collect target_dir -> ordered list of module lowerdirs (preserving module sort order).
    let mut plan: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    let mut pkg_entries: BTreeSet<String> = BTreeSet::new();
    let mut active_module_count: usize = 0;

    let collect_res = module::foreach_module(module::ModuleType::Active, |mod_path| {
        if mod_path.join("skip_mount").exists() {
            return Ok(());
        }
        if let Ok(props) = module::read_module_prop(mod_path)
            && metamodule::is_metamodule(&props)
        {
            return Ok(());
        }

        let mut mod_has_overlay = false;
        for &part in TOP_PARTITIONS {
            let part_dir = mod_path.join(part);
            if !part_dir.is_dir() {
                continue;
            }
            let Ok(entries) = fs::read_dir(&part_dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let entry_path = entry.path();
                if !entry_path.is_dir() {
                    continue;
                }
                let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };

                // Redirect system/{system_ext,product,vendor,odm,oem}/* -> /{subpart}/*
                if part == "system" && SUB_PARTITIONS.contains(&name) {
                    let sub_target = Path::new("/").join(name);
                    if sub_target.is_dir() {
                        collect_partition_subdirs(
                            &entry_path,
                            name,
                            &mut plan,
                            &mut pkg_entries,
                        );
                        mod_has_overlay = true;
                        continue;
                    }
                }

                let target_dir = Path::new("/").join(part).join(name);
                if !target_dir.is_dir() || path_has_colon(&entry_path) || path_has_colon(&target_dir)
                {
                    continue;
                }
                if dir_is_empty(&entry_path) {
                    continue;
                }

                if name == "priv-app" || name == "app" || name == "etc" {
                    record_pkg_fingerprint(&entry_path, &target_dir, &mut pkg_entries);
                }

                let con = if part == "vendor" || part == "odm" {
                    VENDOR_CON
                } else {
                    restorecon::SYSTEM_CON
                };
                ensure_labels(&entry_path, con);

                plan.entry(target_dir).or_default().push(entry_path);
                mod_has_overlay = true;
            }
        }

        if mod_has_overlay {
            active_module_count += 1;
        }
        Ok(())
    });

    if let Err(e) = collect_res {
        warn!("builtin_mount: error scanning modules: {e:#}");
    }

    if plan.is_empty() {
        info!("builtin_mount: no module overlay directories to mount");
        write_status("builtin_overlayfs", 0, &[]);
        return Ok(());
    }

    let existing_mounts = read_mountpoints();
    let mut mounted_targets: Vec<String> = Vec::new();
    let mut mounted_pkg_change_possible = false;

    for (target, mut lowers) in plan {
        // Skip targets that contain nested mountpoints (e.g., separate partitions) to avoid hiding them.
        let target_str = target.to_string_lossy().into_owned();
        if existing_mounts
            .iter()
            .any(|m| m.starts_with(&format!("{target_str}/")))
        {
            warn!("builtin_mount: skipping {target_str} (has nested mountpoint)");
            continue;
        }

        lowers.push(target.clone());
        let lower_opt = lowers
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(":");
        let opts = format!("ro,lowerdir={lower_opt}");
        let Ok(c_opts) = CString::new(opts) else {
            warn!("builtin_mount: invalid NUL byte in mount opts for {target_str}");
            continue;
        };

        match mount(
            "overlay",
            &target,
            "overlay",
            MountFlags::RDONLY,
            Some(c_opts.as_c_str()),
        ) {
            Ok(()) => {
                info!(
                    "builtin_mount: mounted overlay on {target_str} ({} layers)",
                    lowers.len() - 1
                );
                if target_str.ends_with("/priv-app")
                    || target_str.ends_with("/app")
                    || target_str.ends_with("/etc")
                    || target_str.ends_with("/etc/permissions")
                {
                    mounted_pkg_change_possible = true;
                }
                mounted_targets.push(target_str);
            }
            Err(e) => {
                warn!("builtin_mount: overlay mount failed for {target_str}: {e}");
            }
        }
    }

    if mounted_pkg_change_possible {
        refresh_package_cache_if_changed(&pkg_entries);
    }

    info!(
        "builtin_mount: done ({} module(s), {} mount(s))",
        active_module_count,
        mounted_targets.len()
    );
    write_status("builtin_overlayfs", active_module_count, &mounted_targets);
    Ok(())
}

fn collect_partition_subdirs(
    src_part: &Path,
    target_part_name: &str,
    plan: &mut BTreeMap<PathBuf, Vec<PathBuf>>,
    pkg_entries: &mut BTreeSet<String>,
) {
    let Ok(entries) = fs::read_dir(src_part) else {
        return;
    };
    let con = if target_part_name == "vendor" || target_part_name == "odm" {
        VENDOR_CON
    } else {
        restorecon::SYSTEM_CON
    };
    for entry in entries.flatten() {
        let entry_path = entry.path();
        if !entry_path.is_dir() || dir_is_empty(&entry_path) {
            continue;
        }
        let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let target_dir = Path::new("/").join(target_part_name).join(name);
        if !target_dir.is_dir() || path_has_colon(&entry_path) || path_has_colon(&target_dir) {
            continue;
        }
        if name == "priv-app" || name == "app" || name == "etc" {
            record_pkg_fingerprint(&entry_path, &target_dir, pkg_entries);
        }
        ensure_labels(&entry_path, con);
        plan.entry(target_dir).or_default().push(entry_path);
    }
}

fn dir_is_empty(dir: &Path) -> bool {
    fs::read_dir(dir)
        .map(|mut it| it.next().is_none())
        .unwrap_or(true)
}

fn path_has_colon(path: &Path) -> bool {
    path.to_string_lossy().contains(':')
}

fn ensure_labels(dir: &Path, target_con: &str) {
    for entry in WalkDir::new(dir).parallelism(Serial).into_iter().flatten() {
        let path = entry.path();
        let cur = restorecon::lgetfilecon(&path).unwrap_or_default();
        let clean = cur.trim_end_matches('\0');
        if clean.is_empty()
            || clean == restorecon::UNLABEL_CON
            || clean.contains("adb_data_file")
            || clean.contains("system_data_file")
            || clean.contains("ksu_file")
        {
            let _ = restorecon::lsetfilecon(&path, target_con);
        }
    }
}

fn record_pkg_fingerprint(src_dir: &Path, target_dir: &Path, out: &mut BTreeSet<String>) {
    for entry in WalkDir::new(src_dir)
        .parallelism(Serial)
        .max_depth(3)
        .into_iter()
        .flatten()
    {
        let p = entry.path();
        if let Ok(rel) = p.strip_prefix(src_dir)
            && let Some(ext) = p.extension().and_then(|e| e.to_str())
            && (ext.eq_ignore_ascii_case("apk") || ext.eq_ignore_ascii_case("xml"))
        {
            let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            out.insert(format!("{}/{}:{size}", target_dir.display(), rel.display()));
        }
    }
}

fn refresh_package_cache_if_changed(entries: &BTreeSet<String>) {
    let payload = entries.iter().cloned().collect::<Vec<_>>().join("\n");
    let hash = sha256::digest(payload);
    let prev = fs::read_to_string(PKG_HASH_FILE).unwrap_or_default();
    if prev.trim() == hash {
        return;
    }
    let cache_dir = Path::new("/data/system/package_cache");
    if cache_dir.is_dir()
        && let Ok(read) = fs::read_dir(cache_dir)
    {
        for entry in read.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let _ = fs::remove_dir_all(&p);
            } else {
                let _ = fs::remove_file(&p);
            }
        }
        info!("builtin_mount: cleared package_cache for updated priv-app/app/xml set");
    }
    let _ = fs::create_dir_all(defs::WORKING_DIR);
    let _ = fs::write(PKG_HASH_FILE, &hash);
}

fn read_mountpoints() -> Vec<String> {
    fs::read_to_string("/proc/mounts")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1).map(ToString::to_string))
        .collect()
}

fn write_status(mode: &str, module_count: usize, targets: &[String]) {
    let _ = fs::create_dir_all(defs::WORKING_DIR);
    let json = serde_json::json!({
        "mode": mode,
        "modules": module_count,
        "mounts": targets.len(),
        "targets": targets,
    });
    if let Err(e) = fs::write(STATUS_FILE, json.to_string()).with_context(|| STATUS_FILE) {
        warn!("builtin_mount: failed to write status file: {e:#}");
    }
}
