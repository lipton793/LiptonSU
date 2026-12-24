use anyhow::{Context, Ok, Result};
use clap::Parser;
use std::path::PathBuf;

use android_logger::Config;
use log::{LevelFilter, info};

use crate::boot_patch::{BootPatchArgs, BootRestoreArgs};
use crate::lkm_image::BootPatchV2Args;
use crate::module::regenerate_preinit_rc;
use crate::{
    apk_sign, assets, debug, defs, init_event, ksu_uapi, ksucalls, module, module_config, sulog,
    susfsd, utils, risk,
};

/// KernelSU Next userspace cli
#[derive(Parser, Debug)]
#[command(author, version = defs::FULL_VERSION, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand, Debug)]
enum Commands {
    /// Transactional module sets and isolated declarative file tasks.
    Workbench {
        #[command(subcommand)]
        command: WorkbenchCommand,
    },
    #[command(hide = true)]
    WorkbenchWorker,
    /// Opt-in, bounded module observations; not complete tracing or isolation.
    FlightRecorder {
        #[command(subcommand)]
        command: FlightRecorderCommand,
    },
    /// Manage KernelSU Next modules
    Module {
        #[command(subcommand)]
        command: Module,
    },

    /// Trigger `post-fs-data` event
    PostFsData,

    /// Trigger `service` event
    Services,

    /// Run sulog reader daemon. Not for user. Use `ksud debug sulogd` to launch daemon.
    #[command(hide = true)]
    Sulogd,

    /// Trigger `boot-complete` event
    BootCompleted,

    /// Load kernelsu.ko and execute late-load stage scripts
    LateLoad {
        /// Pass allow_shell=1 when loading kernelsu.ko
        #[arg(long)]
        allow_shell: bool,

        /// Specify kernel KMI version instead of auto-detection
        #[arg(long)]
        kmi: Option<String>,

        /// manager package name
        #[arg(long, default_value_t = String::from("com.rifsxd.ksunext"))]
        package_name: String,
    },

    /// Load a kernel module with kallsyms access
    Insmod {
        /// kernel module path
        module: PathBuf,
        /// module load parameters (e.g. key=val key2=val2)
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        params: Vec<String>,
    },

    /// Install KernelSU Next userspace component to system
    Install {
        #[arg(long, default_value = None)]
        libadbroot: Option<PathBuf>,
    },

    /// Unload KernelSU Next kernel module (LKM Only)
    Unload,

    /// Uninstall KernelSU Next modules and itself(LKM Only)
    Uninstall {
        #[arg(long, default_value_t = String::from("com.rifsxd.ksunext"))]
        package_name: String,
    },

    /// SELinux policy Patch tool
    Sepolicy {
        #[command(subcommand)]
        command: Sepolicy,
    },

    /// Manage App Profiles
    Profile {
        #[command(subcommand)]
        command: Profile,
    },

    /// Manage kernel features
    Feature {
        #[command(subcommand)]
        command: Feature,
    },

    /// Patch boot or init_boot images to apply KernelSU Next
    BootPatch(BootPatchArgs),

    /// Restore boot or init_boot images patched by KernelSU
    BootRestore(BootRestoreArgs),

    /// Patch KernelSU into a boot image
    ///
    /// Always operates on a boot image; never selects init_boot or vendor_boot.
    BootPatchV2(BootPatchV2Args),

    /// Show boot information
    BootInfo {
        #[command(subcommand)]
        command: BootInfo,
    },
    /// For developers
    Debug {
        #[command(subcommand)]
        command: Debug,
    },
    /// Kernel interface
    Kernel {
        #[command(subcommand)]
        command: Kernel,
    },

    /// Resetprop - Magisk-compatible system property tool
    #[command(disable_help_flag = true)]
    Resetprop {
        /// Arguments passed to resetprop
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<String>,
    },

    /// Manage initrc injection
    Initrc {
        #[command(subcommand)]
        command: Initrc,
    },

    /// Emulate soft reboot (ksud; zygote)
    #[command(name = "soft-reboot")]
    SoftReboot,

    /// Susfs management
    Susfs {
        #[command(subcommand)]
        command: SusfsAction,
    },
}

#[derive(clap::Subcommand, Debug)]
enum FlightRecorderCommand {
    Enable,
    Disable,
    Report,
    Clear,
}

#[derive(clap::Subcommand, Debug)]
enum WorkbenchCommand {
    Status,
    DaemonSync,
    SetSave { file: PathBuf },
    SetDelete { id: String },
    SetQueue { id: String },
    SetCancel,
    ScopeCreate { id: String },
    ScopeInfo { id: String },
    LeasePreview { file: PathBuf },
    LeaseConfirmed { file: PathBuf },
    IsolationTest,
    Lease { file: PathBuf },
    LabAnalyze { zip: PathBuf },
    LabTrial { zip: PathBuf },
    Ledger,
    Session { id: String },
    UndoPreview { id: String },
    UndoApply { id: String },
    BootloopStatus,
    BootloopConfig { file: PathBuf },
    BootloopRestore,
    BootloopClear,
    BootloopWatchdog,
    IdcheckZip {
        zip: PathBuf,
        #[arg(long)]
        expected: Option<String>,
    },
    IdcheckInstalled {
        #[arg(long)]
        id: Option<String>,
    },
    IdcheckBaseline,
    OneshotStatus,
    OneshotApps,
    OneshotGrant { file: PathBuf },
    OneshotRevoke { uid: i32 },
    OneshotGuard { uid: i32, expires_ms: u64 },
    RollbackList,
    RollbackSnapshot,
    RollbackRestore { id: String, seq: u64 },
    RollbackDelete { id: String, seq: u64 },
}

#[derive(clap::Subcommand, Debug)]
enum BootInfo {
    /// show current kmi version
    CurrentKmi,

    /// show supported kmi versions
    SupportedKmis,

    /// check if device is A/B capable
    IsAbDevice,

    /// show auto-selected boot partition name
    DefaultPartition,

    /// list available partitions for current or OTA toggled slot
    AvailablePartitions,

    /// show slot suffix for current or OTA toggled slot
    SlotSuffix {
        /// toggle to another slot
        #[arg(short = 'u', long, default_value = "false")]
        ota: bool,
    },
}

#[derive(clap::Subcommand, Debug)]
enum Debug {
    /// Set the manager app, kernel CONFIG_KSU_DEBUG should be enabled.
    SetManager {
        /// manager package name
        #[arg(default_value_t = String::from("com.rifsxd.ksunext"))]
        apk: String,
    },

    /// Get apk size and hash
    GetSign {
        /// apk path
        apk: String,
    },

    /// Root Shell
    Su {
        /// switch to gloabl mount namespace
        #[arg(short, long, default_value = "false")]
        global_mnt: bool,
    },

    /// Get kernel version
    Version,

    /// For testing
    Test,

    /// Extract an embedded binary to a specified path
    ExtractBinary {
        /// binary name (e.g. busybox, resetprop, bootctl)
        name: String,
        /// destination file path
        path: PathBuf,
    },

    /// Process mark management
    Mark {
        #[command(subcommand)]
        command: MarkCommand,
    },

    /// Launch sulogd daemon manually
    Sulogd,

    /// Get kernel info
    Info,
}

#[derive(clap::Subcommand, Debug)]
enum MarkCommand {
    /// Get mark status for a process (or all)
    Get {
        /// target pid (0 for total count)
        #[arg(default_value = "0")]
        pid: i32,
    },

    /// Mark a process
    Mark {
        /// target pid (0 for all processes)
        #[arg(default_value = "0")]
        pid: i32,
    },

    /// Unmark a process
    Unmark {
        /// target pid (0 for all processes)
        #[arg(default_value = "0")]
        pid: i32,
    },

    /// Refresh mark for all running processes
    Refresh,
}

#[derive(clap::Subcommand, Debug)]
enum Sepolicy {
    /// Patch sepolicy
    Patch {
        /// sepolicy statements
        sepolicy: String,
    },

    /// Apply sepolicy from file
    Apply {
        /// sepolicy file path
        file: String,
    },

    /// Check if sepolicy statement is supported/valid
    Check {
        /// sepolicy statements
        sepolicy: String,
    },
}

#[derive(clap::Subcommand, Debug)]
enum Module {
    /// Install module <ZIP>
    Install {
        /// module zip file path
        zip: String,
    },

    /// Undo module uninstall mark <id>
    Restore {
        /// module id
        id: String,
    },

    /// Uninstall module <id>
    Uninstall {
        /// module id
        id: String,
    },

    /// enable module <id>
    Enable {
        /// module id
        id: String,
    },

    /// disable module <id>
    Disable {
        // module id
        id: String,
    },

    /// run action for module <id>
    Action {
        // module id
        id: String,
    },

    /// check metemodule status
    Metamodule,

    /// list all modules
    List,

    /// manage module configuration
    Config {
        /// target internal module name (resolved as internal.<name>)
        #[arg(long)]
        internal: Option<String>,
        #[command(subcommand)]
        command: ModuleConfigCmd,
    },

    /// manage module install-time risk detection
    Risk {
        #[command(subcommand)]
        command: RiskCmd,
    },
}

#[derive(clap::Subcommand, Debug)]
enum RiskCmd {
    /// enable risk detection
    Enable,

    /// disable risk detection
    Disable,

    /// show risk detection status
    Status,
}

#[derive(clap::Subcommand, Debug)]
enum ModuleConfigCmd {
    /// Get a config value
    Get {
        /// config key
        key: String,
    },

    /// Set a config value
    Set {
        /// config key
        key: String,
        /// config value (omit to read from stdin)
        value: Option<String>,
        /// read value from stdin (default if value not provided)
        #[arg(long)]
        stdin: bool,
        /// use temporary config (cleared on reboot)
        #[arg(short, long)]
        temp: bool,
    },

    /// List all config entries
    List,

    /// Delete a config entry
    Delete {
        /// config key
        key: String,
        /// delete from temporary config
        #[arg(short, long)]
        temp: bool,
    },

    /// Clear all config entries
    Clear {
        /// clear temporary config
        #[arg(short, long)]
        temp: bool,
    },
}

#[derive(clap::Subcommand, Debug)]
enum Profile {
    /// print the app profile of <package-name> as JSON
    Get {
        /// package name, or "$" for the default non-root profile
        package: String,
        /// address this uid instead of the one the package currently has
        #[arg(long)]
        uid: Option<i32>,
    },

    /// set an app profile from the JSON that `get` prints
    Set {
        /// file to read, or "-" for stdin
        file: Option<String>,
    },

    /// get root profile's selinux policy of <package-name>
    GetSepolicy {
        /// package name
        package: String,
    },

    /// set root profile's selinux policy of <package-name> to <profile>
    SetSepolicy {
        /// package name
        package: String,
        /// policy statements
        policy: String,
    },

    /// get template of <id>
    GetTemplate {
        /// template id
        id: String,
    },

    /// set template of <id> to <template string>
    SetTemplate {
        /// template id
        id: String,
        /// template string
        template: String,
    },

    /// delete template of <id>
    DeleteTemplate {
        /// template id
        id: String,
    },

    /// list all templates
    ListTemplates,
}

#[derive(clap::Subcommand, Debug)]
enum Feature {
    /// Get feature value and support status
    Get {
        /// Feature ID or name (su_compat, kernel_umount, sulog, adb_root, selinux_hide, shell_su_adb_only)
        id: String,
        /// Read from config file
        #[arg(long, default_value_t = false)]
        config: bool,
    },

    /// Set feature value
    Set {
        /// Feature ID or name
        id: String,
        /// Feature value (0=disable, 1=enable)
        value: u64,
    },

    /// List all available features
    List,

    /// Check feature status (supported/unsupported/managed/forced)
    Check {
        /// Feature ID or name (su_compat, kernel_umount, sulog, adb_root, selinux_hide, shell_su_adb_only)
        id: String,
    },

    /// Load configuration from file and apply to kernel
    Load,

    /// Save current kernel feature states to file
    Save,
}

#[derive(clap::Subcommand, Debug)]
enum Kernel {
    /// Nuke ext4 sysfs
    NukeExt4Sysfs {
        /// mount point
        mnt: String,
    },
    /// Manage umount list
    Umount {
        #[command(subcommand)]
        command: UmountOp,
    },
    /// Notify that module is mounted
    NotifyModuleMounted,
}

#[derive(clap::Subcommand, Debug)]
enum UmountOp {
    /// Add mount point to umount list
    Add {
        /// mount point path
        mnt: String,
        /// umount flags (default: 0, MNT_DETACH: 2)
        #[arg(short, long, default_value = "0")]
        flags: u32,
    },
    /// Delete mount point from umount list
    Del {
        /// mount point path
        mnt: String,
    },
    /// Wipe all entries from umount list
    Wipe,
}

#[derive(clap::Subcommand, Debug)]
enum SusfsAction {
    /// Load the embedded SUSFS guard LKM for the detected or specified KMI
    Load {
        /// Specify kernel KMI version instead of auto-detection
        #[arg(long)]
        kmi: Option<String>,
    },
    /// Unload the SUSFS guard LKM
    Unload,
    /// Configure automatic SUSFS LKM loading during post-fs-data
    Autoload {
        #[command(subcommand)]
        command: SusfsAutoloadAction,
    },
    /// Show if susfs is supported
    Support,
    /// Show susfs version
    Version,
    /// Show susfs variant
    Variant,
    /// Show enabled features
    Features,
}

#[derive(clap::Subcommand, Debug)]
enum SusfsAutoloadAction {
    /// Enable auto-load and save a KMI fallback
    Enable {
        /// KMI to use if boot-time KMI detection fails
        #[arg(long)]
        kmi: Option<String>,
    },
    /// Disable automatic SUSFS LKM loading
    Disable,
    /// Show whether automatic loading is enabled
    Status,
}

#[derive(clap::Subcommand, Debug)]
enum Initrc {
    /// Regenerate preinit rc file
    Refresh,
}

pub fn run() -> Result<()> {
    android_logger::init_once(
        Config::default()
            .with_max_level(crate::debug_select!(LevelFilter::Trace, LevelFilter::Info))
            .with_tag("KernelSU Next"),
    );

    ksucalls::setup_sigsys_handler();

    // the kernel executes su with argv[0] = "su" and replace it with us
    let arg0 = std::env::args().next().unwrap_or_default();
    if arg0 == "su" || arg0.ends_with("/su") {
        return crate::su::root_shell();
    }

    if arg0.ends_with("resetprop") {
        let all_args: Vec<String> = std::env::args().collect();
        crate::resetprop::resetprop_main(&all_args)
    }

    let cli = Args::parse();

    log::info!("command: {:?}", cli.command);

    let result = match cli.command {
        Commands::WorkbenchWorker => crate::lease::worker(),
        Commands::Workbench { command } => {
            let root = crate::workbench::root()?;
            let sets = crate::module_sets::Sets::system();
            let value = match command {
                WorkbenchCommand::Status => {
                    let mut scopes = Vec::new();
                    if let std::result::Result::Ok(rd) = std::fs::read_dir(root.join("scopes")) {
                        for entry in rd.flatten() {
                            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                                scopes.push(entry.file_name().to_string_lossy().to_string());
                            }
                        }
                    }
                    let kpatch_ready = std::path::Path::new("/data/adb/ksu/bin/kpatch").is_file();
                    serde_json::json!({
                        "sets": sets.report().unwrap_or_else(|e| serde_json::json!({"error": e.to_string()})),
                        "scopes": scopes,
                        "bootloop": crate::bootloop_protect::status().unwrap_or_default(),
                        "oneshot": crate::oneshot::status().unwrap_or_default(),
                        "rollback": crate::module_rollback::list().unwrap_or_default(),
                        "kpatch_ready": kpatch_ready,
                        "workbench_revision": 3,
                        "boot_daemon_ready": crate::workbench::boot_daemon_ready(),
                        "daemon_version": "lsud1.0b"
                    })
                }
                WorkbenchCommand::DaemonSync => {
                    crate::utils::install(None)?;
                    anyhow::ensure!(crate::workbench::boot_daemon_ready(), "Boot daemon still differs after installation");
                    serde_json::json!({"boot_daemon_ready": true})
                },
                WorkbenchCommand::SetSave { file } => {
                    let _guard = crate::workbench::lock(&root)?;
                    sets.save(crate::workbench::load(&file)?)?;
                    sets.report()?
                }
                WorkbenchCommand::SetDelete { id } => {
                    let _guard = crate::workbench::lock(&root)?;
                    sets.delete(&id)?;
                    sets.report()?
                }
                WorkbenchCommand::SetQueue { id } => {
                    let _guard = crate::workbench::lock(&root)?;
                    anyhow::ensure!(crate::workbench::boot_daemon_ready(), "Boot daemon is outdated; finish daemon installation before queuing module sets");
                    sets.queue(&id, &crate::workbench::boot_id()?)?;
                    if let Err(error) = crate::workbench::event("module_set_queued", serde_json::json!({"id": id})) {
                        log::warn!("Module set queued, but event metadata could not be stored: {error:#}");
                    }
                    sets.report()?
                }
                WorkbenchCommand::SetCancel => {
                    let _guard = crate::workbench::lock(&root)?;
                    sets.cancel(&crate::workbench::boot_id()?)?;
                    sets.report()?
                }
                WorkbenchCommand::ScopeCreate { id } => {
                    crate::lease::create_scope(&root, &id)?;
                    serde_json::json!({"scope": id, "directory": root.join("scopes").join(id)})
                }
                WorkbenchCommand::ScopeInfo { id } => crate::lease::scope_info(&root, &id)?,
                WorkbenchCommand::LeasePreview { file } => crate::lease::preview(&root, &crate::workbench::load(&file)?)?,
                WorkbenchCommand::LeaseConfirmed { file } => {
                    let approval: crate::ledger::ApprovedTask = crate::workbench::load(&file)?;
                    approval.task.validate()?;
                    crate::lease::create_scope(&root, &approval.task.scope)?;
                    crate::ledger::run_approved(&root, approval)?
                },
                WorkbenchCommand::IsolationTest => {
                    let task = crate::lease::isolation_test_task();
                    let expected_before = task.changed_files().into_iter().map(|name| (name, None)).collect();
                    crate::lease::create_scope(&root, &task.scope)?;
                    crate::ledger::run_approved(&root, crate::ledger::ApprovedTask { task, expected_before })?
                },
                WorkbenchCommand::Lease { file } => {
                    let task: crate::lease::Task = crate::workbench::load(&file)?;
                    task.validate()?;
                    crate::lease::create_scope(&root, &task.scope)?;
                    crate::ledger::run(&root, task, None)?
                },
                WorkbenchCommand::LabAnalyze { zip } => crate::module_lab::analyze(&zip, std::path::Path::new(crate::defs::MODULE_DIR))?.report,
                WorkbenchCommand::LabTrial { zip } => crate::module_lab::trial(&root, &zip, std::path::Path::new(crate::defs::MODULE_DIR))?,
                WorkbenchCommand::Ledger => crate::ledger::report(&root)?,
                WorkbenchCommand::Session { id } => crate::ledger::detail(&root, &id)?,
                WorkbenchCommand::UndoPreview { id } => crate::ledger::preview(&root, &id)?,
                WorkbenchCommand::UndoApply { id } => crate::ledger::undo(&root, &id)?,
                WorkbenchCommand::BootloopStatus => crate::bootloop_protect::status()?,
                WorkbenchCommand::BootloopConfig { file } => crate::bootloop_protect::configure_from_file(&file)?,
                WorkbenchCommand::BootloopRestore => crate::bootloop_protect::restore_quarantined()?,
                WorkbenchCommand::BootloopClear => crate::bootloop_protect::clear_quarantine()?,
                WorkbenchCommand::BootloopWatchdog => {
                    crate::bootloop_protect::run_watchdog_blocking()?;
                    serde_json::json!({"ok": true})
                }
                WorkbenchCommand::IdcheckZip { zip, expected } => {
                    crate::id_checker::verify_zip(&zip, expected.as_deref())?
                }
                WorkbenchCommand::IdcheckInstalled { id } => {
                    crate::id_checker::check_installed(id.as_deref())?
                }
                WorkbenchCommand::IdcheckBaseline => crate::id_checker::snapshot_all_baselines()?,
                WorkbenchCommand::OneshotStatus => crate::oneshot::status()?,
                WorkbenchCommand::OneshotApps => {
                    serde_json::json!({ "apps": crate::oneshot::list_candidate_apps() })
                }
                WorkbenchCommand::OneshotGrant { file } => crate::oneshot::grant_from_file(&file)?,
                WorkbenchCommand::OneshotRevoke { uid } => crate::oneshot::revoke(uid)?,
                WorkbenchCommand::OneshotGuard { uid, expires_ms } => {
                    crate::oneshot::run_guard_blocking(uid, expires_ms)?;
                    serde_json::json!({"ok": true})
                }
                WorkbenchCommand::RollbackList => crate::module_rollback::list()?,
                WorkbenchCommand::RollbackSnapshot => crate::module_rollback::snapshot_all_installed()?,
                WorkbenchCommand::RollbackRestore { id, seq } => {
                    let _guard = crate::workbench::lock(&root)?;
                    crate::module_rollback::restore_version(&id, seq)?
                }
                WorkbenchCommand::RollbackDelete { id, seq } => {
                    let _guard = crate::workbench::lock(&root)?;
                    crate::module_rollback::delete_version(&id, seq)?
                }
            };
            crate::workbench::output(&value)
        }
        Commands::PostFsData => init_event::on_post_fs_data(),
        Commands::BootCompleted => {
            init_event::on_boot_completed();
            Ok(())
        }

        Commands::Module { command } => {
            let _transaction_guard = if matches!(&command,
                Module::Install { .. } | Module::Restore { .. } | Module::Uninstall { .. }
                | Module::Enable { .. } | Module::Disable { .. } | Module::Action { .. }
            ) {
                Some(crate::module_sets::mutation_guard()?)
            } else { None };
            utils::switch_mnt_ns(1)?;
            match command {
                Module::Install { zip } => module::install_module(&zip),
                Module::Restore { id } => module::restore_module(&id),
                Module::Uninstall { id } => module::uninstall_module(&id),
                Module::Enable { id } => module::enable_module(&id),
                Module::Disable { id } => module::disable_module(&id),
                Module::Action { id } => module::run_action(&id),
                Module::Metamodule => module::is_metamodule_installed(),
                Module::List => module::list_modules(),
                Module::Risk { command } => match command {
                    RiskCmd::Enable => risk::set_risk_detection_enabled(true),
                    RiskCmd::Disable => risk::set_risk_detection_enabled(false),
                    RiskCmd::Status => risk::risk_detection_status(),
                },
                Module::Config { internal, command } => {
                    let module_id = match internal {
                        Some(internal_name) => format!("internal.{internal_name}"),
                        None => std::env::var("KSU_MODULE").map_err(|_| {
                            anyhow::anyhow!(
                                "This command must be run in the context of a module or passed --internal <name>"
                            )
                        })?,
                    };
                    crate::module::validate_module_id(&module_id)?;

                    match command {
                        ModuleConfigCmd::Get { key } => {
                            // Use merge_configs to respect priority (temp overrides persist)
                            let config = module_config::merge_configs(&module_id)?;
                            match config.get(&key) {
                                Some(value) => {
                                    println!("{value}");
                                    Ok(())
                                }
                                None => anyhow::bail!("Key '{key}' not found"),
                            }
                        }
                        ModuleConfigCmd::Set {
                            key,
                            value,
                            stdin,
                            temp,
                        } => {
                            // Validate key at CLI layer for better user experience
                            module_config::validate_config_key(&key)?;

                            // Read value from stdin or argument
                            let value_str = match value {
                                Some(v) if !stdin => v,
                                _ => {
                                    // Read from stdin
                                    use std::io::Read;
                                    let mut buffer = String::new();
                                    std::io::stdin()
                                        .read_to_string(&mut buffer)
                                        .context("Failed to read from stdin")?;
                                    buffer
                                }
                            };

                            // Validate value
                            module_config::validate_config_value(&value_str)?;

                            let config_type = if temp {
                                module_config::ConfigType::Temp
                            } else {
                                module_config::ConfigType::Persist
                            };
                            module_config::set_config_value(
                                &module_id,
                                &key,
                                &value_str,
                                config_type,
                            )
                        }
                        ModuleConfigCmd::List => {
                            let config = module_config::merge_configs(&module_id)?;
                            if config.is_empty() {
                                println!("No config entries found");
                            } else {
                                for (key, value) in config {
                                    println!("{key}={value}");
                                }
                            }
                            Ok(())
                        }
                        ModuleConfigCmd::Delete { key, temp } => {
                            let config_type = if temp {
                                module_config::ConfigType::Temp
                            } else {
                                module_config::ConfigType::Persist
                            };
                            module_config::delete_config_value(&module_id, &key, config_type)
                        }
                        ModuleConfigCmd::Clear { temp } => {
                            let config_type = if temp {
                                module_config::ConfigType::Temp
                            } else {
                                module_config::ConfigType::Persist
                            };
                            module_config::clear_config(&module_id, config_type)
                        }
                    }
                }
            }
        }
        Commands::FlightRecorder { command } => match command {
            FlightRecorderCommand::Enable => crate::flight_recorder::set_enabled(true),
            FlightRecorderCommand::Disable => crate::flight_recorder::set_enabled(false),
            FlightRecorderCommand::Report => crate::flight_recorder::report(),
            FlightRecorderCommand::Clear => crate::flight_recorder::clear(),
        },
        Commands::Install { libadbroot } => utils::install(libadbroot),
        Commands::Unload => crate::unload::unload(),
        Commands::Uninstall { package_name } => utils::uninstall(&package_name),
        Commands::Sepolicy { command } => match command {
            Sepolicy::Patch { sepolicy } => crate::sepolicy::live_patch(&sepolicy),
            Sepolicy::Apply { file } => crate::sepolicy::apply_file(file),
            Sepolicy::Check { sepolicy } => crate::sepolicy::check_rule(&sepolicy),
        },
        Commands::LateLoad {
            package_name,
            kmi,
            allow_shell,
        } => crate::late_load::run(&package_name, kmi, allow_shell),
        Commands::Services => {
            if ksucalls::get_version() <= 0 {
                info!("KernelSU Next not available, exiting services");
                std::process::exit(0);
            }
            init_event::on_services();
            Ok(())
        }
        Commands::Sulogd => sulog::run_sulogd(),
        Commands::Profile { command } => match command {
            Profile::Get { package, uid } => crate::profile::get_profile(&package, uid),
            Profile::Set { file } => crate::profile::set_profile(file.as_deref()),
            Profile::GetSepolicy { package } => crate::profile::get_sepolicy(package),
            Profile::SetSepolicy { package, policy } => {
                crate::profile::set_sepolicy(package, policy)
            }
            Profile::GetTemplate { id } => crate::profile::get_template(id),
            Profile::SetTemplate { id, template } => crate::profile::set_template(id, template),
            Profile::DeleteTemplate { id } => crate::profile::delete_template(id),
            Profile::ListTemplates => crate::profile::list_templates(),
        },

        Commands::Feature { command } => match command {
            Feature::Get { id, config } => {
                if config {
                    crate::feature::get_feature_config(&id)
                } else {
                    crate::feature::get_feature(&id)
                }
            }
            Feature::Set { id, value } => crate::feature::set_feature(&id, value),
            Feature::List => {
                crate::feature::list_features();
                Ok(())
            }
            Feature::Check { id } => crate::feature::check_feature(&id),
            Feature::Load => crate::feature::load_config_and_apply(),
            Feature::Save => crate::feature::save_config(),
        },

        Commands::Debug { command } => match command {
            Debug::SetManager { apk } => debug::set_manager(&apk),
            Debug::GetSign { apk } => {
                let sign = apk_sign::get_apk_signature(&apk)?;
                println!("size: {:#x}, hash: {}", sign.0, sign.1);
                Ok(())
            }
            Debug::Version => {
                println!("Kernel Version: {}", ksucalls::get_version());
                Ok(())
            }
            Debug::Su { global_mnt } => crate::su::grant_root(global_mnt),
            Debug::Test => assets::ensure_binaries(false),
            Debug::ExtractBinary { name, path } => {
                let data = assets::get_asset_data(&name)?;
                utils::ensure_binary(&path, &data, false)
            }
            Debug::Mark { command } => match command {
                MarkCommand::Get { pid } => debug::mark_get(pid),
                MarkCommand::Mark { pid } => debug::mark_set(pid),
                MarkCommand::Unmark { pid } => debug::mark_unset(pid),
                MarkCommand::Refresh => debug::mark_refresh(),
            },
            Debug::Sulogd => sulog::ensure_sulogd_running(),
            Debug::Info => {
                let info = ksucalls::get_info();
                println!("version: {}", info.version);
                println!("flags: 0x{:x}", info.flags);
                println!("uapi_version: {}", info.uapi_version);
                println!("features: 0x{:x}", info.features);
                println!("lkm: {}", ksucalls::is_lkm());
                println!(
                    "bundled: {}",
                    (info.flags & ksu_uapi::KSU_GET_INFO_FLAG_BUNDLED) != 0
                );
                println!("late_load: {}", ksucalls::is_late_load());
                println!("runtime_mode: {}", ksucalls::runtime_mode());
                println!(
                    "pr_build: {}",
                    (info.flags & ksu_uapi::KSU_GET_INFO_FLAG_PR_BUILD) != 0
                );
                Ok(())
            }
        },

        Commands::BootPatch(boot_patch) => crate::boot_patch::patch(boot_patch),

        Commands::BootInfo { command } => match command {
            BootInfo::CurrentKmi => {
                let kmi = crate::boot_patch::get_current_kmi()?;
                println!("{kmi}");
                // return here to avoid printing the error message
                return Ok(());
            }
            BootInfo::SupportedKmis => {
                let kmi = crate::assets::list_supported_kmi();
                for kmi in &kmi {
                    println!("{kmi}");
                }
                return Ok(());
            }
            BootInfo::IsAbDevice => {
                let val = crate::utils::getprop("ro.build.ab_update")
                    .unwrap_or_else(|| String::from("false"));
                let is_ab = val.trim().to_lowercase() == "true";
                println!("{}", if is_ab { "true" } else { "false" });
                return Ok(());
            }
            BootInfo::DefaultPartition => {
                let kmi = crate::boot_patch::get_current_kmi().unwrap_or_else(|_| String::new());
                let name = crate::boot_patch::choose_boot_partition(&kmi, false, &None);
                println!("{name}");
                return Ok(());
            }
            BootInfo::SlotSuffix { ota } => {
                let suffix = crate::boot_patch::get_slot_suffix(ota);
                println!("{suffix}");
                return Ok(());
            }
            BootInfo::AvailablePartitions => {
                let parts = crate::boot_patch::list_available_partitions();
                for p in &parts {
                    println!("{p}");
                }
                return Ok(());
            }
        },
        Commands::BootRestore(boot_restore) => crate::boot_patch::restore(boot_restore),
        Commands::BootPatchV2(patch) => crate::lkm_image::patch_boot(&patch),
        Commands::Resetprop { args } => {
            let mut full_args = vec!["resetprop".to_string()];
            full_args.extend(args);
            crate::resetprop::resetprop_main(&full_args)
        }
        Commands::SoftReboot => crate::soft_reboot::soft_reboot(),

        Commands::Insmod { module, params } => debug::insmod(&module, &params),

        Commands::Susfs { command } => match command {
            SusfsAction::Load { kmi } => crate::susfsd::load(kmi.as_deref()),
            SusfsAction::Unload => crate::susfsd::unload(),
            SusfsAction::Autoload { command } => match command {
                SusfsAutoloadAction::Enable { kmi } => {
                    susfsd::set_autoload(true, kmi.as_deref())
                }
                SusfsAutoloadAction::Disable => susfsd::set_autoload(false, None),
                SusfsAutoloadAction::Status => {
                    println!("{}", if susfsd::autoload_enabled()? { "enabled" } else { "disabled" });
                    Ok(())
                }
            },
            SusfsAction::Support => susfsd::show_features(true),
            SusfsAction::Version => susfsd::show_version(),
            SusfsAction::Variant => susfsd::show_variant(),
            SusfsAction::Features => susfsd::show_features(false),
        },

        Commands::Kernel { command } => match command {
            Kernel::NukeExt4Sysfs { mnt } => ksucalls::nuke_ext4_sysfs(&mnt),
            Kernel::Umount { command } => match command {
                UmountOp::Add { mnt, flags } => ksucalls::umount_list_add(&mnt, flags),
                UmountOp::Del { mnt } => ksucalls::umount_list_del(&mnt),
                UmountOp::Wipe => ksucalls::umount_list_wipe(),
            },
            Kernel::NotifyModuleMounted => {
                ksucalls::report_module_mounted();
                Ok(())
            }
        },
        Commands::Initrc { command } => match command {
            Initrc::Refresh => regenerate_preinit_rc(),
        },
    };

    if let Err(e) = &result {
        log::error!("Error: {e:?}");
    }
    result
}
