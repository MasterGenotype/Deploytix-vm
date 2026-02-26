# Deploytix-vm

A portable Rust CLI and GUI application for automated virtualization host setup and **Artix Linux** guest domain installation. Supports both QEMU/KVM and Xen hypervisors with configuration-driven TOML files.

> **Artix Linux Only** — Deploytix-vm requires Artix-specific tools (`basestrap`, `artix-chroot`, `artools`, `pacman`) that are not available on Arch or other distributions. The target system must be Artix Linux.

## Features

- **Fully Portable**: Single static binary built with musl — no external runtime dependencies
- **CLI & GUI**: Interactive CLI wizard or egui-based graphical step-by-step installer
- **Configuration-Driven**: TOML-based configs for reproducible, unattended setup
- **Dual Hypervisor Support**: QEMU/KVM with libvirt or Xen with xl toolstack
- **Target Modes**: Install to the running host or into a chroot (integrates with Deploytix)
- **Automatic Dependency Resolution**: Detects and installs all required packages via pacman
- **CPU Capability Detection**: Verifies hardware virtualization extensions (VT-x/AMD-V)
- **Network Setup**: Bridge or NAT networking for guest domains
- **Disk Image Management**: Create qcow2, raw, or LVM-backed storage
- **Artix Guest Automation**: Create VMs and install Artix Linux guests unattended
- **Multiple Init Systems**: runit, OpenRC, s6, dinit (for guest configuration)
- **Dry-Run Mode**: Preview all operations without making changes

## Target Modes

### Live Host

Operate directly on the running Artix system:

```bash
sudo deploytix-vm setup
```

### Chroot Target

Operate inside a mounted root filesystem — for example, a system being installed by [Deploytix](https://github.com/MasterGenotype/Deploytix):

```bash
sudo deploytix-vm setup --target chroot --root /mnt/artix
```

This installs hypervisor packages, kernel modules, and services into the chroot so the system is VM-ready on first boot.

## Installation

### From Source

```bash
# Install Rust toolchain
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Clone and build (CLI only)
git clone https://github.com/MasterGenotype/Deploytix-vm
cd Deploytix-vm
cargo build --release

# Binary: target/release/deploytix-vm
```

### With GUI Support

```bash
cargo build --release --features gui

# Binaries: target/release/deploytix-vm (CLI) and target/release/deploytix-vm-gui (GUI)
```

GUI build requires system libraries: `libxcb`, `libxkbcommon`, `libwayland`, `libGL`.

### Static Binary (Portable)

```bash
rustup target add x86_64-unknown-linux-musl
cargo portable

# Binary: target/x86_64-unknown-linux-musl/release/deploytix-vm
```

## Usage

### CLI Interactive Setup

```bash
# Setup hypervisor on the running host
sudo deploytix-vm setup

# Setup hypervisor into a chroot target
sudo deploytix-vm setup --target chroot --root /mnt/artix
```

### With Configuration File

```bash
# Generate a sample config
deploytix-vm generate-config -o vm-config.toml

# Edit to taste
nano vm-config.toml

# Run setup
sudo deploytix-vm setup -c vm-config.toml
```

### Create a Guest VM

```bash
# Interactive VM creation
sudo deploytix-vm create

# From config
sudo deploytix-vm create -c vm-config.toml
```

### Other Commands

```bash
# Check host virtualization capability
deploytix-vm check

# List existing VMs
deploytix-vm list

# VM lifecycle
sudo deploytix-vm start artix-guest-01
sudo deploytix-vm stop artix-guest-01
sudo deploytix-vm destroy artix-guest-01

# Validate a config file
deploytix-vm validate vm-config.toml

# Cleanup: remove VMs and host config
sudo deploytix-vm cleanup

# Dry-run mode
sudo deploytix-vm -n setup
```

## Configuration

Example `deploytix-vm.toml`:

```toml
[target]
mode = "live"            # live, chroot
# root = "/mnt/artix"   # required when mode = "chroot"

[hypervisor]
type = "kvm"             # kvm, xen
enable_libvirt = true
storage_pool = "/var/lib/libvirt/images"

[network]
mode = "bridge"          # bridge, nat, none
bridge_name = "br0"
physical_iface = "eth0"

[guest]
name = "artix-guest-01"
vcpus = 2
memory_mib = 4096
disk_size_gib = 64
iso_path = "/path/to/artix.iso"
init = "runit"           # runit, openrc, s6, dinit
desktop = "none"         # kde, gnome, xfce, none
filesystem = "btrfs"     # btrfs, ext4, xfs, f2fs
```

## Architecture

```
src/
├── main.rs              # CLI entry point (clap)
├── gui_main.rs          # GUI entry point (egui, requires --features gui)
├── lib.rs               # Library root (re-exports for GUI binary)
├── config/              # TOML config parsing, interactive wizard
├── target/              # Target system abstraction (live host vs chroot)
├── hypervisor/          # Hypervisor detection, installation, configuration
├── deps/                # Dependency resolution and installation
├── vm/                  # VM lifecycle: disk images, networking, domain definitions
├── guest/               # Artix guest installation automation
├── cleanup/             # Teardown VMs, remove bridges, undo host config
├── gui/                 # egui wizard panels and app state
├── resources/           # Embedded templates (libvirt XML, xl.cfg, bridge configs)
└── utils/               # CommandRunner (dry-run aware), error types, prompts
```

All system-mutating operations go through a `TargetSystem` trait, which dispatches to either `LiveTarget` (direct host calls) or `ChrootTarget` (basestrap/artix-chroot inside a mounted root). This means the same hypervisor/network/dependency setup code works identically whether targeting a live system or a Deploytix install target.

All commands execute through a `CommandRunner` abstraction that respects dry-run mode, allowing safe previews of every operation.

## Requirements

**Target system (Artix Linux only):**

- `pacman` — package manager
- `basestrap` and `artix-chroot` (from `artools`) — required for chroot target mode
- Root privileges

**For KVM hypervisor:**

- CPU with VT-x (Intel) or AMD-V extensions
- `qemu-base` or `qemu-full` — QEMU emulator
- `libvirt` — virtualization API
- `virt-install` — VM provisioning
- `dnsmasq` — DHCP/DNS for NAT networking
- `bridge-utils` or `iproute2` — bridge networking
- `ebtables` / `iptables` — network filtering

**For Xen hypervisor:**

- CPU with VT-x/AMD-V + IOMMU (VT-d/AMD-Vi recommended)
- `xen` — Xen hypervisor
- `xen-tools` — xl toolstack and utilities
- Xen-capable kernel (dom0)
- GRUB configured for Xen boot

Deploytix-vm will check for missing dependencies at startup and offer to install them automatically via `pacman`.

## Development

```bash
# Development build
cargo build

# Release build
cargo build --release

# GUI build
cargo build --release --features gui

# Portable static binary (musl)
cargo portable

# Lint
cargo clippy -- -D warnings

# Format check
cargo fmt -- --check

# Run tests
cargo test
```

## License

MIT
