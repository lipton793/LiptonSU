//! A finite file-task executor, NOT an arbitrary root shell.
//! Each worker unshares mount/network namespaces, chroots into a managed scope,
//! drops capabilities and inherited fds, and installs an allowlist seccomp filter.
//! clone/fork/exec/socket/mount/ioctl are absent from that filter.
use crate::workbench as wb;
use anyhow::{Result, ensure, Context};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

pub const MAX_TEXT: usize = 16 * 1024;
pub const MAX_OPS: usize = 16;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Operation {
    ReadText { file: String },
    WriteText { file: String, text: String },
    RemoveFile { file: String },
}
impl Operation {
    pub fn file(&self) -> &str {
        match self { Self::ReadText { file } | Self::WriteText { file, .. } | Self::RemoveFile { file } => file }
    }
    pub fn changes(&self) -> bool { !matches!(self, Self::ReadText { .. }) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub scope: String,
    pub seconds: u32,
    pub application_label: String,
    #[serde(default)]
    pub module_id: Option<String>,
    pub operations: Vec<Operation>,
}

pub fn valid_file(file: &str) -> Result<()> {
    ensure!(!file.is_empty() && file.len() <= 96 && file.trim() == file && file != "." && file != ".."
        && !file.starts_with(".lsud-")
        && file.chars().all(|c| c.is_alphanumeric() || "._- ".contains(c)), "Only regular filenames within the selected scope are supported");
    Ok(())
}

impl Task {
    pub fn validate(&self) -> Result<()> {
        wb::valid_id(&self.scope)?;
        ensure!((1..=30).contains(&self.seconds), "Lease must be between 1 and 30 seconds");
        ensure!(!self.application_label.is_empty() && self.application_label.len() <= 128, "Application label is required (self-reported, not attested)");
        if let Some(module) = &self.module_id {
            ensure!(!module.is_empty() && module.len() <= 128
                && module.bytes().all(|x| x.is_ascii_alphanumeric() || b"._-".contains(&x)) && module != "." && module != "..", "Invalid module label");
        }
        ensure!(!self.operations.is_empty() && self.operations.len() <= MAX_OPS, "Task operation count must be 1..16");
        for operation in &self.operations {
            valid_file(operation.file())?;
            if let Operation::WriteText { text, .. } = operation { ensure!(text.len() <= MAX_TEXT, "Text is too large"); }
        }
        Ok(())
    }
    pub fn changed_files(&self) -> BTreeSet<String> {
        self.operations.iter().filter(|o| o.changes()).map(|o| o.file().into()).collect()
    }
}

pub fn isolation_test_task() -> Task {
    let file = format!("probe-{}.txt", wb::id());
    Task {
        scope: "isolation-check".into(), seconds: 5,
        application_label: "LiptonSU isolation self-test".into(), module_id: None,
        operations: vec![
            Operation::WriteText { file: file.clone(), text: "LiptonSU isolated file task".into() },
            Operation::ReadText { file: file.clone() },
            Operation::RemoveFile { file },
        ],
    }
}

#[repr(C)]
struct OpenHow { flags: u64, mode: u64, resolve: u64 }
fn open_beneath(root: i32, name: &str, flags: i32, mode: u32) -> Result<File> {
    let name = CString::new(name)?;
    let how = OpenHow { flags: (flags | libc::O_CLOEXEC | libc::O_NOFOLLOW) as u64,
        mode: mode as u64, resolve: 0x01 | 0x04 | 0x08 }; // NO_XDEV | NO_SYMLINKS | BENEATH
    let fd = unsafe { libc::syscall(libc::SYS_openat2, root, name.as_ptr(), &how, std::mem::size_of::<OpenHow>()) };
    if fd < 0 { return Err(std::io::Error::last_os_error().into()); }
    Ok(unsafe { File::from_raw_fd(fd as i32) })
}

fn read_file(root: i32, name: &str) -> Result<Option<String>> {
    valid_file(name)?;
    match open_beneath(root, name, libc::O_RDONLY | libc::O_NONBLOCK, 0) {
        Ok(file) => {
            let metadata = file.metadata()?;
            ensure!(metadata.is_file() && metadata.nlink() == 1, "Only single-link regular files are supported");
            ensure!(metadata.mode() & 0o777 == 0o600, "Managed task files must have mode 0600");
            ensure!(metadata.len() <= MAX_TEXT as u64, "Existing file is too large");
            let mut text = String::new();
            file.take(MAX_TEXT as u64 + 1).read_to_string(&mut text)?;
            ensure!(text.len() <= MAX_TEXT, "File grew beyond limit");
            Ok(Some(text))
        }
        Err(error) if error.downcast_ref::<std::io::Error>().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) => Ok(None),
        Err(error) => Err(error),
    }
}

fn open_scope(root: &Path, scope: &str) -> Result<File> {
    wb::valid_id(scope)?;
    let scopes = root.join("scopes");
    wb::private_dir(&scopes)?;
    let directory = File::open(&scopes)?;
    open_beneath(directory.as_raw_fd(), scope, libc::O_RDONLY | libc::O_DIRECTORY, 0)
}

pub fn create_scope(root: &Path, scope: &str) -> Result<()> {
    wb::valid_id(scope)?;
    let _guard = wb::lock(root)?;
    let scopes = root.join("scopes");
    wb::private_dir(&scopes)?;
    ensure!(scopes.join(scope).exists() || fs::read_dir(&scopes)?.count() < 64, "Scope limit reached");
    wb::private_dir(&scopes.join(scope))
}

pub fn capture(root: &Path, task: &Task) -> Result<BTreeMap<String, Option<String>>> {
    let directory = open_scope(root, &task.scope)?;
    task.changed_files().into_iter().map(|name| Ok((name.clone(), read_file(directory.as_raw_fd(), &name)?))).collect()
}

pub fn scope_info(root: &Path, scope: &str) -> Result<Value> {
    wb::valid_id(scope)?;
    let path = root.join("scopes").join(scope);
    if !path.exists() { return Ok(json!({"scope": scope, "exists": false, "files": []})); }
    let _directory = open_scope(root, scope)?;
    let mut files = Vec::new();
    for entry in fs::read_dir(path)?.take(256) {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        if valid_file(&name).is_err() || !entry.file_type()?.is_file() { continue; }
        let metadata = entry.metadata()?;
        files.push(json!({"name": name, "bytes": metadata.len(),
            "supported": metadata.nlink() == 1 && metadata.mode() & 0o777 == 0o600 && metadata.len() <= MAX_TEXT as u64}));
    }
    files.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(json!({"scope": scope, "exists": true, "files": files, "listing_limit": 256}))
}

pub fn preview(root: &Path, task: &Task) -> Result<Value> {
    task.validate()?;
    let _guard = wb::lock(root)?;
    let exists = root.join("scopes").join(&task.scope).exists();
    let directory = if exists { Some(open_scope(root, &task.scope)?) } else { None };
    let mut initial = BTreeMap::new();
    let mut state = BTreeMap::new();
    let mut operations = Vec::new();
    for operation in &task.operations {
        let name = operation.file();
        if !state.contains_key(name) {
            let value = match &directory {
                Some(dir) => read_file(dir.as_raw_fd(), name)?,
                None => None,
            };
            initial.insert(name.to_string(), value.clone());
            state.insert(name.to_string(), value);
        }
        let before = state[name].clone();
        let (kind, after) = match operation {
            Operation::ReadText { .. } => {
                ensure!(before.is_some(), "File not found in selected scope: {name}");
                ("read_text", before.clone())
            }
            Operation::WriteText { text, .. } => ("write_text", Some(text.clone())),
            Operation::RemoveFile { .. } => ("remove_file", None),
        };
        operations.push(json!({"op": kind, "file": name, "before": before, "after": after}));
        state.insert(name.to_string(), after);
    }
    let changed = state.iter().filter(|(name, after)| initial.get(*name) != Some(*after)).count();
    let expected_before: BTreeMap<_, _> = task.changed_files().into_iter()
        .map(|name| (name.clone(), initial[&name].clone())).collect();
    Ok(json!({"scope": task.scope, "scope_will_be_created": !exists, "seconds": task.seconds,
        "operations": operations, "expected_before": expected_before, "changed_files": changed, "executed": false,
        "isolation": "mount+net namespaces; chroot; dropped capabilities; no_new_privs; seccomp; no children/exec",
        "notice": "Preview does not execute the task. Isolation is established and checked again at execution."}))
}

pub fn boottime_ns() -> Result<u64> {
    let mut time: libc::timespec = unsafe { std::mem::zeroed() };
    ensure!(unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) } == 0, "CLOCK_BOOTTIME unavailable");
    Ok((time.tv_sec as u64).saturating_mul(1_000_000_000).saturating_add(time.tv_nsec as u64))
}

fn limit(resource: u32, amount: u64) -> Result<()> {
    let limits = libc::rlimit { rlim_cur: amount as _, rlim_max: amount as _ };
    ensure!(unsafe { libc::setrlimit(resource as _, &limits) } == 0, "Resource limit failed: {}", std::io::Error::last_os_error());
    Ok(())
}

fn filter() -> Result<()> {
    // Load audit architecture first: a mismatched ABI never reaches syscall dispatch.
    #[cfg(target_arch = "aarch64")]
    const ARCH: u32 = 0xc00000b7;
    #[cfg(target_arch = "x86_64")]
    const ARCH: u32 = 0xc000003e;
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    const ARCH: u32 = 0;
    ensure!(ARCH != 0, "Unsupported worker architecture");
    // Bionic's libc bindings name these fstat64/fstatat64 on arm64.
    #[cfg(target_arch = "aarch64")]
    const STAT_CALLS: [libc::c_long; 4] = [80, 79, 44, 46]; // fstat, fstatat, fstatfs, ftruncate
    #[cfg(target_arch = "x86_64")]
    const STAT_CALLS: [libc::c_long; 4] = [5, 262, 138, 77];
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    const STAT_CALLS: [libc::c_long; 4] = [-1, -1, -1, -1];
    let stmt = |code, k| libc::sock_filter { code, jt: 0, jf: 0, k };
    let mut code = vec![
        stmt(0x20, 4), // LD arch
        libc::sock_filter { code: 0x15, jt: 1, jf: 0, k: ARCH },
        stmt(0x06, 0x80000000), // KILL_PROCESS
        stmt(0x20, 0), // LD syscall
    ];
    let allowed = [
        libc::SYS_read, libc::SYS_write, libc::SYS_readv, libc::SYS_writev,
        libc::SYS_pread64, libc::SYS_pwrite64, libc::SYS_close,
        STAT_CALLS[0], STAT_CALLS[1], libc::SYS_statx, STAT_CALLS[2],
        libc::SYS_openat2, libc::SYS_lseek, STAT_CALLS[3],
        libc::SYS_fsync, libc::SYS_fdatasync,
        libc::SYS_renameat2, libc::SYS_unlinkat, libc::SYS_fcntl,
        libc::SYS_brk, libc::SYS_mmap, libc::SYS_munmap, libc::SYS_mprotect,
        libc::SYS_mremap, libc::SYS_madvise, libc::SYS_futex, libc::SYS_sched_yield,
        libc::SYS_clock_gettime, libc::SYS_getrandom,
        libc::SYS_rt_sigreturn, libc::SYS_rt_sigprocmask, libc::SYS_rt_sigaction, libc::SYS_sigaltstack,
        libc::SYS_exit, libc::SYS_exit_group,
        libc::SYS_getpid, libc::SYS_gettid,
        libc::SYS_getuid, libc::SYS_geteuid, libc::SYS_getgid, libc::SYS_getegid,
    ];
    for syscall in allowed {
        code.push(libc::sock_filter { code: 0x15, jt: 0, jf: 1, k: syscall as u32 });
        code.push(stmt(0x06, 0x7fff0000)); // ALLOW
    }
    code.push(stmt(0x06, 0x00050000 | libc::EPERM as u32));
    let program = libc::sock_fprog { len: code.len() as u16, filter: code.as_mut_ptr() };
    ensure!(unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) } == 0, "no_new_privs failed");
    ensure!(unsafe { libc::prctl(libc::PR_SET_SECCOMP, 2, &program) } == 0, "seccomp filter failed");
    Ok(())
}

fn isolate(scope: &Path) -> Result<File> {
    ensure!(unsafe { libc::unshare(libc::CLONE_NEWNS | libc::CLONE_NEWNET) } == 0,
        "Mount/network namespace isolation unavailable: {}", std::io::Error::last_os_error());
    let slash = CString::new("/")?;
    ensure!(unsafe { libc::mount(std::ptr::null(), slash.as_ptr(), std::ptr::null(), (libc::MS_REC | libc::MS_PRIVATE) as _, std::ptr::null()) } == 0,
        "Cannot make mount namespace private");
    let scope = CString::new(scope.as_os_str().as_encoded_bytes())?;
    ensure!(unsafe { libc::chdir(scope.as_ptr()) } == 0 && unsafe { libc::chroot(c".".as_ptr()) } == 0
        && unsafe { libc::chdir(slash.as_ptr()) } == 0, "Cannot enter selected scope");
    if unsafe { libc::syscall(libc::SYS_close_range, 3_u32, u32::MAX, 0_u32) } != 0 {
        for fd in 3..1024 {
            unsafe { libc::close(fd); }
        }
    }
    let directory = File::open("/")?;
    limit(libc::RLIMIT_CORE as u32, 0)?;
    // Do NOT set low RLIMIT_AS on Android Bionic: scudo reserves multi-GiB PROT_NONE arenas.
    limit(libc::RLIMIT_DATA as u32, 256 * 1024 * 1024)?;
    limit(libc::RLIMIT_FSIZE as u32, 64 * 1024)?;
    limit(libc::RLIMIT_NOFILE as u32, 64)?;
    limit(libc::RLIMIT_CPU as u32, 5)?;
    // NOROOT + lock, NO_SETUID_FIXUP + lock. No exec/fork exists after seccomp.
    ensure!(unsafe { libc::prctl(libc::PR_SET_SECUREBITS, 0x0f, 0, 0, 0) } == 0, "Cannot lock securebits");
    ensure!(unsafe { libc::prctl(47, 4, 0, 0, 0) } == 0, "Cannot clear ambient capabilities");
    for capability in 0..64 {
        let result = unsafe { libc::prctl(libc::PR_CAPBSET_DROP, capability, 0, 0, 0) };
        if result != 0 {
            ensure!(std::io::Error::last_os_error().raw_os_error() == Some(libc::EINVAL), "Cannot drop bounding capability");
        }
    }
    #[repr(C)] struct Header { version: u32, pid: i32 }
    #[repr(C)] #[derive(Clone, Copy)] struct Cap { effective: u32, permitted: u32, inheritable: u32 }
    let header = Header { version: 0x20080522, pid: 0 };
    let capabilities = [Cap { effective: 0, permitted: 0, inheritable: 0 }; 2];
    ensure!(unsafe { libc::syscall(libc::SYS_capset, &header, capabilities.as_ptr()) } == 0, "Cannot drop capabilities");
    ensure!(unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) } == 0, "Cannot retain parent-death guard");
    filter()?;
    Ok(directory)
}

fn execute(directory: &File, task: &Task, deadline: u64) -> Result<Value> {
    let mut results = Vec::new();
    for (index, operation) in task.operations.iter().enumerate() {
        ensure!(boottime_ns()? < deadline, "Lease deadline reached");
        let name = operation.file();
        let old = read_file(directory.as_raw_fd(), name)?;
        match operation {
            Operation::ReadText { .. } => {
                ensure!(old.is_some(), "File not found in selected scope: {name}");
                results.push(json!({"file": name, "text": old}));
            }
            Operation::WriteText { text, .. } => {
                let temporary = format!(".lsud-write-{}-{index}", std::process::id());
                let mut file = open_beneath(directory.as_raw_fd(), &temporary, libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL, 0o600)?;
                file.write_all(text.as_bytes())?;
                file.sync_all()?;
                let source = CString::new(temporary)?;
                let target = CString::new(name)?;
                ensure!(unsafe { libc::syscall(libc::SYS_renameat2, directory.as_raw_fd(), source.as_ptr(), directory.as_raw_fd(), target.as_ptr(), 0) } == 0,
                    "Atomic task write failed");
                directory.sync_all()?;
                results.push(json!({"file": name, "written_bytes": text.len()}));
            }
            Operation::RemoveFile { .. } => {
                if old.is_some() {
                    let name = CString::new(name)?;
                    ensure!(unsafe { libc::unlinkat(directory.as_raw_fd(), name.as_ptr(), 0) } == 0, "Task remove failed");
                    directory.sync_all()?;
                }
                results.push(json!({"file": name, "removed": old.is_some()}));
            }
        }
    }
    Ok(json!({"operations": results, "isolation": "mount+net namespaces; chroot; no capabilities; no_new_privs; seccomp; no children or exec"}))
}

pub fn worker() -> Result<()> {
    ensure!(unsafe { libc::geteuid() } == 0, "Root required");
    let mut bytes = Vec::new();
    std::io::stdin().take(wb::MAX_JSON as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= wb::MAX_JSON, "Worker input too large");
    let request: WorkerRequest = serde_json::from_slice(&bytes)?;
    let task = request.task;
    task.validate()?;
    let now = boottime_ns()?;
    ensure!(request.deadline > now && request.deadline <= now.saturating_add(30_000_000_000), "Invalid or expired worker deadline");
    let root = Path::new(wb::ROOT);
    // Resolve through openat2 before chroot; the managed scopes root is root-only.
    let scope = open_scope(root, &task.scope)?;
    let canonical = root.join("scopes").join(&task.scope).canonicalize()?;
    ensure!(canonical.starts_with(root.join("scopes")) && scope.metadata()?.is_dir(), "Invalid scope");
    let directory = isolate(&canonical)?;
    let result = execute(&directory, &task, request.deadline);
    // The syscall policy is permanent. Do not return into general daemon code.
    let output = match result {
        Ok(value) => json!({"ok": true, "result": value}),
        Err(error) => json!({"ok": false, "error": format!("{error:#}")}),
    };
    let success = output["ok"] == true;
    let _ = serde_json::to_writer(std::io::stdout().lock(), &output);
    unsafe { libc::_exit(if success { 0 } else { 1 }) }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkerRequest { task: Task, deadline: u64 }

struct KillOnDrop(Child);
impl std::ops::Deref for KillOnDrop {
    type Target = Child;
    fn deref(&self) -> &Child { &self.0 }
}
impl std::ops::DerefMut for KillOnDrop {
    fn deref_mut(&mut self) -> &mut Child { &mut self.0 }
}
impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub fn supervise(task: &Task) -> Result<Value> {
    task.validate()?;
    let deadline = boottime_ns()?.saturating_add(task.seconds as u64 * 1_000_000_000);
    let parent = unsafe { libc::getpid() };
    let mut command = Command::new(std::env::current_exe()?);
    command.arg("workbench-worker").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) != 0 || libc::getppid() != parent {
                return Err(std::io::Error::other("Parent lifetime guard unavailable"));
            }
            Ok(())
        });
    }
    watch(command, task, deadline)
}

fn watch(mut command: Command, task: &Task, deadline: u64) -> Result<Value> {
    let mut child = KillOnDrop(command.spawn().context("Start isolated worker")?);
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(wb::MAX_JSON as u64 + 1).read_to_end(&mut bytes);
        bytes
    });
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.take(65536).read_to_end(&mut bytes);
        bytes
    });
    let input = serde_json::to_vec(&WorkerRequest { task: task.clone(), deadline })?;
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let mut expired = false;
    let status = loop {
        if let Some(status) = child.try_wait()? { break status; }
        if boottime_ns()? >= deadline {
            expired = true;
            let _ = child.kill();
            break child.wait()?;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let output = reader.join().map_err(|_| anyhow::anyhow!("Worker output reader failed"))?;
    let errors = errors.join().map_err(|_| anyhow::anyhow!("Worker error reader failed"))?;
    let input_result = writer.join().map_err(|_| anyhow::anyhow!("Worker input writer failed"))?;
    ensure!(!expired, "Lease expired; worker killed and reaped");
    ensure!(status.success(), "Isolation/task failed: {} {}", String::from_utf8_lossy(&output), String::from_utf8_lossy(&errors));
    input_result?;
    let value: Value = serde_json::from_slice(&output)?;
    ensure!(value["ok"] == true, "Worker did not confirm successful isolated execution");
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn task_rejects_shell_network_mount_and_path_traversal() {
        for operation in [r#"{"op":"shell","command":"id"}"#, r#"{"op":"mount","file":"a"}"#, r#"{"op":"socket","file":"a"}"#] {
            assert!(serde_json::from_str::<Operation>(operation).is_err());
        }
        for file in ["../x", "/etc/passwd", "a/b", ".", "..", ".lsud-write-1"] { assert!(valid_file(file).is_err()); }
        assert!(valid_file("моя заметка.txt").is_ok());
        assert!(valid_file(" leading.txt").is_err());
    }
    #[test]
    fn secure_reads_refuse_symlinks_and_hardlinks() {
        let temp = tempfile::tempdir().unwrap();
        let dir = File::open(temp.path()).unwrap();
        let source = temp.path().join("source");
        fs::write(&source, "private").unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
        std::os::unix::fs::symlink(&source, temp.path().join("link")).unwrap();
        assert!(read_file(dir.as_raw_fd(), "link").is_err());
        fs::hard_link(&source, temp.path().join("hard")).unwrap();
        assert!(read_file(dir.as_raw_fd(), "hard").is_err());
    }
    #[test]
    fn preview_is_read_only_and_resolves_ordered_file_changes() {
        let temp = tempfile::tempdir().unwrap();
        let task = Task { scope: "new".into(), seconds: 5, application_label: "test".into(), module_id: None,
            operations: vec![
                Operation::WriteText { file: "a".into(), text: "one".into() },
                Operation::WriteText { file: "a".into(), text: "two".into() }
            ] };
        let result = preview(temp.path(), &task).unwrap();
        assert_eq!(result["changed_files"], 1);
        assert_eq!(result["operations"][1]["before"], "one");
        assert!(!temp.path().join("scopes/new").exists());
    }
    #[test]
    fn read_preview_refuses_missing_files() {
        let temp = tempfile::tempdir().unwrap();
        let task = Task { scope: "new".into(), seconds: 5, application_label: "test".into(), module_id: None,
            operations: vec![Operation::ReadText { file: "missing".into() }] };
        assert!(preview(temp.path(), &task).unwrap_err().to_string().contains("File not found"));
    }
    #[test]
    fn isolation_probe_is_a_finite_file_only_task_with_unique_names() {
        let task = isolation_test_task();
        task.validate().unwrap();
        assert_eq!(task.operations.len(), 3);
        assert_eq!(task.changed_files().len(), 1);
        assert_ne!(task.operations[0].file(), isolation_test_task().operations[0].file());
        assert!(matches!(task.operations.last().unwrap(), Operation::RemoveFile { .. }));
    }
    #[test]
    fn preview_reads_unicode_filenames_without_modifying_them() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        create_scope(root.path(), "personal").unwrap();
        let path = root.path().join("scopes/personal/моя заметка.txt");
        fs::write(&path, "до").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        let task = Task { scope: "personal".into(), seconds: 5, application_label: "test".into(), module_id: None,
            operations: vec![Operation::WriteText { file: "моя заметка.txt".into(), text: "после".into() }] };
        let value = preview(root.path(), &task).unwrap();
        assert_eq!(value["expected_before"]["моя заметка.txt"], "до");
        assert_eq!(fs::read_to_string(path).unwrap(), "до");
    }
    #[test]
    fn unsupported_syscalls_are_denied_in_a_separate_process() {
        // Fork only the TEST process. Production filters never allow fork/clone.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            if filter().is_err() { unsafe { libc::_exit(2) } }
            let socket = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
            let socket_denied = socket == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
            let fork = unsafe { libc::syscall(libc::SYS_clone, libc::SIGCHLD, 0, 0, 0, 0) };
            let fork_denied = fork == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
            let mount = unsafe { libc::syscall(libc::SYS_mount, 0, 0, 0, 0, 0) };
            let mount_denied = mount == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
            unsafe { libc::_exit(if socket_denied && fork_denied && mount_denied { 0 } else { 3 }) }
        }
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, 0); }
        assert_eq!(status, 0);
    }

    #[test]
    fn watchdog_kills_and_reaps_an_expired_process() {
        let mut command = Command::new("/bin/sleep");
        command.arg("30").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let task = Task { scope: "test".into(), seconds: 1, application_label: "test".into(), module_id: None,
            operations: vec![Operation::ReadText { file: "a".into() }] };
        let started = std::time::Instant::now();
        let result = watch(command, &task, boottime_ns().unwrap() + 100_000_000);
        assert!(result.unwrap_err().to_string().contains("Lease expired"));
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    #[ignore = "Requires root with mount/net namespace privileges; run explicitly"]
    fn isolated_native_file_task() {
        let temp = tempfile::tempdir().unwrap();
        let task = Task { scope: "test".into(), seconds: 5, application_label: "test".into(), module_id: None,
            operations: vec![Operation::WriteText { file: "result".into(), text: "isolated".into() }] };
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0);
        if pid == 0 {
            let result = isolate(temp.path()).and_then(|directory| execute(&directory, &task, boottime_ns()? + 5_000_000_000));
            if let Err(error) = &result { eprintln!("isolated worker error: {error:#}"); }
            unsafe { libc::_exit(if result.is_ok() { 0 } else { 1 }) }
        }
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, 0); }
        assert_eq!(status, 0, "Full native isolation test failed (no unrestricted fallback)");
        assert_eq!(fs::read_to_string(temp.path().join("result")).unwrap(), "isolated");
    }
}
