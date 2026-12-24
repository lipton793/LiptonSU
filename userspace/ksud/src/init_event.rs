use crate::module::{ScriptWait, handle_updated_modules, prune_modules};
use crate::utils::is_safe_mode;
use crate::{
    assets, defs, ksucalls, metamodule, restorecon,
    utils::{self},
};
use anyhow::{Context, Result};
use log::{error, info, warn};
use std::{path::Path, time::Instant};

pub fn on_post_fs_data() -> Result<()> {
    if let Err(e) = ksucalls::ensure_uapi_version_matched() {
        error!("{e:#}, skip on_post_fs_data");
        return Ok(());
    }

    ksucalls::report_post_fs_data();
    // Must run before common scripts, module updates, policies or mounts.
    crate::module_sets::boot()?;

    utils::umask(0);

    // Clear all temporary module configs early
    if let Err(e) = crate::module_config::clear_all_temp_configs() {
        warn!("clear temp configs failed: {e}");
    }

    let _ = catch_bootlog("logcat", &["logcat", "-b", "all"]);
    let _ = catch_bootlog("dmesg", &["dmesg", "-w", "-r"]);

    if utils::has_magisk() {
        warn!("Magisk detected, skip post-fs-data!");
        return Ok(());
    }

    let safe_mode = crate::utils::is_safe_mode();
    let wait = ScriptWait::Until(Instant::now() + defs::BOOT_STAGE_TIMEOUT);

    if safe_mode {
        // we should still ensure module directory exists in safe mode
        // because we may need to operate the module dir in safe mode
        warn!("safe mode, skip common post-fs-data.d scripts");
    } else {
        // Then exec common post-fs-data scripts
        if let Err(e) = crate::module::exec_common_scripts("post-fs-data.d", wait) {
            warn!("exec common post-fs-data scripts failed: {e}");
        }
    }

    let module_dir = defs::MODULE_DIR;

    assets::ensure_binaries(true).with_context(|| "Failed to extract bin assets")?;

    // if we are in safe mode, we should disable all modules
    if safe_mode {
        warn!("safe mode, skip post-fs-data scripts and disable all modules!");
        if let Err(e) = crate::module::disable_all_modules() {
            warn!("disable all modules failed: {e}");
        }
        return Ok(());
    }

    if let Err(e) = crate::susfsd::load_if_autoload_enabled() {
        warn!("SUSFS auto-load failed: {e:#}");
    }

    if let Err(e) = handle_updated_modules() {
        warn!("handle updated modules failed: {e}");
    }

    if let Err(e) = prune_modules() {
        warn!("prune modules failed: {e}");
    }

    match crate::bootloop_protect::on_post_fs_data(safe_mode) {
        Ok(crate::bootloop_protect::BootDecision::Quarantined) => {
            warn!("Bootloop Protect quarantined suspect modules; skipping module mounts for clean recovery boot");
            let _ = crate::module::regenerate_preinit_rc();
            return Ok(());
        }
        Ok(crate::bootloop_protect::BootDecision::Continue) => {}
        Err(e) => warn!("bootloop_protect post-fs-data check error: {e:#}"),
    }

    // Refresh /metadata/watchdog/ksu/modules.rc so the next boot's kernel hook sees the
    // current module set. Acts as a safety net when state was changed outside
    // of ksud's normal mutation commands.
    if let Err(e) = crate::module::regenerate_preinit_rc() {
        warn!("regenerate preinit rc failed: {e}");
    }

    if let Err(e) = restorecon::restorecon() {
        warn!("restorecon failed: {e}");
    }

    // load sepolicy.rule
    if crate::module::load_sepolicy_rule().is_err() {
        warn!("load sepolicy.rule failed");
    }

    if let Err(e) = crate::profile::apply_sepolies() {
        warn!("apply root profile sepolicy failed: {e}");
    }

    crate::feature::init_forced_features();

    // load feature config
    if is_safe_mode() {
        warn!("safe mode, skip load feature config");
    } else if let Err(e) = crate::feature::init_features() {
        warn!("init features failed: {e}");
    }

    // execute metamodule post-fs-data script first (priority)
    if let Err(e) = metamodule::exec_stage_script("post-fs-data", wait) {
        warn!("exec metamodule post-fs-data script failed: {e}");
    }

    // exec modules post-fs-data scripts
    if let Err(e) = crate::module::exec_stage_script("post-fs-data", wait) {
        warn!("exec post-fs-data scripts failed: {e}");
    }

    // load system.prop
    if let Err(e) = crate::module::load_system_prop() {
        warn!("load system.prop failed: {e}");
    }

    // execute metamodule mount script (if an external metamodule is installed)
    if let Err(e) = metamodule::exec_mount_script(module_dir) {
        warn!("execute metamodule mount failed: {e}");
    }

    // LiptonSU built-in OverlayFS mounter (runs cleanly when no external metamodule is active)
    if let Err(e) = crate::builtin_mount::mount_all_modules(module_dir) {
        warn!("builtin_mount failed: {e:#}");
    }

    run_stage("post-mount", wait);

    std::env::set_current_dir("/").with_context(|| "failed to chdir to /")?;

    Ok(())
}

pub fn run_stage(stage: &str, wait: ScriptWait) {
    if !crate::module_sets::execution_allowed() {
        error!("Module-set recovery incomplete; refusing module stage {stage}");
        return;
    }
    utils::umask(0);

    if utils::has_magisk() {
        warn!("Magisk detected, skip {stage}");
        return;
    }

    if crate::utils::is_safe_mode() {
        warn!("safe mode, skip {stage} scripts");
        return;
    }

    let observation = crate::flight_recorder::snapshot(stage);
    if let Err(e) = crate::module::exec_common_scripts(&format!("{stage}.d"), wait) {
        crate::flight_recorder::record("stage_error", serde_json::json!({"stage": stage, "source": "common", "error": format!("{e:#}")}));
        warn!("Failed to exec common {stage} scripts: {e}");
    }

    // execute metamodule stage script first (priority)
    if let Err(e) = metamodule::exec_stage_script(stage, wait) {
        crate::flight_recorder::record("stage_error", serde_json::json!({"stage": stage, "source": "metamodule", "error": format!("{e:#}")}));
        warn!("Failed to exec metamodule {stage} script: {e}");
    }

    // execute regular modules stage scripts
    if let Err(e) = crate::module::exec_stage_script(stage, wait) {
        crate::flight_recorder::record("stage_error", serde_json::json!({"stage": stage, "source": "modules", "error": format!("{e:#}")}));
        warn!("Failed to exec {stage} scripts: {e}");
    }
    crate::flight_recorder::finish_stage(stage, observation);
}

pub fn on_services() {
    if let Err(e) = ksucalls::ensure_uapi_version_matched() {
        error!("{e:#}, skip on_services");
        return;
    }

    match ksucalls::report_services() {
        Ok(true) => {}
        Ok(false) => {
            info!("services already started, skipping");
            return;
        }
        Err(e) => {
            error!("Failed to report services: {e:#}");
            return;
        }
    }

    info!("on_services triggered!");
    crate::bootloop_protect::spawn_service_watchdog();
    autoload_builtin_kpatch_kpms();
    run_stage("service", ScriptWait::NoWait);
}

pub fn on_boot_completed() {
    if let Err(e) = ksucalls::ensure_uapi_version_matched() {
        error!("{e:#}, skip on_boot_completed");
        return;
    }

    ksucalls::report_boot_complete();
    if let Err(error) = crate::module_sets::confirm_boot() {
        error!("Module-set boot confirmation refused: {error:#}");
    }
    info!("on_boot_completed triggered!");

    let _ = crate::bootloop_protect::mark_boot_healthy();
    run_stage("boot-completed", ScriptWait::NoWait);
}

fn catch_bootlog(logname: &str, command: &[&str]) -> Result<()> {
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;

    let logdir = Path::new(defs::LOG_DIR);
    utils::ensure_dir_exists(logdir)?;
    let bootlog = logdir.join(format!("{logname}.log"));
    let oldbootlog = logdir.join(format!("{logname}.old.log"));

    if bootlog.exists() {
        std::fs::rename(&bootlog, oldbootlog)?;
    }

    let bootlog = std::fs::File::create(bootlog)?;

    let mut args = vec!["-s", "9", defs::BOOTLOG_TIMEOUT];
    args.extend_from_slice(command);
    // timeout -s 9 30s logcat > boot.log
    let result = unsafe {
        std::process::Command::new("timeout")
            .process_group(0)
            .pre_exec(|| {
                utils::switch_cgroups();
                Ok(())
            })
            .args(args)
            .stdout(Stdio::from(bootlog))
            .spawn()
    };

    if let Err(e) = result {
        warn!("Failed to start logcat: {e:#}");
    }

    Ok(())
}


fn autoload_builtin_kpatch_kpms() {
    if crate::utils::is_safe_mode() {
        return;
    }
    // Defer to KPatch-Next-Module if user explicitly installed & enabled it, preventing double load
    let kpn_mod = Path::new("/data/adb/modules/KPatch-Next");
    if kpn_mod.is_dir() && !kpn_mod.join("disable").exists() && !kpn_mod.join("remove").exists() {
        return;
    }
    let kpatch_bin = Path::new("/data/adb/ksu/bin/kpatch");
    if !kpatch_bin.is_file() {
        return;
    }
    let _ = std::fs::create_dir_all("/data/adb/kp-next/kpm");
    let hello = std::process::Command::new(kpatch_bin).arg("hello").output();
    if !hello.is_ok_and(|o| o.status.success() && !o.stdout.is_empty()) {
        return;
    }
    if let Ok(entries) = std::fs::read_dir("/data/adb/kp-next/kpm") {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e == "kpm") {
                info!("Auto-loading built-in KPatch-Next KPM: {}", p.display());
                let _ = std::process::Command::new(kpatch_bin)
                    .args(["kpm", "load", &p.to_string_lossy()])
                    .status();
            }
        }
    }
}
