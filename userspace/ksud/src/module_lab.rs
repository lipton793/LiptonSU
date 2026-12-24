use crate::{workbench as wb, lease::{self, Task}, ledger};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path};

const MAX_ENTRIES: usize = 4096;
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const MAX_SCRIPT: u64 = 256 * 1024;
const SCRIPT_NAMES: &[&str] = &["customize.sh", "install.sh", "post-fs-data.sh", "service.sh", "boot-completed.sh", "action.sh", "uninstall.sh", "metamount.sh", "metainstall.sh"];

pub struct Analysis {
    pub report: Value,
    task: Option<Task>,
}

fn safe_member(name: &str) -> bool {
    !name.is_empty() && name.len() <= 512 && !name.contains('\\') && !name.contains('\0') && !name.starts_with('/')
        && Path::new(name).components().all(|p| matches!(p, Component::Normal(_)))
        && !name.split('/').any(|p| p == ".." || p == ".")
}

// A deliberately conservative command-position lexer, not a shell interpreter.
// Quoted arguments/comments are not treated as commands. Expansions remain
// explicitly unanalysed; this is never used to permit arbitrary script execution.
fn script_commands(text: &str) -> (Vec<(usize, String, String)>, bool) {
    let mut segments = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut escape = false;
    let mut comment = false;
    let mut line = 1;
    let mut segment_line = 1;
    let mut dynamic = false;
    let lines: Vec<_> = text.lines().collect();
    let finish = |words: &mut Vec<String>, word: &mut String, segments: &mut Vec<(usize, String, String)>, number| {
        if !word.is_empty() { words.push(std::mem::take(word)); }
        let mut index = 0;
        while let Some(value) = words.get(index) {
            let assignment = value.split_once('=').is_some_and(|(key, _)| !key.is_empty()
                && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'));
            if assignment || matches!(value.as_str(), "if" | "then" | "elif" | "else" | "do" | "while" | "until" | "!" | "time") {
                index += 1;
            } else { break; }
        }
        if words.get(index).is_some_and(|x| matches!(x.rsplit('/').next().unwrap_or(x), "busybox" | "toybox" | "command" | "exec" | "env")) {
            index += 1;
            while words.get(index).is_some_and(|x| x.starts_with('-') || x.contains('=')) { index += 1; }
        }
        if let Some(command) = words.get(index) {
            let command = command.rsplit('/').next().unwrap_or(command);
            let action = match command {
                "mount" => Some("mount"), "umount" => Some("unmount"),
                "setprop" | "resetprop" => Some("system_properties"),
                "settings" => Some("android_settings"),
                "curl" | "wget" | "nc" | "netcat" => Some("network"),
                "insmod" | "modprobe" => Some("kernel_module"),
                "setenforce" | "magiskpolicy" | "supolicy" => Some("selinux_change"),
                "su" => Some("root_shell"), "rm" | "rmdir" => Some("file_removal"),
                "dd" => Some("raw_write"), "eval" => Some("dynamic_execution"),
                _ => None,
            };
            if let Some(action) = action {
                if segments.len() < 128 {
                    let evidence = lines.get(number - 1).unwrap_or(&"").trim().chars().take(240).collect();
                    segments.push((number, action.into(), evidence));
                }
            }
        }
        words.clear();
    };
    for ch in text.chars() {
        if comment {
            if ch == '\n' { comment = false; line += 1; segment_line = line; }
            continue;
        }
        if escape {
            if ch == '\n' { line += 1; } else { word.push(ch); }
            escape = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') { escape = true; continue; }
        if let Some(delimiter) = quote {
            if ch == delimiter { quote = None; }
            else {
                if delimiter == '"' && (ch == '$' || ch == '`') { dynamic = true; }
                word.push(ch);
            }
            if ch == '\n' { line += 1; }
            continue;
        }
        if ch == '\'' || ch == '"' { quote = Some(ch); continue; }
        if ch == '#' && word.is_empty() {
            finish(&mut words, &mut word, &mut segments, segment_line);
            comment = true;
            continue;
        }
        if ch == '$' || ch == '`' { dynamic = true; }
        if matches!(ch, ';' | '|' | '&' | '\n') {
            finish(&mut words, &mut word, &mut segments, segment_line);
            if ch == '\n' { line += 1; }
            segment_line = line;
        } else if ch.is_whitespace() {
            if !word.is_empty() { words.push(std::mem::take(&mut word)); }
        } else { word.push(ch); }
    }
    finish(&mut words, &mut word, &mut segments, segment_line);
    (segments, dynamic || quote.is_some() || escape)
}

fn overlay_target(name: &str) -> Option<String> {
    for partition in ["vendor", "product", "system_ext", "odm"] {
        if let Some(tail) = name.strip_prefix(&format!("system/{partition}/")) {
            return Some(format!("{partition}/{tail}"));
        }
    }
    ["system/", "vendor/", "product/", "system_ext/", "odm/"].iter()
        .any(|prefix| name.starts_with(prefix)).then(|| name.into())
}

pub fn analyze(zip: &Path, modules: &Path) -> Result<Analysis> {
    ensure!(File::open(zip)?.metadata()?.len() <= MAX_EXPANDED, "Module ZIP is too large");
    let mut archive = zip::ZipArchive::new(File::open(zip)?)?;
    ensure!(archive.len() <= MAX_ENTRIES, "Too many ZIP members");
    let mut names = BTreeSet::new();
    let mut expanded = 0_u64;
    let mut scripts = BTreeMap::new();
    let mut actions = BTreeSet::new();
    let mut task = None;
    let mut module_id = None;
    let mut properties = BTreeMap::new();
    let mut evidence = Vec::new();
    let mut dynamic_scripts = Vec::new();
    let mut symlinks = Vec::new();
    let mut native_architectures = BTreeMap::<String, usize>::new();
    let mut manifest_present = false;
    let mut manifest_error = None;
    let mut actual_expanded = 0_u64;
    let mut overlay_files = BTreeSet::new();
    let mut dir_names = BTreeSet::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let raw_name = entry.name();
        let trimmed = raw_name.trim_start_matches("./").trim_end_matches('/');
        if trimmed.is_empty() && entry.is_dir() {
            continue;
        }
        let name = trimmed.to_string();
        ensure!(safe_member(&name), "Unsafe ZIP member: {name}");
        if entry.is_dir() {
            dir_names.insert(name);
            continue;
        }
        ensure!(names.insert(name.clone()), "Duplicate ZIP member: {name}");
        let is_symlink = entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000);
        if is_symlink {
            if symlinks.len() < 128 { symlinks.push(name.clone()); }
        }
        expanded = expanded.checked_add(entry.size()).ok_or_else(|| anyhow::anyhow!("ZIP expansion overflow"))?;
        ensure!(expanded <= MAX_EXPANDED, "Expanded ZIP exceeds 64 MiB limit");
        let declared_size = entry.size();
        let is_script = SCRIPT_NAMES.contains(&name.as_str()) || name.ends_with(".sh");
        let relevant = is_script || name == "module.prop" || name == "lipton-lab.json";
        let mut bytes = Vec::new();
        if relevant {
            let limit = if is_script { MAX_SCRIPT } else if name == "module.prop" { 65536 } else { wb::MAX_JSON as u64 };
            ensure!(declared_size <= limit, "Metadata/script too large for bounded analysis: {name}");
            (&mut entry).take(limit + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 == declared_size, "ZIP member size mismatch: {name}");
            actual_expanded += bytes.len() as u64;
        } else {
            (&mut entry).take(64).read_to_end(&mut bytes)?;
            let tail = std::io::copy(&mut (&mut entry).take(declared_size + 1), &mut std::io::sink())?;
            let actual = bytes.len() as u64 + tail;
            ensure!(actual == declared_size, "ZIP member size mismatch: {name}");
            actual_expanded += actual;
            if bytes.starts_with(b"\x7fELF") && bytes.len() >= 20 {
                let machine = if bytes[5] == 2 { u16::from_be_bytes([bytes[18], bytes[19]]) }
                    else { u16::from_le_bytes([bytes[18], bytes[19]]) };
                let architecture = match machine { 183 => "arm64", 40 => "arm", 62 => "x86_64", 3 => "x86", 243 => "riscv", _ => "unknown" };
                *native_architectures.entry(architecture.into()).or_default() += 1;
            }
        }
        ensure!(actual_expanded <= MAX_EXPANDED, "Actual expanded ZIP exceeds 64 MiB");
        if !entry.is_dir() {
            if let Some(target) = overlay_target(&name) { overlay_files.insert(target); }
        }
        if name == "lipton-lab.json" {
            manifest_present = true;
            match serde_json::from_slice::<Task>(&bytes).map_err(anyhow::Error::from)
                .and_then(|manifest| { manifest.validate()?; Ok(manifest) })
            {
                Ok(manifest) => task = Some(manifest),
                Err(error) => manifest_error = Some(format!("{error:#}")),
            }
        } else if name == "module.prop" {
            let text = String::from_utf8_lossy(&bytes);
            for line in text.lines().map(str::trim).filter(|line| !line.starts_with('#')) {
                if let Some((key, value)) = line.split_once('=') {
                    if ["id", "name", "version", "author", "description"].contains(&key.trim()) {
                        properties.insert(key.trim().to_string(), value.trim().chars().take(300).collect::<String>());
                    }
                }
            }
            module_id = properties.get("id").cloned();
        }
        if is_script {
            let text = String::from_utf8_lossy(&bytes);
            let (commands, dynamic) = script_commands(&text);
            if dynamic { dynamic_scripts.push(name.clone()); }
            let mut findings = BTreeSet::new();
            for (line, action, excerpt) in commands {
                actions.insert(action.clone());
                findings.insert(action.clone());
                if evidence.len() < 512 {
                    evidence.push(json!({"script": name, "line": line, "action": action, "excerpt": excerpt}));
                }
            }
            scripts.insert(name.clone(), findings);
        }
    }
    let module_id = module_id.ok_or_else(|| anyhow::anyhow!("Missing module.prop id"))?;
    ensure!(!module_id.is_empty() && module_id.len() <= 128 && module_id != "." && module_id != ".."
        && module_id.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)), "Invalid module ID");
    let mut conflicts = Vec::new();
    if modules.exists() {
        'scan: for installed in fs::read_dir(modules)?.take(256) {
            let installed = installed?;
            if !installed.file_type()?.is_dir() { continue; }
            for target in &overlay_files {
                let alias = if let Some((partition, tail)) = target.split_once('/') {
                    if partition != "system" { Some(format!("system/{partition}/{tail}")) } else { None }
                } else { None };
                if installed.path().join(target).is_file()
                    || alias.is_some_and(|alias| installed.path().join(alias).is_file())
                {
                    if conflicts.len() < 512 {
                        conflicts.push(json!({"installed_module": installed.file_name().to_string_lossy(), "target": target,
                            "active": !installed.path().join("disable").exists() && !installed.path().join("remove").exists()}));
                        if conflicts.len() == 512 { break 'scan; }
                    }
                }
            }
        }
    }
    let trial_supported = task.is_some() && scripts.is_empty() && symlinks.is_empty();
    let mut blockers = Vec::new();
    if !scripts.is_empty() { blockers.push("shell_scripts"); }
    if !symlinks.is_empty() { blockers.push("symlinks"); }
    if !manifest_present { blockers.push("manifest_missing"); }
    if manifest_error.is_some() { blockers.push("manifest_invalid"); }
    Ok(Analysis {
        report: json!({
            "module_id": module_id, "entries": names.len(), "expanded_bytes": expanded,
            "properties": properties, "archive_streams_verified": true, "overlay_file_count": overlay_files.len(),
            "native_architectures": native_architectures, "has_policy": names.contains("sepolicy.rule"),
            "has_initrc": names.iter().any(|name| name.starts_with("initrc/")),
            "script_evidence": evidence, "dynamic_scripts": dynamic_scripts, "symlinks": symlinks,
            "trial_blockers": blockers, "manifest_error": manifest_error,
            "script_findings": scripts, "requested_actions_heuristic": actions,
            "conflicts": conflicts, "conflict_scan_limits": "At most 256 installed modules and 512 conflicts", "trial_supported": trial_supported,
            "trial_contract": "Only shell-free modules with a valid lipton-lab.json file-task manifest. A disposable managed scope is used; module shell scripts, binaries, policy and initrc are NEVER executed.",
            "analysis_limits": "Conservative command-position heuristics are not a full shell parser or proof of behavior. Dynamic expansion is not evaluated. Conflict checks cover overlay files, not all policy/mount effects. A successful declarative trial is not a full module/runtime test."
        }), task
    })
}

pub fn trial(root: &Path, zip: &Path, modules: &Path) -> Result<Value> {
    let analysis = analyze(zip, modules)?;
    ensure!(analysis.report["trial_supported"] == true, "Trial refused: module contains shell scripts or lacks a supported declarative manifest");
    // Non-shell native executables and initrc/sepolicy are not executed either;
    // the trial has exactly the manifest's supported operations in an empty scope.
    let mut task = analysis.task.ok_or_else(|| anyhow::anyhow!("No task"))?;
    task.scope = format!("lab-{}", wb::id());
    task.application_label = "LiptonSU Module Lab".into();
    task.module_id = analysis.report["module_id"].as_str().map(str::to_string);
    lease::create_scope(root, &task.scope)?;
    let session = ledger::run(root, task, None)?;
    Ok(json!({"analysis": analysis.report, "trial": session, "activated": false,
        "note": "The ZIP payload itself was not executed or installed; only the declared file-task trial ran."}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_zip_traversal_and_ambiguous_names() {
        for value in ["../x", "/x", "a/../x", "a\\x", "./x", "a/./x", ""] { assert!(!safe_member(value)); }
        assert!(safe_member("system/etc/config.xml"));
    }
    fn archive(path: &Path, entries: &[(&str, &str)]) {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, text) in entries {
            writer.start_file(*name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }
    #[test]
    fn shell_modules_cannot_run_as_declarative_trials() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("module.zip");
        let manifest = r#"{"scope":"trial","seconds":5,"application_label":"test","operations":[{"op":"read_text","file":"a"}]}"#;
        archive(&zip, &[("module.prop", "id=test"), ("lipton-lab.json", manifest), ("service.sh", "mount /system; curl example.invalid")]);
        let result = analyze(&zip, &dir.path().join("modules")).unwrap();
        assert_eq!(result.report["trial_supported"], false);
        assert!(result.report["requested_actions_heuristic"].as_array().unwrap().iter().any(|v| v == "network"));
    }
    #[test]
    fn declares_supported_trial_and_reports_file_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("module.zip");
        let modules = dir.path().join("modules");
        fs::create_dir_all(modules.join("existing/system/etc")).unwrap();
        fs::write(modules.join("existing/system/etc/demo"), "old").unwrap();
        let manifest = r#"{"scope":"trial","seconds":5,"application_label":"test","operations":[{"op":"write_text","file":"demo","text":"test"}]}"#;
        archive(&zip, &[("module.prop", "id=test"), ("lipton-lab.json", manifest), ("system/etc/demo", "new")]);
        let result = analyze(&zip, &modules).unwrap();
        assert_eq!(result.report["trial_supported"], true);
        assert_eq!(result.report["conflicts"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn command_scanner_ignores_comments_arguments_and_substring_collisions() {
        let text = "# mount /system\necho 'mount rm setprop'\nresetprop test value\numount /vendor\n";
        let (commands, _) = script_commands(text);
        assert_eq!(commands.iter().map(|(_, action, _)| action.as_str()).collect::<Vec<_>>(), ["system_properties", "unmount"]);
        assert_eq!(commands[0].0, 3);
    }
    #[test]
    fn command_scanner_handles_wrappers_and_marks_unresolved_expansion() {
        let (commands, dynamic) = script_commands("if true; then /system/bin/toybox mount /x; fi\nVALUE=$(unknown)\n");
        assert!(dynamic);
        assert!(commands.iter().any(|(_, action, _)| action == "mount"));
    }
    #[test]
    fn invalid_trial_manifest_does_not_hide_static_report() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("module.zip");
        archive(&zip, &[("module.prop", "id=test\nname=Example\nversion=1"), ("lipton-lab.json", "{}")]);
        let analysis = analyze(&zip, &dir.path().join("modules")).unwrap();
        assert_eq!(analysis.report["properties"]["name"], "Example");
        assert_eq!(analysis.report["trial_supported"], false);
        assert!(analysis.report["manifest_error"].is_string());
        assert_eq!(analysis.report["archive_streams_verified"], true);
    }
    #[test]
    fn moved_vendor_payloads_are_compared_to_installed_partition_paths() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("module.zip");
        let modules = dir.path().join("modules");
        fs::create_dir_all(modules.join("existing/vendor/etc")).unwrap();
        fs::write(modules.join("existing/vendor/etc/demo"), "old").unwrap();
        archive(&zip, &[("module.prop", "id=test"), ("system/vendor/etc/demo", "new")]);
        let analysis = analyze(&zip, &modules).unwrap();
        assert_eq!(analysis.report["conflicts"][0]["target"], "vendor/etc/demo");
    }
    #[test]
    fn payload_corruption_is_detected_even_outside_scripts() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("module.zip");
        archive(&zip, &[("module.prop", "id=test"), ("system/etc/demo", "unique-payload-for-crc-test")]);
        let mut bytes = fs::read(&zip).unwrap();
        let position = bytes.windows(b"unique-payload-for-crc-test".len())
            .position(|part| part == b"unique-payload-for-crc-test").unwrap();
        bytes[position] ^= 1;
        fs::write(&zip, bytes).unwrap();
        assert!(analyze(&zip, &dir.path().join("modules")).is_err());
    }
}
