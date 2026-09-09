# Deploytix-vm — Project State Document

**Document version:** 1.1.0
**Date:** 2026-09-09
**Describes crate version:** `deploytix-vm` 0.1.0
**Describes commit:** `622821d` ("Initial project scaffold: Deploytix-vm")
**Status of the codebase:** Working scaffold / early alpha. Compiles clean, runs, and produces correct output for read-only and dry-run paths. Several advertised capabilities are not yet implemented.

> **Purpose of this document.** This is the authoritative context document for anyone — human or agent — picking up work on Deploytix-vm. It states what the project *actually does today* (verified against source and by running the binary), what it *claims but does not do*, how it is architected, and where the seams are for extension. Where this document and `README.md` / `AGENTS.md` disagree, **this document is correct as of the commit above**; the discrepancies are catalogued in §4.
>
> Every claim below is either cited to `file.rs:line` or was verified by executing the binary. Nothing here is inferred from the README.

> **Scope change in flight.** A decision has been taken to move host virtualization installation and initial setup to [Deploytix](https://github.com/MasterGenotype/Deploytix), leaving this repository responsible for virtualization management, guest provisioning, guest domain configuration, maintenance, and monitoring. See [`SCOPE_SPLIT.md`](./SCOPE_SPLIT.md).
> 
> **This document remains the accurate description of the code as it exists today** — none of the split has been implemented. Read it for what the code *does*; read SCOPE_SPLIT for what it is *becoming*. The build order in §5 below is superseded by the phasing in SCOPE_SPLIT §8, with one exception: Tier 0 still applies unchanged and still blocks every tagged release.

---

## Revision history

| Doc version | Date | Crate | Commit | Summary |
|---|---|---|---|---|
| 1.0.0 | 2026-09-09 | 0.1.0 | `622821d` | Initial state document. Full capability/limitation/architecture audit of the scaffold commit. |
| 1.1.0 | 2026-09-09 | 0.1.0 | `74289ed` | Cross-referenced the accepted responsibility split (`SCOPE_SPLIT.md`). No findings changed — the codebase is unmodified. |

**Maintenance rule:** bump the minor version when capabilities change (a gap in §4 is closed, a module gains real behaviour); bump the patch version for corrections and clarifications; bump the major version when the architecture in §3 stops being an accurate description. Always update the *Describes commit* header in the same change.

---

## 1. What the project is

Deploytix-vm is a single-binary Rust tool that:

1. **Prepares an Artix Linux system to be a virtualization host** — installs QEMU/KVM or Xen packages, loads/enables kernel modules, creates a storage directory, brings up bridge or NAT networking, and enables the hypervisor services under the host's init system.
2. **Defines and boots Artix guest VMs** — creates a disk image, generates a libvirt domain XML or a Xen `xl.cfg`, and hands it to `virsh` / `xl`.
3. Can do (1) either **on the running host** or **into a mounted root filesystem** (chroot), so a system being installed by the sibling project [Deploytix](https://github.com/MasterGenotype/Deploytix) boots VM-ready.

**Hard platform constraint:** Artix Linux only. The tool shells out to `pacman`, `basestrap`, and `artix-chroot`, and constructs Artix-convention package names (`libvirt-runit`, `xen-openrc`, …) from the detected init system. It will not work on Arch, Debian, or any distro without artools.

**Scope boundary:** Deploytix-vm gets a guest *booted from an ISO*. It does not install Artix *inside* the guest — see §4.1.

---

## 2. Capabilities — verified

### 2.1 Command surface

Ten subcommands, defined in `src/main.rs:54-113`. Global flags: `-v/--verbose`, `-n/--dry-run`, `--target <live|chroot>`, `--root <path>`.

| Command | Root? | What it actually does | Maturity |
|---|---|---|---|
| `setup [-c cfg]` | yes | Detect virt capability → install + configure hypervisor → configure networking. `src/main.rs:195-246` | **Works** (3 of 6 documented phases — see §4.2) |
| `create [-c cfg]` | yes | Create disk image → generate domain definition → `virsh define`/`start` or `xl create`. `src/guest/installer.rs` | **Works, live-host only** (§4.3) |
| `list` | no | `virsh list --all`, falling back to `xl list`. `src/main.rs:275-286` | Works |
| `start <name>` | yes¹ | `virsh start`, falling back to `xl create /etc/xen/<name>.cfg` | Works, fallback logic is fragile (§4.7) |
| `stop <name>` | yes¹ | `virsh shutdown`, falling back to `xl shutdown` | Same |
| `destroy <name>` | yes¹ | `virsh destroy` + `undefine --remove-all-storage`, or `xl destroy` + remove cfg | Same |
| `check` | no | Prints a hardware virtualization report | **Works, verified by execution** |
| `generate-config -o` | no | Writes a sample TOML | Works, but the output fails `validate` (§4.6) |
| `validate <cfg>` | no | Parses and validates a config file | **Works, verified by execution** |
| `cleanup [-m vm]` | yes | Destroy one VM, or remove sysctl/modules-load drop-ins | Partial (§4.5) |

¹ Not enforced in code — these commands do not call the `geteuid().is_root()` guard that `setup`, `create`, and `cleanup` do (`src/main.rs:196`, `249`, `340`). They will simply fail inside `virsh`/`xl`.

Running `deploytix-vm` with **no subcommand** falls through to the interactive `setup` wizard (`src/main.rs:181`).

### 2.2 Verified execution transcript

Run against this repo at `622821d` (non-virt container, so `check` reports no hardware support — that is the environment, not a defect):

```
$ deploytix-vm check
Virtualization Capability Report
────────────────────────────────────────
  CPU vendor:     GenuineIntel
  HW virt:        ✗ (none)
  IOMMU:          ✗
  KVM available:  ✗
  Xen dom0:       ✗                                  # exit 0

$ deploytix-vm generate-config -o vm.toml            # exit 0, valid TOML
$ deploytix-vm validate vm.toml
Error: ISO not found: /path/to/artix.iso             # exit 1  ← see §4.6

$ deploytix-vm -n create -c vm.toml                  # after fixing iso_path
  [dry-run] qemu-img create -f qcow2 /var/lib/libvirt/images/artix-guest-01.qcow2 64G
  [dry-run] write /tmp/deploytix-vm-artix-guest-01.xml (libvirt XML)
  [dry-run] virsh define /tmp/deploytix-vm-artix-guest-01.xml
  [dry-run] virsh start artix-guest-01
✓ Guest VM created                                   # exit 0

$ deploytix-vm -n setup -c vm.toml
Error: Virtualization not supported: CPU does not support hardware virtualization
                                                     # exit 1, correct for this host
```

### 2.3 Configuration

TOML, parsed with `serde` + `toml` into `VmConfig` (`src/config/deployment.rs:343`). Four sections, all with defaults except `guest`:

- `[target]` — `mode` (`live` | `chroot`), `root`
- `[hypervisor]` — `type` (`kvm` | `xen`), `enable_libvirt`, `storage_pool`
- `[network]` — `mode` (`bridge` | `nat` | `none`), `bridge_name`, `physical_iface`
- `[guest]` (optional) — `name`, `vcpus`, `memory_mib`, `disk_size_gib`, `disk_format` (`qcow2` | `raw` | `lvm`), `iso_path`, `init`, `desktop`, `filesystem`

Three ways to produce a config: hand-written file, `generate-config`, or the interactive `dialoguer` wizard (`VmConfig::from_wizard`, `src/config/deployment.rs:394`). Validation (`validate()`, `src/config/deployment.rs:531`) checks: chroot root exists and is a directory; guest name non-empty; vcpus ≥ 1; memory ≥ 512 MiB; disk ≥ 8 GiB; ISO path exists if non-empty.

> **Inert fields:** `guest.init`, `guest.desktop`, and `guest.filesystem` are accepted, validated, serialized — and never consumed by any executed code path. Their only reader is a dead function (§4.1). Do not assume setting them changes anything.

### 2.4 Dual-target execution (the core architectural asset)

`TargetSystem` (`src/target/mod.rs:20-46`) is a five-method trait — `install_packages`, `enable_service`, `load_kernel_module`, `write_config`, `run_command`, plus path helpers — with two implementations:

| Operation | `LiveTarget` | `ChrootTarget` |
|---|---|---|
| Install packages | `pacman --noconfirm -S --needed …` | `basestrap <root> …`, falling back to `pacman` inside chroot |
| Enable service | init-specific: `ln -sf` (runit), `rc-update add` (OpenRC), `s6-rc -u change`, `dinitctl enable` | Same commands, wrapped in `artix-chroot` |
| Load kernel module | `modprobe <mod>` | **Deferred**: appends to `<root>/etc/modules-load.d/deploytix-vm.conf` so it loads at first boot |
| Write config | `std::fs::write` | `std::fs::write` at `<root><path>` |
| Run command | direct | `artix-chroot <root> bash -c "…"`, falling back to `chroot` |

This is the design's best idea and it is fully wired for `setup`. The same KVM/Xen/network/package code runs unchanged in both modes; only the deferred-module-load behaviour differs, correctly.

### 2.5 Dry-run

`CommandRunner` (`src/utils/command.rs:82-136`) wraps every external command. With `-n`, it prints `[dry-run] <cmd> <args>` and returns `Ok(None)` instead of executing. Filesystem writes are guarded separately by explicit `if cmd.is_dry_run()` checks at each call site. Dry-run coverage is good but **not enforced by the type system** — a new `std::fs::write` that forgets its guard will silently mutate the host during a dry run. `force_run()` exists for cleanup paths that must execute even after an interrupt.

### 2.6 Hardware detection

`detect_virt_capability()` (`src/hypervisor/detection.rs:26-90`) reads `/proc/cpuinfo` for vendor and ` vmx `/` svm ` flags, checks `/sys/class/iommu` for IOMMU, `/dev/kvm` or `modprobe --dry-run` for KVM, and `/proc/xen/capabilities` for dom0. Pure reads, no side effects, no root needed.

### 2.7 Generated artifacts

- **libvirt domain XML** (`src/vm/domain.rs:8-96`) — q35 HVM, virtio disk + NIC, SATA cdrom, VNC, serial console.
- **Xen `xl.cfg`** (`src/vm/domain.rs:98-152`) — HVM, `xvda` disk + `xvdd:cdrom`, bridged vif, VNC on `0.0.0.0`.
- **Bridge network unit**, **sysctl drop-in** for IP forwarding, **Xen GRUB drop-in** (`/etc/default/grub.d/xen.cfg` with `dom0_mem` / `dom0_max_vcpus`), **modules-load drop-in**.

### 2.8 Build and toolchain

- Compiles clean on Rust 1.94: `cargo check --all-targets` ✔, `cargo check --all-features` (GUI) ✔, `cargo fmt --check` ✔.
- Release profile tuned for size: `opt-level="z"`, `lto=true`, `codegen-units=1`, `panic="abort"`, `strip=true`.
- Three build shapes via `.cargo/config.toml` aliases and the `Makefile`: default (glibc), `cargo gcc-build`, `cargo portable` (musl static, GUI excluded).
- `make install` / `install-cli` / `install-gcc` / `install-portable` / `uninstall`.

---

## 3. Architectural design

### 3.1 Layer map

```
                    ┌───────────────────────────────────────┐
   entry points     │  main.rs (clap)      gui_main.rs      │
                    │  10 subcommands      (eframe, skeleton)│
                    └───────────────┬───────────────────────┘
                                    │
                    ┌───────────────▼───────────────────────┐
   orchestration    │  cmd_setup / cmd_create / cmd_cleanup │
                    │  phase sequencing lives HERE, in main │
                    └───────────────┬───────────────────────┘
                                    │
        ┌────────────┬──────────────┼──────────────┬─────────────┐
        ▼            ▼              ▼              ▼             ▼
   hypervisor/    vm/network     vm/images     vm/domain     cleanup/
   kvm.rs xen.rs  (bridge/nat)   (qcow2/raw/   (XML /         (Cleaner)
   detection.rs                   lvm)          xl.cfg)
        │            │                                │
        └────────────┴────────► deps/packages ◄───────┘
                     │          (pkg name lists)
                     ▼
        ┌────────────────────────────────────────────┐
   target/  TargetSystem trait  ── LiveTarget        │  ← the seam
        │                       └─ ChrootTarget      │
        └────────────────────┬───────────────────────┘
                             ▼
        utils/  CommandRunner (dry-run gate) · error · prompt · signal
                             ▼
                  pacman / basestrap / artix-chroot / modprobe /
                  ip / sysctl / virsh / xl / qemu-img / lvcreate / grub-mkconfig
```

### 3.2 Design principles actually present in the code

1. **Everything mutating goes through two chokepoints.** `TargetSystem` decides *where* an operation lands (host vs. chroot); `CommandRunner` decides *whether* it executes (real vs. dry-run). Respect both when adding code.
2. **The tool is a command composer, not a library consumer.** There are no libvirt or Xen FFI bindings; the tool generates text (XML, `xl.cfg`, drop-in files) and shells out. This keeps the musl static build viable and dependency-free, at the cost of losing structured error information — failures surface as `CommandFailed { command, stderr }`.
3. **Config is a plain data struct with `Default` everywhere.** Every field has a serde default or a `#[derive(Default)]` variant, so a nearly-empty TOML parses. Enums use `#[serde(rename_all = "lowercase")]` and implement `Display`, which is also how they are interpolated into generated files.
4. **Init-system polymorphism is string-based.** `InitSystem::package_suffix()` (`src/config/deployment.rs:188`) turns the enum into the Artix package suffix; `enable_service` matches on the enum for the service command. Adding an init system means touching both.
5. **Errors are a flat domain enum.** `DeploytixVmError` (`src/utils/error.rs`) has 23 variants with `#[from]` conversions for io/toml/nix. Modules return `utils::error::Result<T>`; `main` returns `anyhow::Result`.

### 3.3 Control flow: `setup`

```
main → parse_target_mode → cmd_setup
  ├─ root check
  ├─ config: from_file(-c) OR from_wizard()
  ├─ CommandRunner::new(dry_run)
  ├─ create_target(config.target.mode, config.target.root)     ← Live | Chroot
  ├─ detect_host_init()  (probes /run/runit, /run/openrc, /etc/s6-rc, dinitctl; defaults runit)
  ├─ Phase 1  detect_virt_capability(); abort if !hw_virt
  ├─ Phase 2  setup_kvm | setup_xen
  │             ├─ target.install_packages(packages::{kvm,xen}_packages(...))
  │             ├─ target.load_kernel_module("kvm", "kvm_intel"|"kvm_amd")   [KVM]
  │             ├─ configure_xen_grub → write /etc/default/grub.d/xen.cfg
  │             │                     → grub-mkconfig -o /boot/grub/grub.cfg [Xen]
  │             ├─ mkdir -p storage_pool
  │             └─ target.enable_service("libvirtd" | "xenstored"+"xenconsoled")
  └─ Phase 3  setup_network → setup_bridge | setup_nat | no-op
```

### 3.4 Control flow: `create`

```
main → cmd_create
  ├─ root check
  ├─ config load/wizard  →  config.validate()
  └─ install_guest(cmd, config)                    ← NOTE: no TargetSystem here
       ├─ Phase 1  create_disk_image  → qemu-img create | lvcreate
       ├─ Phase 2  generate_domain_config → libvirt XML | xl.cfg
       └─ Phase 3  KVM: write /tmp/…xml → virsh define → virsh start → rm tmp
                   Xen: write /etc/xen/<name>.cfg → xl create
```

### 3.5 Module inventory

| Module | LOC | Substance |
|---|---:|---|
| `config/deployment.rs` | 571 | All config types, wizard, validation. **The most complete module.** |
| `main.rs` | 375 | CLI definition + all orchestration |
| `vm/domain.rs` | 153 | XML / xl.cfg generators |
| `utils/command.rs` | 136 | `CommandRunner`, chroot exec, `command_exists` |
| `target/chroot.rs` | 129 | Chroot implementation |
| `hypervisor/detection.rs` | 124 | Capability probing + report |
| `vm/network.rs` | 93 | Bridge / NAT setup |
| `cleanup/mod.rs` | 87 | `Cleaner` |
| `target/live.rs` | 83 | Live implementation |
| `utils/error.rs` | 78 | Error enum |
| `gui/app.rs` | 76 | **Skeleton only** |
| `guest/installer.rs` | 70 | Guest orchestration |
| `hypervisor/kvm.rs` / `xen.rs` | 62 / 60 | Per-hypervisor setup |
| `deps/packages.rs` | 55 | **Static package name lists only** |
| `guest/kickstart.rs` | 51 | **Dead code** (§4.1) |
| `vm/images.rs` | 44 | Disk creation |
| `utils/prompt.rs` | 36 | dialoguer wrappers |
| `resources/mod.rs` | 28 | **Two unused constants** |
| `utils/signal.rs` | 26 | SIGINT/SIGTERM → atomic flag |
| `gui/panels.rs` | 4 | **Empty placeholder** |

Total: **2,479 lines** across 31 files. **Zero tests.**

### 3.6 Extension points (where to add things)

| To add… | Touch |
|---|---|
| A new subcommand | `Commands` enum + match arm + `cmd_*` fn, all in `main.rs` |
| A new hypervisor (e.g. bhyve, VirtualBox) | `HypervisorType` enum → `hypervisor/<name>.rs` with a `setup_*` fn → `deps/packages.rs` list → `vm/domain.rs` generator → match arms in `main.rs:230` and `installer.rs:33` |
| A new init system | `InitSystem` enum + `package_suffix()` + both `enable_service` impls + `detect_host_init()` |
| A new target (e.g. remote host over SSH) | Implement `TargetSystem`, add a `TargetMode` variant, extend `create_target()`. **This is the cleanest extension in the codebase.** |
| A new disk format | `DiskFormat` enum + `images.rs` match + both generators in `domain.rs` |
| A setup phase (deps check, verify, rollback) | New `fn` in the relevant module, called from `cmd_setup` |
| Anything that runs a command | `CommandRunner` — never `std::process::Command` directly |

---

## 4. Limitations and gaps

Ordered roughly by how much they would surprise someone trusting the README. Each is a candidate work item.

### 4.1 Unattended guest installation does not exist (highest-impact gap)

`README.md` advertises "install Artix Linux guests **unattended**" and `AGENTS.md` describes "Boot VM with unattended Deploytix config". Neither happens.

`guest/kickstart.rs::generate_guest_deploytix_config()` — which generates the Deploytix TOML that *would* drive an unattended install — is **never called from anywhere** (verified: the only references are its own definition and the `pub mod` line; it carries `#[allow(dead_code)]`). Nothing injects a config into the guest: no ISO remastering, no cloud-init-style seed ISO, no virtio-9p/virtiofs share, no serial-console automation.

What `create` actually delivers: a VM booted from the stock Artix ISO, waiting at an interactive prompt. `install_guest` says so itself — *"attach to console to complete Artix installation"* (`src/guest/installer.rs:63`). This is also why `guest.init` / `guest.desktop` / `guest.filesystem` are inert.

**To close:** pick an injection mechanism (a seed ISO built with `xorriso` and attached as a second cdrom is the smallest change), call `generate_guest_deploytix_config()`, attach the result in `domain.rs`, and add a completion-detection strategy.

### 4.2 The setup flow is 3 phases, not the 6 that are documented

`AGENTS.md` documents Check → **Dependencies** → Hypervisor → Network → **Services** → **Verify**. `cmd_setup` (`src/main.rs:219-244`) implements Check → Hypervisor → Network. Specifically:

- **No dependency phase.** `deps/` contains only static package-name lists. There is no "detects missing dependencies at startup and offers to install them" behaviour despite the README claiming it; package installation is a side effect of the hypervisor phase and idempotency is delegated entirely to `pacman --needed`.
- **No services phase.** Services are enabled inside `setup_kvm`/`setup_xen`.
- **No verify phase at all.** After `setup` completes, nothing confirms `/dev/kvm` appeared, `libvirtd` is running, or the bridge is up. Success is reported unconditionally.

### 4.3 `create` ignores target mode entirely

`install_guest` (`src/guest/installer.rs`) takes a `CommandRunner` but **no `TargetSystem`**. Every command and file write is unconditionally against the live host: `qemu-img`, `virsh`, `xl`, `/tmp/deploytix-vm-*.xml`, and `/etc/xen/<name>.cfg` (`installer.rs:54` — written to the *host's* `/etc/xen`, not `<root>/etc/xen`). Running `deploytix-vm create --target chroot --root /mnt/artix` will not tell you it is ignoring your flags; it will act on the host. Guest creation is live-host-only, undocumented as such.

### 4.4 Bridge persistence targets systemd on a systemd-free distro

`setup_bridge` writes `/etc/systemd/network/50-<bridge>.network` (`src/vm/network.rs:60-63`). Artix is explicitly a systemd-free distribution; unless `systemd-networkd` has been deliberately installed, this file is inert and **the bridge will not survive reboot**. The `_host_init` parameter is accepted and unused (`network.rs:31`), which is exactly the parameter needed to write the right thing (a `netifrc`/`dhcpcd`/`connman` config, or an init-specific service script).

The runtime `ip link add` calls are also routed through `target.run_command`, meaning in chroot mode they execute *inside* the chroot — which still manipulates the host's network namespace, and is meaningless for a system that has not booted.

### 4.5 `cleanup` is incomplete

`cmd_cleanup` with no `--vm` calls `full_cleanup(&HypervisorType::Kvm, None)` (`src/main.rs:352`) — hardcoded KVM and **`None` for the bridge**, so `Cleaner::remove_bridge` is never reachable from the CLI despite being implemented. `full_cleanup` removes two drop-in files and explicitly discards its `hypervisor` argument (`cleanup/mod.rs:84`). It does not: enumerate and destroy VMs, remove disk images, disable services, undo the Xen GRUB drop-in, or uninstall packages. There is no rollback of a partially-completed `setup`.

### 4.6 `generate-config` emits a config that `validate` rejects

Verified. The sample has `iso_path = "/path/to/artix.iso"`, and `validate()` errors `IsoNotFound` on any non-empty path that does not exist. The documented first-run flow (`generate-config` → `validate`) fails out of the box. Options: emit `iso_path = ""` (the empty case is already exempted), emit the `[guest]` section commented out, or make ISO existence a warning outside of `create`.

### 4.7 `virsh`-then-`xl` fallback is unsound

`cmd_start` / `cmd_stop` / `cmd_destroy` use `if cmd.run("virsh", …).is_err() { cmd.run("xl", …) }`. Two problems: (a) in dry-run, `run()` returns `Ok(None)` without executing, so the fallback branch is unreachable and dry-run never previews the Xen path; (b) in live mode, *any* virsh failure — VM not found, permission denied, libvirtd down — triggers an `xl` attempt, so the user sees a confusing Xen error for a KVM problem. The config already carries `hypervisor.type`; these commands should read it (they currently take no config at all).

### 4.8 Chroot command construction has no quoting

`ChrootTarget::run_command` joins args with spaces into a `bash -c` string (`src/target/chroot.rs:118`). Any argument containing a space, quote, `$`, or `;` breaks or injects. Paths like `/mnt/my root` will fail. Same shape in `install_packages`' pacman fallback.

### 4.9 CLI target flags are silently ignored when `-c` is given

`cmd_setup` builds the target from `config.target.mode` (`src/main.rs:214`), while `--target`/`--root` are only consulted on the wizard path. `deploytix-vm setup -c cfg.toml --target chroot --root /mnt` runs against the *live host* if the file says `mode = "live"`, with no warning. Either merge CLI over file, or error on conflict.

### 4.10 Interrupt handling is cooperative and shallow

`utils/signal.rs` installs handlers that set an `AtomicBool`; `CommandRunner::run` checks it *before* spawning. A signal arriving during a long `pacman` or `grub-mkconfig` is not forwarded to the child — the child runs to completion and the abort happens afterwards. There is no cleanup or rollback on interrupt, so a Ctrl-C mid-`setup` leaves partial state. Note also `panic = "abort"` in the release profile: any panic in a released binary terminates immediately with no unwinding.

### 4.11 GUI is a non-functional skeleton

`gui/app.rs` renders a 5-step frame with hardcoded labels. It holds `VmConfig::sample()` and **never mutates it** — there are no input widgets. "Start Setup" sets a status string and advances the step counter; it invokes no backend code. `gui/panels.rs` is four lines of comment. The GUI binary builds and runs; it does nothing. Anyone estimating "finish the GUI" should treat it as unstarted, not 20% done.

### 4.12 Zero tests, and CI that would fail

- **No tests.** Zero `#[test]` or `#[cfg(test)]` in the tree. `make test` passes vacuously. The pure functions in `domain.rs`, `packages.rs`, and `config/deployment.rs` (`validate`, serde round-trip) are trivially testable and would be the right first target; `TargetSystem` and `CommandRunner` are already the right shape for a mock/recording implementation.
- **CI runs only on tags.** `.github/workflows/release.yml` triggers on `push: tags: v*`. Nothing runs on pull requests or pushes to `master`, so regressions land unchecked until release time.
- **The lint gate currently fails.** `cargo clippy --all-features -- -D warnings` — the first job in the release pipeline — **exits 101 on this commit** (verified). Two warnings: a useless `format!` at `src/target/chroot.rs:97`, and a missing `Default` impl for `LiveTarget` at `src/target/live.rs:14`. **The first `v*` tag pushed will fail its release build.** Both are one-line fixes and should be the very first commit anyone makes.

### 4.13 Hardcoded values that will bite

| Value | Where | Problem |
|---|---|---|
| `machine='pc-q35-9.0'` | `vm/domain.rs:39` | Pinned to a QEMU 9.0 machine type; fails on hosts without it |
| `<interface type='bridge'>` | `vm/domain.rs:64` | Emitted unconditionally — a guest created under `network.mode = "nat"` or `"none"` still gets a bridge NIC pointing at `bridge_name` |
| `vg-vms` | `vm/images.rs:38` | LVM volume group name is not configurable |
| `vnclisten = "0.0.0.0"` | `vm/domain.rs` (xl.cfg) | Xen guests expose VNC on all interfaces with no password |
| `/tmp/deploytix-vm-<name>.xml` | `guest/installer.rs:38` | Predictable path in a world-writable directory; symlink-attack surface when run as root |
| `dom0_mem=2048M,max:4096M` | `hypervisor/xen.rs` | Fixed dom0 sizing regardless of host RAM |
| `password = "changeme"` | `guest/kickstart.rs` | Default guest credential (currently unreachable — see §4.1 — but must not ship as-is) |

### 4.14 Smaller notes

- **`resources/` is unused.** `DEFAULT_POOL_XML` and `DEFAULT_NAT_NETWORK_XML` have no callers. The KVM storage pool is a bare `mkdir -p`; libvirt is never told about it via `virsh pool-define`, so the pool will not appear in libvirt's inventory.
- **Eight declared dependencies are never used:** `serde_json`, `quick-xml`, `indicatif`, `colored`, `regex`, `once_cell`, `uuid`, `console` (verified — zero `::` references). Notably `quick-xml` is declared with the `serialize` feature while all XML is built by `format!`, and `indicatif`/`colored` suggest progress bars and coloured output that were planned and never written.
- **The binary and library compile the source twice.** `main.rs` re-declares `mod config; mod target; …` rather than `use deploytix_vm::…`. Both crate targets compile the whole tree independently. Harmless today; it doubles build time and lets the two copies diverge if `#[cfg]` is ever introduced.
- **`command_exists` shells out to `which`,** which may not be installed on a minimal system or inside a fresh chroot; a `PATH` walk would be more robust.
- **No `status` command** to report what Deploytix-vm has configured on a host, and no state file — the tool cannot tell what it previously did.
- **`list` ignores `--dry-run`** (constructs `CommandRunner::new(false)` at `src/main.rs:277`). Harmless, since it is read-only, but inconsistent.
- **No non-interactive escape hatch** other than supplying a full config file: no `--yes`/`--defaults` flag for the wizard.

---

## 5. Suggested build order

For someone picking this up, ordered by (value ÷ effort):

**Tier 0 — unblock the pipeline (minutes)**
1. Fix the two clippy warnings (§4.12). The release workflow cannot succeed until then.
2. Add a `ci.yml` running fmt + clippy + build on PR and push.

**Tier 1 — make the existing surface trustworthy (hours)**
3. Fix `generate-config`/`validate` disagreement (§4.6).
4. Make `start`/`stop`/`destroy` hypervisor-aware instead of guessing (§4.7).
5. Reconcile CLI target flags with config-file values (§4.9).
6. Make `create` either honour `--target chroot` or reject it loudly (§4.3).
7. Emit the NIC that the network mode actually calls for (§4.13).
8. Unit-test `domain.rs`, `packages.rs`, and `VmConfig::validate` (§4.12).

**Tier 2 — close the honesty gaps (days)**
9. Replace the systemd-networkd bridge unit with init-appropriate persistence (§4.4).
10. Add the verify phase; stop reporting success unconditionally (§4.2).
11. Complete `cleanup`: enumerate VMs, remove bridges, undo GRUB (§4.5).
12. Either implement dependency detection or drop the claim from the README (§4.2).

**Tier 3 — the headline feature (weeks)**
13. Unattended guest install: seed-ISO injection wiring `generate_guest_deploytix_config` into a real install, plus completion detection (§4.1). This is what makes the `guest.init`/`desktop`/`filesystem` fields mean something and what the project is ultimately for.
14. Build the GUI on top of a stable backend API (§4.11) — not before, since it will need to call whatever `setup`/`create` become.

---

## 6. Quick reference for agents

- **Never** call `std::process::Command` directly — go through `CommandRunner`, or dry-run breaks.
- **Never** call `std::fs::write` for a target-system path — go through `TargetSystem::write_config`, or chroot mode breaks. If you must write directly, guard it with `if cmd.is_dry_run()`.
- Module code returns `crate::utils::error::Result<T>`; only `main.rs` uses `anyhow`.
- New user-facing strings follow the existing convention: `info!` for progress, `println!("✓ …")` for terminal success.
- Run `cargo fmt` and `cargo clippy --all-features -- -D warnings` before committing; CI's lint job denies warnings.
- Verify changes with `deploytix-vm -n <cmd>` — dry-run is the only safe way to exercise mutating paths off an Artix host.
- This document is authoritative over `README.md` and `AGENTS.md` for the commit named in the header. If you close a gap in §4, update this document and bump its version in the same commit.
