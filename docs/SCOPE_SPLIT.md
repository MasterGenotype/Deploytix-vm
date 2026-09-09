# Deploytix / Deploytix-vm — Responsibility Split

**Document version:** 1.0.0
**Date:** 2026-09-09
**Status:** Accepted design, not yet implemented.
**Applies to:** `deploytix-vm` @ `74289ed` (crate 0.1.0) · `deploytix` @ `f5edf89`
**Companion document:** [`PROJECT_STATE.md`](./PROJECT_STATE.md) — describes Deploytix-vm *as built today*. This document describes what it is *becoming*. Where they conflict, PROJECT_STATE is the present tense and this is the future tense.

> **Decision.** Host virtualization installation and initial setup move to **Deploytix**. Deploytix-vm becomes responsible for **virtualization management, guest provisioning, guest domain configuration, maintenance, and monitoring**.
>
> Neither repository has ever been tagged, so there are no released versions and no migration burden for existing users. The split can be made cleanly.

---

## Revision history

| Version | Date | Summary |
|---|---|---|
| 1.0.0 | 2026-09-09 | Initial split design: boundary rule, host-readiness contract, module disposition, target command surface, phasing. |

---

## 1. The boundary rule

> **Deploytix builds the host. Deploytix-vm uses it.**
>
> Deploytix-vm never mutates host virtualization state. It reads host state, and it owns everything from the domain definition inward.

Stated as a test you can apply to any proposed change: *if the operation would still be needed on a host with zero guests, it belongs to Deploytix.* Installing `libvirt`, loading `kvm_intel`, creating `br0`, putting Xen in the GRUB entry, enabling `libvirtd` — all still needed with zero guests. Creating a disk image, defining a domain, snapshotting a guest, reporting that a guest is out of memory — all meaningless with zero guests.

The one deliberate exception is **read access**: Deploytix-vm inspects the host constantly (preflight, monitoring, capability gating). Reading is unrestricted; writing is not.

### 1.1 Why Deploytix is the right home for the host side

This is not simply relocating files. Deploytix already has the framework this code needs, and Deploytix-vm does not:

| Need | Deploytix has it | Deploytix-vm has |
|---|---|---|
| Per-init service enablement | `configure/services.rs:264-364` — separate, tested enablers for runit / OpenRC / s6 / dinit, including s6 service-name resolution | one `match` per target, no s6 name resolution |
| Bootloader modification | `configure/bootloader.rs` + a `Bootloader` enum | a hardcoded GRUB drop-in write |
| Host network backend knowledge | `NetworkBackend` enum (iwd / NetworkManager / NM+wpa_supplicant), `configure/network.rs` | none — which is precisely why it writes a systemd-networkd unit on a systemd-free distro (PROJECT_STATE §4.4) |
| Chroot/target installs | `install/chroot.rs`, `install_root` threaded through every `configure::*` function | the `TargetSystem` trait |
| Package resolution | `pkgdeps/` — a real resolver with graph, source, and pacman layers | a static `Vec<String>` of package names |
| Dry-run + rehearsal + policy | `CommandRunner` with operation recording, policy handles, and pacman-invocation review (`utils/command.rs:189-337`) | `CommandRunner` with a dry-run bool |

Porting into Deploytix means the host virt code *gains* rehearsal support, policy review, s6 correctness, and real dependency resolution on arrival. Keeping it here means reimplementing all of that.

Deploytix currently contains **no virtualization code at all** — the only match for `kvm|libvirt|qemu|xen|hypervisor` across its 47k lines is an incidental reference in `disk/detection.rs`. So this is a port into a prepared framework, not a merge into an existing subsystem.

---

## 2. Host readiness contract v1

The interface between the two projects. Deploytix satisfies it; Deploytix-vm asserts it.

### 2.1 Deploytix side — the `[virtualization]` config section

Proposed addition to `DeploymentConfig` (`src/config/deployment.rs:12`), alongside `disk`, `system`, `user`, `network`, `desktop`, `packages`:

```toml
[virtualization]
enabled       = true
type          = "kvm"                      # kvm | xen | none
storage_pool  = "/var/lib/libvirt/images"
bridge        = "br0"                      # omit for NAT-only
bridge_uplink = "eth0"
nat           = false                      # libvirt default network
iommu         = true                       # adds intel_iommu=on / amd_iommu=on
users         = ["user"]                   # added to the libvirt group
dom0_mem      = "2048M"                    # xen only
```

Implementation shape — one new module following the existing convention `(cmd: &CommandRunner, config: &DeploymentConfig, install_root: &str) -> Result<()>`:

- **`src/configure/virtualization.rs`** (new) — package install, kernel modules via `/etc/modules-load.d/`, storage pool directory, libvirt group membership, IOMMU kernel parameters.
- **`src/configure/services.rs`** — extend `build_service_list()` (`:49`) with `libvirtd` / `xenstored` / `xenconsoled`, and `service_base_package()` (`:101`) with their base packages. The four init-specific enablers already handle the rest.
- **`src/configure/bootloader.rs`** — Xen hypervisor GRUB entry and `dom0_mem` / `dom0_max_vcpus` arguments.
- **`src/configure/network.rs`** — bridge creation and persistence, written for the configured `NetworkBackend` rather than assuming systemd-networkd. This is the fix for PROJECT_STATE §4.4, and it is only correctly fixable here.
- **`src/pkgdeps/`** — the Artix package sets, replacing the static lists in `deploytix-vm/src/deps/packages.rs`.

### 2.2 The state marker

On success Deploytix writes:

```
/etc/deploytix/virtualization.toml
```

```toml
contract_version = 1
configured_by    = "deploytix 0.x.y"
configured_at    = "2026-09-09T04:05:00Z"
type             = "kvm"
storage_pool     = "/var/lib/libvirt/images"
bridge           = "br0"
nat              = false
iommu            = true
init             = "runit"
```

**The marker is a hint, never an authority.** Deploytix-vm reads it to produce better diagnostics ("Deploytix configured this host for Xen on 2026-09-09, but `xl info` fails") and to skip redundant probing. It must still verify live state before acting, because the host can drift: packages get removed, services stop, bridges vanish on reboot. A marker that disagrees with reality is itself a reportable finding.

`contract_version` gates compatibility. Deploytix-vm accepts a marker at or below its known contract version and warns on a higher one rather than guessing.

### 2.3 Deploytix-vm side — the assertions

Every requirement is a read-only probe paired with a remediation string naming the Deploytix config key that fixes it.

| # | Requirement | Probe | Remediation when unmet |
|---|---|---|---|
| 1 | CPU virtualization extensions | ` vmx `/` svm ` in `/proc/cpuinfo` | Hardware/firmware — enable VT-x/AMD-V in firmware. Not fixable by either tool. |
| 2 | KVM usable | `/dev/kvm` exists **and** is read-write for the invoking user | `[virtualization] enabled = true, type = "kvm"`; add the user to `users = [...]` |
| 2′ | *or* Xen dom0 | `/proc/xen/capabilities` contains `control_d` | `[virtualization] type = "xen"`, then reboot into the Xen entry |
| 3 | Toolstack responding | `virsh -c qemu:///system version` succeeds, or `xl info` succeeds | Service not running — Deploytix enables `libvirtd` / `xenstored` + `xenconsoled` |
| 4 | Storage pool | path exists, is a directory, is writable | `[virtualization] storage_pool = "…"` |
| 5 | Guest network | `ip link show <bridge>` up, or `virsh net-info default` active | `[virtualization] bridge = "br0", bridge_uplink = "eth0"` or `nat = true` |
| 6 | IOMMU *(only when passthrough is requested)* | `/sys/class/iommu` non-empty | `[virtualization] iommu = true`, then reboot |

Requirements 1–3 are **fatal** — no guest operation can proceed. 4–5 are **fatal for provisioning**, non-fatal for inspection and monitoring. 6 is **conditional**, checked only when a guest requests device passthrough.

### 2.4 The second contract: guest install configs

The two projects meet twice, and the second seam matters as much as the first.

Guest provisioning in Deploytix-vm means **generating a Deploytix `DeploymentConfig` and seeding it into the guest**, where Deploytix performs the actual Artix installation. Deploytix-vm becomes a *producer* of Deploytix configs; Deploytix remains the only thing that installs Artix, whether onto bare metal or into a virtual disk.

This is what makes `guest.init` / `guest.desktop` / `guest.filesystem` mean something (they are inert today — PROJECT_STATE §2.3, §4.1), and it is what turns the dead `guest/kickstart.rs` generator into the center of the provisioning path.

It also creates a schema-coupling problem, addressed in §7.1.

---

## 3. Module disposition in Deploytix-vm

Every module in the current tree, and what happens to it.

| Module | LOC | Disposition | Notes |
|---|---:|---|---|
| `target/` (mod, live, chroot) | 272 | **Delete** | The entire `TargetSystem` abstraction exists to serve chroot installs of host packages. Deploytix-vm will only ever act on a live, running host. Its chroot logic is re-expressed in Deploytix's `install_root` idiom, which is already threaded through every `configure::*` function. |
| `deps/` (mod, packages) | 58 | **Port, then delete** | Package sets move to Deploytix's `pkgdeps/`. |
| `hypervisor/kvm.rs`, `xen.rs` | 122 | **Port, then delete** | Become `configure/virtualization.rs` + `configure/bootloader.rs` additions. |
| `hypervisor/detection.rs` | 124 | **Keep, promote** | Becomes `host/detection.rs`. Already read-only and correct; it is the foundation of preflight and of capability gating in monitoring. |
| `vm/network.rs` | 93 | **Split** | Host bridge creation → Deploytix. Guest NIC attachment → `net/`. The systemd-networkd bug is fixed on the Deploytix side, not ported. |
| `vm/domain.rs` | 153 | **Keep, expand** | Core asset. Grows live-edit operations and per-network-mode NIC selection (fixes PROJECT_STATE §4.13). |
| `vm/images.rs` | 44 | **Keep, expand** | Becomes `storage/`, gains snapshots, resize, prune, configurable LVM volume group. |
| `guest/installer.rs` | 70 | **Rewrite** | Currently defines and boots a domain. Becomes the real provisioning pipeline (§4.2). |
| `guest/kickstart.rs` | 51 | **Resurrect** | Dead code today. Becomes `provision/deploytix_config.rs`, the guest-side contract of §2.4. |
| `cleanup/` | 87 | **Split** | Guest teardown stays (moves to `manage/`). Host teardown (`remove_bridge`, sysctl and modules-load drop-ins) goes to Deploytix's `cleanup/`. |
| `config/deployment.rs` | 571 | **Refactor** | `TargetConfig` deleted. `HypervisorConfig` becomes read-only discovered state, not a directive. Guest config expands substantially. |
| `resources/` | 28 | **Keep, use** | The two unused pool/network XML constants become real, once storage pools are actually defined via `virsh pool-define` rather than `mkdir`. |
| `utils/` | 276 | **Keep** | `CommandRunner`, errors, prompts, signals carry over. Consider adopting Deploytix's richer `CommandRunner` (recorder + policy) if the schema crate lands. |
| `gui/` | 86 | **Defer** | Skeleton; rebuild against the new backend API, not the old one (PROJECT_STATE §4.11). |

**Net effect:** roughly 550 lines leave the repository, ~700 are kept and reshaped, and the four new subsystems are greenfield. Deploytix-vm gets smaller before it gets bigger — which is the point.

---

## 4. Target responsibilities

### 4.1 Virtualization management

The running estate: what exists, what state it is in, and moving it between states.

```
deploytix-vm list [--all] [--json]        # name, state, vcpus, memory, uptime, autostart
deploytix-vm show <vm>                    # full domain detail
deploytix-vm start|stop|restart <vm>      # graceful; --force for destroy semantics
deploytix-vm pause|resume <vm>
deploytix-vm console <vm>                 # serial console attach
deploytix-vm vnc <vm>                     # print or launch the VNC endpoint
deploytix-vm autostart <vm> --on|--off
deploytix-vm delete <vm> [--keep-storage]
```

Fixes carried in: these commands read `hypervisor.type` from discovered host state instead of the current try-virsh-then-guess-xl fallback (PROJECT_STATE §4.7), and enforce the root requirement uniformly (§2.1 footnote).

### 4.2 Guest provisioning

The headline capability, and the reason the split is worth doing. Today `create` boots a stock ISO and leaves the user at an interactive prompt (PROJECT_STATE §4.1).

```
deploytix-vm provision <vm> [-c cfg] [--wait]
deploytix-vm clone <src> <dst>
deploytix-vm template save <vm> <name> | list | delete <name>
deploytix-vm import <path> | export <vm> <path>
```

Pipeline:

```
1. preflight            requirements 1-5 of §2.3
2. storage              create backing image (qcow2 / raw / LVM)
3. guest config         render a Deploytix DeploymentConfig from [guest]   ← §2.4
4. seed                 build a seed ISO (xorriso) carrying that config
5. domain               generate libvirt XML / xl.cfg, both ISOs attached
6. define + start       virsh define/start, or xl create
7. observe              watch the serial console for install progress
8. finalize             detach ISOs, set boot order to disk, reboot
9. verify               guest reachable, expected init running
```

Steps 3–4 and 7–9 do not exist today. Step 4 is the smallest viable injection mechanism; alternatives (ISO remastering, virtiofs config share) are heavier and can be added later behind the same interface.

### 4.3 Guest domain configuration

Changing a guest's shape after it exists — currently impossible; the XML is generated once and never revisited.

```
deploytix-vm edit <vm> --vcpus N --memory MiB [--live|--persistent]
deploytix-vm disk attach|detach|resize <vm> …
deploytix-vm nic attach|detach <vm> --bridge br0 --model virtio
deploytix-vm passthrough add|remove <vm> --pci 0000:01:00.0 | --usb VID:PID
deploytix-vm boot-order <vm> hd,cdrom
deploytix-vm xml dump|apply <vm>          # escape hatch
```

`--live` versus `--persistent` is the central distinction: libvirt separates the running domain from its stored definition, and any real management tool has to expose both. Passthrough is where requirement 6 (IOMMU) becomes relevant.

### 4.4 Maintenance

```
deploytix-vm snapshot create|list|revert|delete <vm> [name]
deploytix-vm backup <vm> <dest> [--compress]
deploytix-vm restore <path>
deploytix-vm prune [--dry-run]            # orphaned images, stale definitions
deploytix-vm compact <vm>                 # reclaim qcow2 free space
deploytix-vm migrate <vm> <host>          # later
```

`prune` needs an inventory of what Deploytix-vm believes it created — see §7.2.

### 4.5 Monitoring

```
deploytix-vm status                       # estate overview + host health
deploytix-vm doctor                       # the §2.3 contract check, with remediation
deploytix-vm top                          # live per-guest CPU / memory / disk / net
deploytix-vm events [--follow]            # libvirt lifecycle event stream
deploytix-vm metrics [--json|--prometheus]
```

`doctor` is the read-only replacement for today's `setup`, per §5.

---

## 5. What happens to `setup`

`setup` becomes **`doctor`** — a non-mutating preflight that verifies the §2.3 contract and, for every unmet requirement, names the Deploytix configuration that satisfies it.

```
$ deploytix-vm doctor
Host virtualization readiness
────────────────────────────────────────
  ✓ CPU extensions        vmx (GenuineIntel)
  ✓ KVM                   /dev/kvm present, rw for user
  ✓ Toolstack             libvirtd responding (qemu:///system)
  ✗ Storage pool          /var/lib/libvirt/images not writable
      → deploytix: [virtualization] storage_pool = "/var/lib/libvirt/images"
  ✗ Guest network         bridge br0 not found
      → deploytix: [virtualization] bridge = "br0", bridge_uplink = "eth0"
  – IOMMU                 not checked (no passthrough requested)

  Marker: /etc/deploytix/virtualization.toml (contract v1, kvm, written 2026-09-09)
          declares bridge br0 — not present on this host; the host has drifted.

2 requirements unmet. Run `deploytix install` with the keys above, or fix by hand.
```

`setup` itself is removed, not aliased. It never shipped in a tagged release, so nothing depends on the name, and a deprecation shim that mutates nothing would only be confusing. Every command that needs a ready host runs the same checks internally and fails with the same remediation text — `doctor` simply runs them all and reports rather than acting.

**Invariant to enforce in review:** after this change, no code path in Deploytix-vm may install a package, load a kernel module, modify a bootloader, or create a host network interface. The simplest structural guarantee is that `pacman`, `basestrap`, `modprobe`, `grub-mkconfig`, and `ip link add` never appear as a program name outside of remediation *strings*. That is a grep-able rule and a good CI check.

---

## 6. Target module layout

```
src/
├── main.rs               CLI definition; orchestration moves into subsystems
├── host/                 READ-ONLY host inspection — never mutates
│   ├── detection.rs        (from hypervisor/detection.rs, unchanged)
│   ├── contract.rs         §2.3 requirements + remediation text
│   ├── marker.rs           parse /etc/deploytix/virtualization.toml
│   └── connect.rs          toolstack discovery and connection
├── manage/               lifecycle: list, show, start/stop, console, autostart, delete
├── provision/            §4.2 pipeline
│   ├── deploytix_config.rs (from guest/kickstart.rs — resurrected)
│   ├── seed.rs             seed-ISO construction
│   ├── pipeline.rs         the nine steps
│   └── observe.rs          console watching, completion detection
├── domain/               definition + live edits (from vm/domain.rs)
├── storage/              images, snapshots, pools (from vm/images.rs)
├── net/                  guest NIC attach/detach only
├── maintain/             backup, restore, prune, compact
├── monitor/              status, top, events, metrics
├── inventory/            what this tool created — see §7.2
├── config/               guest and tool configuration
├── gui/                  deferred until the backend API settles
└── utils/                CommandRunner, errors, prompts, signals
```

`target/`, `deps/`, and `hypervisor/{kvm,xen}.rs` do not appear. That absence is the deliverable.

---

## 7. Open decisions

These need answers before the phases they block. Recommendations given; none is settled.

### 7.1 How to share the config schema *(blocks Phase 3)*

Deploytix-vm must emit a valid Deploytix `DeploymentConfig` (§2.4). Three options:

| Option | Cost | Risk |
|---|---|---|
| **Generate TOML as text** (what `kickstart.rs` does today) | zero | Silent drift — Deploytix adds a required field, Deploytix-vm keeps emitting configs that no longer validate. No compile-time signal. |
| **Vendor duplicate types** | low | Same drift, but at least typed locally. Two enums named `Filesystem` that must be manually kept in sync. |
| **Shared `deploytix-config` crate** *(recommended)* | one refactor in Deploytix: extract `config/deployment.rs` into a workspace crate both depend on | Couples release cadence; Deploytix-vm must track schema versions. But drift becomes a compile error, which is exactly what you want across a repository boundary. |

The same crate could carry the §2.2 marker type and the `InitSystem` / `Filesystem` / `DesktopEnvironment` enums that both projects currently define separately.

### 7.2 Does Deploytix-vm keep an inventory? *(blocks `prune`, `backup`, drift detection)*

`prune` cannot distinguish an orphaned image from a file someone put in the pool deliberately, and `doctor` cannot report drift, without a record of what this tool created. Recommendation: a small `/var/lib/deploytix-vm/inventory.toml` recording guests provisioned, images created, and templates saved — treated the same way as the host marker (a hint, reconciled against live state, never trusted alone).

### 7.3 Library bindings or keep shelling out?

Everything currently shells out to `virsh` / `xl` and parses text. `top`, `events`, and `metrics` (§4.5) want structured, streaming data; scraping `virsh list` on a timer is a poor substitute for the libvirt event API. But linking `libvirt-sys` ends the musl static build that the README leads with (PROJECT_STATE §2.8).

Recommendation: keep shelling out through Phase 5, but put a `Toolstack` trait in front of it from the start, so a native backend can be added later as a feature flag without rewriting callers. Decide when the monitoring requirements are concrete, not now.

### 7.4 Does Deploytix gain guest awareness?

If a Deploytix install can declare "this machine should host these guests," Deploytix would need to invoke Deploytix-vm at first boot. That inverts the dependency and puts guest definitions in the host installer's config. Recommendation: **no** for now. Keep the arrow pointing one way — Deploytix-vm depends on Deploytix's output, never the reverse. Revisit only if unattended fleet provisioning becomes a goal.

---

## 8. Phasing

Each phase leaves both repositories in a working, committable state.

| Phase | Repo | Work | Depends on |
|---|---|---|---|
| **0** | vm | Fix the two clippy warnings that break the release pipeline (PROJECT_STATE §4.12), add PR CI. Unrelated to the split, blocks every tagged release. | — |
| **1** | deploytix | `[virtualization]` config section, `configure/virtualization.rs`, services/bootloader/network hooks, package sets in `pkgdeps/`. Write the §2.2 marker. | — |
| **2** | vm | Replace `setup` with `doctor`. Delete `target/`, `deps/`, `hypervisor/{kvm,xen}.rs`, host half of `vm/network.rs` and `cleanup/`. Add `host/contract.rs` + `host/marker.rs`. Repo shrinks. | 1 (for the remediation text to be truthful) |
| **3** | vm | Guest provisioning (§4.2). The headline feature. | 2, and §7.1 |
| **4** | vm | Domain configuration (§4.3) and maintenance (§4.4). | 3, and §7.2 for `prune` |
| **5** | vm | Monitoring (§4.5). | 4, and §7.3 |
| **6** | vm | Rebuild the GUI against the settled backend API. | 5 |

Phases 1 and 2 can proceed in parallel if the contract in §2 is treated as frozen — that is the reason to freeze it in this document before either starts.

---

## 9. Consequences

**Gained.** The systemd-networkd bridge bug becomes fixable, because Deploytix knows the host's network backend and Deploytix-vm never did. Host setup inherits rehearsal, policy review, s6 correctness, and real dependency resolution. Deploytix-vm's remaining surface is testable without root or an Artix host — domain generation, config rendering, and contract evaluation are all pure functions over inspected state, which addresses the zero-test problem (PROJECT_STATE §4.12) far more cheaply than testing package installation ever could.

**Lost.** `deploytix-vm setup` on a bare Artix host no longer works; that path now requires Deploytix. Users who wanted only virtualization must run a larger tool to get it. This is the real cost of the split, and it is worth naming plainly rather than glossing.

**Unchanged.** Artix-only positioning. The musl static single-binary story — in fact strengthened, since the packages-and-chroot machinery that most wanted native libraries is the part leaving.
