# AGENTS.md

This file provides guidance to WARP (warp.dev) when working with code in this repository.

## Build Commands

```bash
# Development build
cargo build

# Release build
cargo build --release

# Build with GUI (egui-based)
cargo build --release --features gui

# Static portable binary (musl) - single binary, no dependencies
cargo portable
# Equivalent to: cargo build --release --target x86_64-unknown-linux-musl

# Code quality
cargo clippy -- -D warnings
cargo fmt -- --check
```

## Testing

No test suite currently exists. When implementing tests:

```bash
cargo test                    # Run all tests
cargo test --lib              # Unit tests only
cargo test --test integration # Integration tests
```

## Architecture

### Module Structure

- **`config/`** - TOML configuration parsing (`VmConfig`) and interactive wizard
- **`target/`** - Target system abstraction: `TargetSystem` trait with `LiveTarget` and `ChrootTarget` implementations
- **`hypervisor/`** - Hypervisor detection (CPU extensions, kernel modules), KVM and Xen setup
- **`deps/`** - Dependency resolution and installation via pacman (package lists per hypervisor)
- **`vm/`** - VM lifecycle: disk image creation, network setup, domain definitions (libvirt XML / xl.cfg)
- **`guest/`** - Artix guest installation automation: VM creation, ISO attachment, unattended install
- **`cleanup/`** - Teardown VMs, remove bridges, undo host configuration
- **`gui/`** - egui wizard panels and app state (optional, behind `gui` feature)
- **`resources/`** - Embedded templates for libvirt XML, xl.cfg, bridge configs
- **`utils/`** - `CommandRunner` (dry-run aware), error types (`DeploytixVmError`), interactive prompts, signal handling

### Key Patterns

**TargetSystem Trait**: All system-mutating operations go through `TargetSystem` which dispatches to `LiveTarget` (direct host calls via pacman, modprobe, sv/systemctl) or `ChrootTarget` (basestrap/artix-chroot operations inside a mounted root). This allows identical code paths for live host and chroot target modes.

**CommandRunner**: All system commands go through `CommandRunner` which respects dry-run mode. Use `cmd.run()` for external commands.

**Setup Flow**: The setup process follows these phases:
1. Check (verify CPU virt extensions, detect existing hypervisors)
2. Dependencies (install required packages via pacman/basestrap)
3. Hypervisor (configure KVM modules or Xen dom0 kernel/GRUB)
4. Network (create bridge or NAT configuration)
5. Services (enable libvirtd/xenstored/xenconsoled via init system)
6. Verify (confirm hypervisor is operational)

**Guest Install Flow**:
1. Create disk image (qcow2/raw/LVM)
2. Define domain (libvirt XML or xl.cfg)
3. Attach Artix ISO
4. Boot VM with unattended Deploytix config
5. Post-install verification

### Artix-Specific Notes

- Uses `basestrap` (from artools) for package installation in chroot target mode
- Uses `artix-chroot` when available, falls back to plain chroot
- Package naming follows Artix convention: `{package}-{init}` (e.g., `libvirt-runit`, `qemu-runit`)
- Init system service management differs per init: runit (`sv`), OpenRC (`rc-update`), s6 (`s6-rc`), dinit (`dinitctl`)

### Error Handling

Uses `DeploytixVmError` (thiserror) for domain errors and `anyhow::Result` at the top level. Module-specific operations return `utils::error::Result<T>`.
