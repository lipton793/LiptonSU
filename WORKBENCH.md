# LiptonSU Workbench 2 — experimental implementation

APK version name: `v3.4.2-workbench.2`; the upstream/core version code is retained
for kernel/manager compatibility. The Workbench screen also displays revision 2.

## Normal user workflow

- ZIP selection automatically starts static analysis. Results are readable cards,
  not JSON: archive checks, module name/version, commands found with source lines,
  file conflicts, runtime limits and an explanation when a trial cannot run.
- Comments, quoted arguments and command-name substrings no longer count as
  literal command invocations. `resetprop` no longer duplicates `setprop`, and
  `umount` no longer counts as `mount`. Dynamic constructs remain unanalysed.
- All ZIP member streams are now consumed within the expansion budget so payload
  corruption is detected outside the scripts too. Partition aliases such as
  `system/vendor` and `vendor` are considered during conflict checks.
- Root Lease uses a form: working folder, filename, read/write/delete action,
  text and duration. No hand-written JSON is needed. Cyrillic filenames work.
  New managed folders are created only after confirmation. A read-only preview
  shows before/after contents. The confirmed task refuses changes made after that
  preview rather than silently overwriting newer content.
- A one-button isolation self-test writes, reads and removes only its own unique
  file using the real confined-worker path. It does not test arbitrary modules.
- Module presets load their actual saved selections and display module names.
  Apply shows the exact enable/disable changes and combines save/queue behind
  one confirmation, without rebooting.
- Queuing a set additionally requires a matching executable installed daemon
  (including its Android SELinux file context). If installation is incomplete,
  a clear completion action invokes the established daemon installer. It does not
  modify the kernel, signature pins or SELinux enforcement.
- Ledger entries show time, result, changed files and an accurate undo reason.
  Already-undone receipts are linked; legacy receipts remain readable. Results
  are newest first, with paged display. Readable reports can be saved using
  Android's file picker. History-list export is not represented as a full backup;
  individual change receipts have their own export.
- Flight Recorder shows readable events instead of a JSON wall. JSON is available
  only behind an explicit technical-details action.

## What is shipped

The Home screen opens Workbench with Module Sets, Root Lease, Module Lab and
Root Change Ledger tabs. The existing opt-in Flight Recorder remains available.
The misleading OverlayFS readiness panel is not composed on Home.

### Module Sets

- Editable Games, Work and Clean-system configurations; custom IDs/names supported.
- Save does not mutate module flags. Queue persists one desired configuration for
  the next boot. It does not reboot or flash anything.
- A durable before-snapshot and activation intent are saved before marker changes.
- Activation happens before common scripts, policies, module updates and mounts.
- Only a completed activation can be confirmed at Android boot-completed.
- An unconfirmed activation is restored at a later boot; interrupted applications
  are also recovered on repeated boot-event delivery.
- Other daemon module install/remove/enable/disable/action commands are locked out
  while a transaction is pending.
- Recovery errors block instrumented module script stages rather than running a
  partially applied set. Inspect the error; no unsafe forced-recovery command is
  provided.
- Contract is **disable markers only**, not module payload/data-write rollback.
  Custom initrc-bearing modules, pending installations/updates/removals, symlink
  module directories and changed installed-module membership are refused.
- It cannot recover if the device never reaches the daemon's early boot hook.
  It does not protect against out-of-band mutations by another unrestricted root.

### Root Lease

This is a finite **declarative file-task executor**, not an arbitrary command shell
or a timed unrestricted root grant to an application.

1. Select a managed scope under `/data/adb/ksu/workbench/scopes/<id>`.
   The UI creates a missing scope automatically only when the task is confirmed.
   Existing host directories, Android app data and system partitions are not
   exposed by this initial backend.
2. Review a task manifest and confirm execution.
3. Each worker uses private mount/network namespaces, chroot, inherited-fd closure,
   zero effective/permitted/inheritable capabilities, a dropped capability
   bounding set, locked securebits, no_new_privs and syscall-allowlist seccomp.
4. No socket, fork/clone, exec, mount, ioctl or KernelSU re-grant syscall is allowed.
   The native worker does not interpret shell scripts or run external binaries.
5. A CLOCK_BOOTTIME deadline is checked before each operation and independently
   enforced by the supervisor. Expired workers are killed and reaped. Parent
   death kills the worker; error paths also kill/reap it. No child processes are
   permitted after confinement.
6. Namespace, chroot, capability, descriptor or seccomp setup failure causes refusal
   **before any task operations**. There is no unrestricted fallback.

Supported operations: `read_text`, `write_text`, `remove_file`; maximum 16
operations, 16 KiB per UTF-8 file and 1–30 seconds. Only regular, single-link,
mode-0600 files with simple filenames (including Unicode letters and spaces) are supported. Secure opens use openat2
BENEATH/NO_SYMLINKS/NO_XDEV. Writes replace files atomically and sync them.

Expiry is subject to OS scheduling and already-issued kernel I/O; it cannot undo
an operation already completed. A multi-file task is not an all-or-nothing file
transaction. The ledger can preview supported file-content undo afterwards.

Example:

```json
{
  "scope": "demo",
  "seconds": 10,
  "application_label": "org.liptonkernel.su",
  "operations": [
    {"op": "write_text", "file": "note.txt", "text": "test"},
    {"op": "read_text", "file": "note.txt"}
  ]
}
```

### Module Lab

- ZIP size, expansion, entry-count, member paths, duplicate names and symlinks are
  checked. Scripts undergo bounded heuristic action scanning.
- Overlay-target conflicts are compared against up to 256 installed modules;
  at most 512 conflicts are reported. This is not exhaustive behavior analysis.
- A restricted trial accepts a shell-free archive containing `module.prop` and a
  supported `lipton-lab.json` task manifest (same schema as above).
- **Only that manifest's file operations** execute in a fresh empty managed scope.
  ZIP shell scripts, binaries, policy rules and initrc are never executed.
- Unsupported trials are rejected, not run with full root. Neither analysis nor
  a successful trial installs/activates a module or proves its whole payload safe.
- Trial scopes are retained for inspection and supported undo; they are not
  automatically deleted behind the ledger.

### Root Change Ledger

- Managed task sessions persist source UID, declared application/module labels,
  timestamps, task, before/after supported-file snapshots, result and undo linkage.
- Declared labels are explicitly **not OS-attested app/module attribution**.
- If the existing sulog feature/daemon is enabled, kernel sucompat/grant events
  additionally carry kernel UID/PID, event type/result and current UID-to-package
  lookup. Shared UID and package-reuse caveats apply; module attribution is unknown.
- Metadata history is capped at 256 events. Session snapshots are retained up to
  128 sessions; creating more is refused rather than silently deleting undo data.
- Undo has a separate preview and confirmation. Apply checks current file
  contents again and refuses newer changes or incomplete observations.
- Only managed text-file changes are undoable. Arbitrary root writes, previous
  kernel actions, module installations and user data changes are not.
- No local journal is claimed to resist tampering by unrestricted root.

## CLI

```
lsud flight-recorder enable|disable|report
lsud workbench status
lsud workbench set-save /path/to/profile.json
lsud workbench set-queue games
lsud workbench set-cancel
lsud workbench scope-create demo
lsud workbench scope-info demo
lsud workbench lease-preview /path/to/task.json
lsud workbench lease /path/to/task.json
lsud workbench isolation-test
lsud workbench lab-analyze /path/to/module.zip
lsud workbench lab-trial /path/to/module.zip
lsud workbench ledger
lsud workbench session SESSION_ID
lsud workbench undo-preview SESSION_ID
lsud workbench undo-apply SESSION_ID
```

Profile JSON:

```json
{"id":"games","name":"Games","enabled":["module_a","module_b"]}
```

## Verification actually performed

- 28 ordinary Linux-host tests: journaling, simulated interrupted flag updates,
  rollback/confirmation, invalid paths/operations, symlink/hardlink refusal,
  action/conflict analysis, conditional undo, seccomp syscall denial and watchdog
  expiry/reaping, Unicode file previews, stale-preview refusal, parser false
  positives, moved partition paths, ZIP payload corruption and daemon identity.
- One explicit privileged Linux-host test: full namespace/chroot/capability/
  seccomp setup and a native isolated file write.
- Four Flight Recorder journal tests, including concurrent writers and bounds.
- ARM64 Android daemon release compilation and release APK compilation.
- APK v2 signature and pinned LiptonSU certificate verification.

**Not performed:** Android runtime, SELinux-enforcing on-device isolation tests,
actual reboot/power-loss tests, UI rendering/accessibility verification, flashing
or rebooting a phone. Host sandbox results do not prove Android SELinux permits
the same setup. On-device denial must remain a visible failure, never a fallback.

No kernel ABI/config, SELinux enforcement or signature trust rules were weakened.
Only userspace/manager changes were needed; prior kernel ABI reports are not
represented as tests of these new runtime features.
