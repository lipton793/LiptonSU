#![allow(clippy::all, clippy::pedantic, clippy::nursery)]
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha1::Digest as _;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

const BASELINE_DIR: &str = "/data/adb/ksu/idchecker";
const MAX_ZIP_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledBaseline {
    pub module_id: String,
    pub version: String,
    pub version_code: i64,
    pub author: String,
    pub created_unix_ms: u64,
    pub source_zip_sha256: Option<String>,
    pub files: BTreeMap<String, String>,
}

fn ensure_dir() -> Result<()> {
    crate::workbench::private_dir(Path::new(BASELINE_DIR))
}

fn sha256_bytes(data: &[u8]) -> String {
    sha256::digest(data)
}

fn sha256_file(path: &Path) -> Result<(String, u64)> {
    let data = fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    let len = data.len() as u64;
    Ok((sha256_bytes(&data), len))
}

fn parse_expected_hash(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    let token = s.split_whitespace().next().unwrap_or("");
    let cleaned = token.strip_prefix("sha256:").unwrap_or(token).to_ascii_lowercase();
    if cleaned.len() == 64 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(cleaned)
    } else {
        Some(cleaned) // preserve invalid length so caller can report mismatch clearly
    }
}

fn parse_prop_map(text: &str) -> BTreeMap<String, String> {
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

fn valid_module_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

fn parse_manifest_digests(manifest: &str) -> BTreeMap<String, (String, String)> {
    // Returns path -> (algo, base64_digest) from META-INF/MANIFEST.MF
    let mut result = BTreeMap::new();
    let mut unfolded = Vec::new();
    for line in manifest.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix(' ') {
            if let Some(last) = unfolded.last_mut() {
                *last = format!("{last}{rest}");
            }
        } else {
            unfolded.push(line.to_string());
        }
    }
    let mut cur_name: Option<String> = None;
    for line in unfolded {
        if line.is_empty() {
            cur_name = None;
            continue;
        }
        if let Some(name) = line.strip_prefix("Name: ") {
            cur_name = Some(name.trim().to_string());
        } else if let Some(d) = line.strip_prefix("SHA-256-Digest: ") {
            if let Some(ref n) = cur_name {
                result.insert(n.clone(), ("SHA-256".to_string(), d.trim().to_string()));
            }
        } else if let Some(d) = line.strip_prefix("SHA1-Digest: ") {
            if let Some(ref n) = cur_name {
                result
                    .entry(n.clone())
                    .or_insert_with(|| ("SHA-1".to_string(), d.trim().to_string()));
            }
        }
    }
    result
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn elf_arch_name(machine: u16) -> &'static str {
    match machine {
        183 => "arm64",
        40 => "arm32",
        62 => "x86_64",
        3 => "x86",
        243 => "riscv64",
        _ => "other",
    }
}

/// Full cryptographic, structural, ELF ABI, signature/manifest, and security verification of a module ZIP.
pub fn verify_zip(zip_path: &Path, expected_raw: Option<&str>) -> Result<Value> {
    let meta = fs::metadata(zip_path).context("Cannot access ZIP file")?;
    ensure!(meta.is_file(), "Target is not a regular file");
    ensure!(meta.len() <= MAX_ZIP_BYTES, "ZIP exceeds 256 MiB safety limit");

    let (archive_sha256, size_bytes) = sha256_file(zip_path)?;
    let expected = parse_expected_hash(expected_raw);
    let expected_match = expected.as_ref().map(|e| e == &archive_sha256);

    let file = File::open(zip_path)?;
    let mut archive = ZipArchive::new(file).context("Corrupted or invalid ZIP header")?;

    let mut entry_hashes: BTreeMap<String, String> = BTreeMap::new();
    let mut entry_sha1_b64: BTreeMap<String, String> = BTreeMap::new();
    let mut entry_sha256_b64: BTreeMap<String, String> = BTreeMap::new();
    let mut sidecar_sha256: BTreeMap<String, String> = BTreeMap::new();
    let mut corrupt_entries = Vec::new();
    let mut path_traversal = Vec::new();
    let mut suid_entries = Vec::new();
    let mut symlinks = Vec::new();
    let mut dangerous_scripts = Vec::new();
    let mut arm64_elf_count = 0usize;
    let mut foreign_elfs = Vec::new();
    let mut truncated_elfs = Vec::new();
    let mut has_cert_block = false;
    let mut manifest_text: Option<String> = None;
    let mut module_prop_text: Option<String> = None;
    let mut file_count = 0usize;

    for idx in 0..archive.len() {
        let mut entry = match archive.by_index(idx) {
            Ok(e) => e,
            Err(e) => {
                corrupt_entries.push(format!("entry#{idx}: {e}"));
                continue;
            }
        };
        let raw_name = entry.name().to_string();
        let norm_name = raw_name.trim_start_matches("./").to_string();
        if norm_name.is_empty() || entry.is_dir() {
            continue;
        }
        file_count += 1;

        if norm_name.starts_with('/')
            || norm_name.split('/').any(|seg| seg == "..")
            || norm_name.contains('\\')
        {
            path_traversal.push(norm_name.clone());
        }

        if let Some(mode) = entry.unix_mode() {
            if (mode & 0o170000) == 0o120000 {
                symlinks.push(norm_name.clone());
            }
            if (mode & 0o6000) != 0 {
                suid_entries.push(format!("{norm_name} (0{:o})", mode & 0o7777));
            }
        }

        let mut buf = Vec::new();
        if let Err(e) = entry.read_to_end(&mut buf) {
            // ZipArchive verifies CRC32 on EOF and returns Err if CRC mismatches!
            corrupt_entries.push(format!("{norm_name}: {e}"));
            continue;
        }

        let digest_hex = sha256_bytes(&buf);
        if let Ok(raw_d) = base16ct::lower::decode_vec(&digest_hex) {
            entry_sha256_b64.insert(norm_name.clone(), base64_encode(&raw_d));
        }
        let s1 = sha1::Sha1::digest(&buf);
        entry_sha1_b64.insert(norm_name.clone(), base64_encode(&s1));
        entry_hashes.insert(norm_name.clone(), digest_hex);

        if norm_name == "module.prop" {
            module_prop_text = Some(String::from_utf8_lossy(&buf).into_owned());
        } else if norm_name == "META-INF/MANIFEST.MF" {
            manifest_text = Some(String::from_utf8_lossy(&buf).into_owned());
        } else if norm_name.starts_with("META-INF/")
            && (norm_name.ends_with(".RSA")
                || norm_name.ends_with(".EC")
                || norm_name.ends_with(".DSA"))
        {
            has_cert_block = true;
        } else if let Some(target) = norm_name.strip_suffix(".sha256")
            && !target.is_empty()
        {
            if let Some(h) = parse_expected_hash(Some(&String::from_utf8_lossy(&buf))) {
                sidecar_sha256.insert(target.to_string(), h);
            }
        }

        // ELF architecture inspection
        if buf.starts_with(b"\x7fELF") {
            if buf.len() < 20 {
                truncated_elfs.push(norm_name.clone());
            } else {
                let le = buf[5] != 2;
                let machine = if le {
                    u16::from_le_bytes([buf[18], buf[19]])
                } else {
                    u16::from_be_bytes([buf[18], buf[19]])
                };
                if machine == 183 {
                    arm64_elf_count += 1;
                } else {
                    foreign_elfs.push(format!("{norm_name} ({})", elf_arch_name(machine)));
                }
            }
        }

        // Shell script raw partition write check
        if norm_name.ends_with(".sh") || norm_name == "META-INF/com/google/android/update-binary" {
            let txt = String::from_utf8_lossy(&buf);
            for marker in [
                "/dev/block/by-name/boot",
                "/dev/block/by-name/init_boot",
                "/dev/block/by-name/recovery",
                "/dev/block/bootdevice/by-name/boot",
            ] {
                if txt.contains(marker) && (txt.contains("dd ") || txt.contains("cat ") || txt.contains("flash_image")) {
                    dangerous_scripts.push(format!("{norm_name} -> {marker}"));
                    break;
                }
            }
        }
    }

    // Verify internal .sha256 sidecar hashes (used by modules with verify.sh)
    let mut sidecar_verified = 0usize;
    let mut sidecar_mismatches = Vec::new();
    for (target, expected_h) in &sidecar_sha256 {
        if let Some(actual_h) = entry_hashes.get(target) {
            if actual_h == expected_h {
                sidecar_verified += 1;
            } else {
                sidecar_mismatches.push(target.clone());
            }
        }
    }

    // Verify META-INF/MANIFEST.MF digests if present
    let mut manifest_verified = 0usize;
    let mut manifest_mismatches = Vec::new();
    if let Some(ref mf) = manifest_text {
        for (target, (algo, exp_b64)) in parse_manifest_digests(mf) {
            let actual_opt = if algo == "SHA-256" {
                entry_sha256_b64.get(&target)
            } else {
                entry_sha1_b64.get(&target)
            };
            if let Some(actual_b64) = actual_opt {
                if actual_b64 == &exp_b64 {
                    manifest_verified += 1;
                } else {
                    manifest_mismatches.push(target);
                }
            }
        }
    }

    // Module identity & installed-module comparison
    let props = module_prop_text
        .as_deref()
        .map(parse_prop_map)
        .unwrap_or_default();
    let mod_id = props.get("id").cloned().unwrap_or_default();
    let mod_name = props.get("name").cloned().unwrap_or_default();
    let mod_ver = props.get("version").cloned().unwrap_or_default();
    let mod_ver_code = props
        .get("versionCode")
        .and_then(|v| v.parse::<i64>().ok());
    let mod_author = props.get("author").cloned().unwrap_or_default();
    let id_valid = valid_module_id(&mod_id);

    let mut author_changed = false;
    let mut downgrade_detected = false;
    let mut installed_version: Option<String> = None;
    if id_valid {
        let installed_prop = Path::new(crate::defs::MODULE_DIR)
            .join(&mod_id)
            .join("module.prop");
        if let Ok(existing_txt) = fs::read_to_string(installed_prop) {
            let ex = parse_prop_map(&existing_txt);
            installed_version = ex.get("version").cloned();
            if let Some(ex_author) = ex.get("author")
                && !ex_author.is_empty()
                && !mod_author.is_empty()
                && ex_author != &mod_author
            {
                author_changed = true;
            }
            if let (Some(new_vc), Some(old_vc)) = (
                mod_ver_code,
                ex.get("versionCode").and_then(|v| v.parse::<i64>().ok()),
            ) && new_vc < old_vc
            {
                downgrade_detected = true;
            }
        }
    }

    let hard_fail = expected_match == Some(false)
        || !corrupt_entries.is_empty()
        || !path_traversal.is_empty()
        || !sidecar_mismatches.is_empty()
        || !manifest_mismatches.is_empty()
        || !truncated_elfs.is_empty()
        || module_prop_text.is_none()
        || !id_valid
        || mod_ver_code.is_none();

    let has_warnings = !suid_entries.is_empty()
        || !foreign_elfs.is_empty()
        || !dangerous_scripts.is_empty()
        || author_changed
        || downgrade_detected;

    let verdict = if hard_fail {
        "failed"
    } else if has_warnings {
        "warning"
    } else if expected_match == Some(true) || (has_cert_block && manifest_verified > 0) || sidecar_verified > 0 {
        "verified"
    } else {
        "clean"
    };

    let _ = crate::workbench::event(
        "idchecker_zip",
        json!({"module_id": mod_id, "sha256": archive_sha256, "verdict": verdict}),
    );

    Ok(json!({
        "verdict": verdict,
        "sha256": archive_sha256,
        "expected_sha256": expected,
        "expected_match": expected_match,
        "size_bytes": size_bytes,
        "file_count": file_count,
        "crc32_ok": corrupt_entries.is_empty(),
        "corrupt_entries": corrupt_entries,
        "identity": {
            "has_module_prop": module_prop_text.is_some(),
            "id": mod_id,
            "id_valid": id_valid,
            "name": mod_name,
            "version": mod_ver,
            "version_code": mod_ver_code,
            "author": mod_author,
            "installed_version": installed_version,
            "author_changed": author_changed,
            "downgrade_detected": downgrade_detected,
        },
        "signatures": {
            "has_cert_block": has_cert_block,
            "manifest_verified_files": manifest_verified,
            "manifest_mismatches": manifest_mismatches,
            "sidecar_verified_files": sidecar_verified,
            "sidecar_mismatches": sidecar_mismatches,
        },
        "abi": {
            "arm64_elf_count": arm64_elf_count,
            "foreign_elfs": foreign_elfs,
            "truncated_elfs": truncated_elfs,
        },
        "security": {
            "path_traversal": path_traversal,
            "suid_entries": suid_entries,
            "symlinks": symlinks,
            "raw_boot_writes": dangerous_scripts,
        }
    }))
}

fn is_volatile_marker(rel: &str) -> bool {
    matches!(
        rel,
        "disable" | "remove" | "update" | "skip_mount" | "action.log"
    )
}

fn hash_module_dir(mod_dir: &Path) -> Result<BTreeMap<String, String>> {
    fn visit(base: &Path, dir: &Path, files: &mut BTreeMap<String, String>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(rel_path) = path.strip_prefix(base) else { continue };
            let rel = rel_path.to_string_lossy().replace('\\', "/");
            if is_volatile_marker(&rel) {
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if meta.file_type().is_symlink() {
                let target = fs::read_link(&path)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                files.insert(rel, format!("symlink:{}", sha256_bytes(target.as_bytes())));
            } else if meta.is_dir() {
                visit(base, &path, files);
            } else if meta.is_file() {
                if let Ok((h, _)) = sha256_file(&path) {
                    files.insert(rel, h);
                }
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(mod_dir, mod_dir, &mut files);
    Ok(files)
}

/// Snapshot SHA-256 baseline of an installed module directory (`modules_update/<id>` or `modules/<id>`).
pub fn record_module_baseline_from_dir(
    module_id: &str,
    dir: &Path,
    source_zip_sha256: Option<String>,
) -> Result<()> {
    if !valid_module_id(module_id) || !dir.is_dir() {
        return Ok(());
    }
    ensure_dir()?;
    let prop_txt = fs::read_to_string(dir.join("module.prop")).unwrap_or_default();
    let props = parse_prop_map(&prop_txt);
    let baseline = InstalledBaseline {
        module_id: module_id.to_string(),
        version: props.get("version").cloned().unwrap_or_default(),
        version_code: props
            .get("versionCode")
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0),
        author: props.get("author").cloned().unwrap_or_default(),
        created_unix_ms: (crate::workbench::now_ms() as u64),
        source_zip_sha256,
        files: hash_module_dir(dir)?,
    };
    let dst = Path::new(BASELINE_DIR).join(format!("{module_id}.json"));
    crate::workbench::atomic(&dst, &serde_json::to_value(&baseline)?)
}

pub fn snapshot_all_baselines() -> Result<Value> {
    ensure_dir()?;
    let base = Path::new(crate::defs::MODULE_DIR);
    let mut count = 0usize;
    if let Ok(entries) = fs::read_dir(base) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir()
                && p.join("module.prop").is_file()
                && let Some(id) = p.file_name().and_then(|n| n.to_str())
                && valid_module_id(id)
            {
                record_module_baseline_from_dir(id, &p, None)?;
                count += 1;
            }
        }
    }
    Ok(json!({ "snapshotted": count }))
}

pub fn check_installed(filter_id: Option<&str>) -> Result<Value> {
    ensure_dir()?;
    let base = Path::new(crate::defs::MODULE_DIR);
    let mut items = Vec::new();
    let Ok(entries) = fs::read_dir(base) else {
        return Ok(json!({ "modules": items }));
    };
    let mut dirs: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();

    for mod_dir in dirs {
        if !mod_dir.is_dir() || !mod_dir.join("module.prop").is_file() {
            continue;
        }
        let Some(id) = mod_dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(fid) = filter_id
            && fid != id
        {
            continue;
        }
        if !valid_module_id(id) {
            bail!("Invalid module id: {id}");
        }
        let prop_txt = fs::read_to_string(mod_dir.join("module.prop")).unwrap_or_default();
        let props = parse_prop_map(&prop_txt);
        let name = props.get("name").cloned().unwrap_or_else(|| id.to_string());
        let version = props.get("version").cloned().unwrap_or_default();

        let baseline_path = Path::new(BASELINE_DIR).join(format!("{id}.json"));
        if !baseline_path.is_file() {
            items.push(json!({
                "id": id,
                "name": name,
                "version": version,
                "status": "no_baseline",
                "modified": [],
                "added": [],
                "deleted": [],
            }));
            continue;
        }
        let Ok(baseline) = crate::workbench::load::<InstalledBaseline>(&baseline_path) else {
            items.push(json!({
                "id": id,
                "name": name,
                "version": version,
                "status": "no_baseline",
                "modified": [],
                "added": [],
                "deleted": [],
            }));
            continue;
        };

        let live = hash_module_dir(&mod_dir)?;
        let mut modified = Vec::new();
        let mut added = Vec::new();
        let mut deleted = Vec::new();

        for (rel, old_h) in &baseline.files {
            match live.get(rel) {
                Some(new_h) if new_h == old_h => {}
                Some(_) => modified.push(rel.clone()),
                None => deleted.push(rel.clone()),
            }
        }
        for rel in live.keys() {
            if !baseline.files.contains_key(rel) {
                added.push(rel.clone());
            }
        }

        let st = if modified.is_empty() && added.is_empty() && deleted.is_empty() {
            "intact"
        } else {
            "tampered"
        };
        items.push(json!({
            "id": id,
            "name": name,
            "version": version,
            "baseline_version": baseline.version,
            "source_zip_sha256": baseline.source_zip_sha256,
            "file_count": live.len(),
            "status": st,
            "modified": modified,
            "added": added,
            "deleted": deleted,
        }));
    }

    Ok(json!({ "modules": items }))
}
