# LiptonSU (`lsud1.0b`)

**LiptonSU** (`V3.4.2-liptonsu.2 — lsud1.0b`, package `org.liptonkernel.su`) is a kernel-based root, module orchestration, and boot-safety platform built for **[LiptonKernel](https://github.com/lipton793/LiptonKernel)**.

## Highlights

- **Kernel-Enforced Access Control & One-Shot Root (`FLAG_KSU_ONE_SHOT`)** — granular per-app UID/GID/Capabilities/SELinux profiles plus single-use root grants automatically revoked inside `kernel/policy/allowlist.c`.
- **Built-in SuSFS v2.3.0 (`CONFIG_KSU_SUSFS=y`) & KPatch-Next Autoload** — compiled directly into `vmlinux` with early `/data/adb/kpm` module loading by `lsud`.
- **Native Built-in OverlayFS Engine (`builtin_mount.rs`)** — mounts `/system`, `/vendor`, `/product`, `/system_ext`, and `/odm` module trees directly inside `lsud` without requiring external metamodules.
- **LiptonSU Safety Workbench (`LiptonSU Tools`)**:
  - **Bootloop Protect** — conflict-free boot counter & watchdog with targeted suspect-module quarantine.
  - **Module SHA256 IDChecker** — cryptographic SHA-256/CRC32 manifest, ARM64 ELF check, script scanner, and tamper baseline verification.
  - **Module Rollback** — multi-revision snapshot history with one-tap rollback to previous module releases.
  - **Timed Root Leases**, **Transactional Module Sets**, **Module Lab**, **Module Flight Recorder**, and **Root Change Ledger**.
- **120Hz Compose Manager & Customization Studio** — **Material 3 Expressive**, **Liquid Glass**, and **HyperOS / MIUI** visual modes, dynamic Monet + 7 custom accent palettes, hardware-locked 120Hz rendering, and customizable transitions.

## Links

- **Architecture & Features (Telegra.ph):** [https://telegra.ph/LiptonSU--Architecture--Features-12-24](https://telegra.ph/LiptonSU--Architecture--Features-12-24)
- **Telegram Channel:** [https://t.me/LiptonKernel](https://t.me/LiptonKernel)
- **Support / Contact:** [https://lztlarp.t.me](https://lztlarp.t.me)
- **Kernel Source:** [https://github.com/lipton793/LiptonKernel](https://github.com/lipton793/LiptonKernel)

## Credits & License

Developed by **Lipton (`lipton793`)**. Based on the open-source architecture of KernelSU (`tiann`) and KernelSU-Next (`rifsxd` and contributors). Licensed under **GPL-2.0 / GPL-3.0** (see `LICENSE`).
