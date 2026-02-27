//! Configuration types for Deploytix-vm

use crate::utils::error::{DeploytixVmError, Result};
use serde::{Deserialize, Serialize};
use std::fmt;
use tracing::info;

// ── Target ──────────────────────────────────────────────────────────────────

/// Target mode: where to install the hypervisor stack
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TargetMode {
    /// Operate directly on the running host
    #[default]
    Live,
    /// Operate inside a mounted root filesystem (chroot)
    Chroot,
}

impl fmt::Display for TargetMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetMode::Live => write!(f, "live"),
            TargetMode::Chroot => write!(f, "chroot"),
        }
    }
}

/// Target system configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetConfig {
    /// Target mode
    #[serde(default)]
    pub mode: TargetMode,

    /// Root path for chroot target (required when mode = "chroot")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
}

impl Default for TargetConfig {
    fn default() -> Self {
        Self {
            mode: TargetMode::Live,
            root: None,
        }
    }
}

// ── Hypervisor ──────────────────────────────────────────────────────────────

/// Supported hypervisor types
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum HypervisorType {
    /// QEMU/KVM with libvirt
    #[default]
    Kvm,
    /// Xen hypervisor with xl toolstack
    Xen,
}

impl fmt::Display for HypervisorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HypervisorType::Kvm => write!(f, "kvm"),
            HypervisorType::Xen => write!(f, "xen"),
        }
    }
}

/// Hypervisor configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HypervisorConfig {
    /// Hypervisor type
    #[serde(rename = "type", default)]
    pub hypervisor_type: HypervisorType,

    /// Enable libvirt management layer (KVM only, default true)
    #[serde(default = "default_true")]
    pub enable_libvirt: bool,

    /// Storage pool path for VM disk images
    #[serde(default = "default_storage_pool")]
    pub storage_pool: String,

    /// LVM volume group name for LVM disk images (only used when disk_format = "lvm")
    #[serde(default = "default_lvm_vg")]
    pub lvm_vg: String,

    /// Xen dom0 memory allocation string (e.g. "2048M,max:4096M"), Xen only
    #[serde(default = "default_dom0_mem")]
    pub dom0_mem: String,

    /// Xen dom0 maximum vCPU count, Xen only
    #[serde(default = "default_dom0_vcpus")]
    pub dom0_vcpus: u32,
}

impl Default for HypervisorConfig {
    fn default() -> Self {
        Self {
            hypervisor_type: HypervisorType::Kvm,
            enable_libvirt: true,
            storage_pool: default_storage_pool(),
            lvm_vg: default_lvm_vg(),
            dom0_mem: default_dom0_mem(),
            dom0_vcpus: default_dom0_vcpus(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_storage_pool() -> String {
    "/var/lib/libvirt/images".to_string()
}

fn default_lvm_vg() -> String {
    "vg-vms".to_string()
}

fn default_dom0_mem() -> String {
    "2048M,max:4096M".to_string()
}

fn default_dom0_vcpus() -> u32 {
    4
}

// ── Network ─────────────────────────────────────────────────────────────────

/// Network mode for guest domains
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum NetworkMode {
    /// Bridge networking (guest on same L2 as host)
    #[default]
    Bridge,
    /// NAT networking (guest behind host NAT)
    Nat,
    /// No network configuration
    None,
}

impl fmt::Display for NetworkMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetworkMode::Bridge => write!(f, "bridge"),
            NetworkMode::Nat => write!(f, "nat"),
            NetworkMode::None => write!(f, "none"),
        }
    }
}

/// Network configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    /// Network mode
    #[serde(default)]
    pub mode: NetworkMode,

    /// Bridge interface name (used when mode = "bridge")
    #[serde(default = "default_bridge_name")]
    pub bridge_name: String,

    /// Physical network interface to bridge (used when mode = "bridge")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physical_iface: Option<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            mode: NetworkMode::Bridge,
            bridge_name: default_bridge_name(),
            physical_iface: None,
        }
    }
}

fn default_bridge_name() -> String {
    "br0".to_string()
}

// ── Init System ─────────────────────────────────────────────────────────────

/// Artix init system variants
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum InitSystem {
    #[default]
    Runit,
    Openrc,
    S6,
    Dinit,
}

impl fmt::Display for InitSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InitSystem::Runit => write!(f, "runit"),
            InitSystem::Openrc => write!(f, "openrc"),
            InitSystem::S6 => write!(f, "s6"),
            InitSystem::Dinit => write!(f, "dinit"),
        }
    }
}

impl InitSystem {
    /// Return the init-system suffix used in Artix package names
    pub fn package_suffix(&self) -> &str {
        match self {
            InitSystem::Runit => "runit",
            InitSystem::Openrc => "openrc",
            InitSystem::S6 => "s6",
            InitSystem::Dinit => "dinit",
        }
    }
}

// ── Desktop Environment ─────────────────────────────────────────────────────

/// Desktop environment for guest
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum DesktopEnvironment {
    Kde,
    Gnome,
    Xfce,
    #[default]
    None,
}

impl fmt::Display for DesktopEnvironment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DesktopEnvironment::Kde => write!(f, "kde"),
            DesktopEnvironment::Gnome => write!(f, "gnome"),
            DesktopEnvironment::Xfce => write!(f, "xfce"),
            DesktopEnvironment::None => write!(f, "none"),
        }
    }
}

// ── Filesystem ──────────────────────────────────────────────────────────────

/// Filesystem type for guest disk
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Filesystem {
    #[default]
    Btrfs,
    Ext4,
    Xfs,
    F2fs,
}

impl fmt::Display for Filesystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Filesystem::Btrfs => write!(f, "btrfs"),
            Filesystem::Ext4 => write!(f, "ext4"),
            Filesystem::Xfs => write!(f, "xfs"),
            Filesystem::F2fs => write!(f, "f2fs"),
        }
    }
}

// ── Disk Image Format ───────────────────────────────────────────────────────

/// Disk image format for VM storage
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum DiskFormat {
    /// QEMU Copy-on-Write v2 (sparse, snapshots)
    #[default]
    Qcow2,
    /// Raw disk image
    Raw,
    /// LVM logical volume
    Lvm,
}

impl fmt::Display for DiskFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiskFormat::Qcow2 => write!(f, "qcow2"),
            DiskFormat::Raw => write!(f, "raw"),
            DiskFormat::Lvm => write!(f, "lvm"),
        }
    }
}

// ── Guest ───────────────────────────────────────────────────────────────────

/// Guest VM configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuestConfig {
    /// VM name
    pub name: String,

    /// Number of virtual CPUs
    #[serde(default = "default_vcpus")]
    pub vcpus: u32,

    /// Memory in MiB
    #[serde(default = "default_memory_mib")]
    pub memory_mib: u64,

    /// Disk size in GiB
    #[serde(default = "default_disk_size_gib")]
    pub disk_size_gib: u64,

    /// Disk image format
    #[serde(default)]
    pub disk_format: DiskFormat,

    /// Path to Artix Linux ISO
    pub iso_path: String,

    /// Init system for the guest
    #[serde(default)]
    pub init: InitSystem,

    /// Desktop environment for the guest
    #[serde(default)]
    pub desktop: DesktopEnvironment,

    /// Filesystem for the guest root partition
    #[serde(default)]
    pub filesystem: Filesystem,
}

impl Default for GuestConfig {
    fn default() -> Self {
        Self {
            name: "artix-guest-01".to_string(),
            vcpus: default_vcpus(),
            memory_mib: default_memory_mib(),
            disk_size_gib: default_disk_size_gib(),
            disk_format: DiskFormat::Qcow2,
            iso_path: String::new(),
            init: InitSystem::Runit,
            desktop: DesktopEnvironment::None,
            filesystem: Filesystem::Btrfs,
        }
    }
}

fn default_vcpus() -> u32 {
    2
}

fn default_memory_mib() -> u64 {
    4096
}

fn default_disk_size_gib() -> u64 {
    64
}

// ── Top-level Config ────────────────────────────────────────────────────────

/// Top-level configuration for Deploytix-vm
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VmConfig {
    /// Target system configuration
    #[serde(default)]
    pub target: TargetConfig,

    /// Hypervisor configuration
    #[serde(default)]
    pub hypervisor: HypervisorConfig,

    /// Network configuration
    #[serde(default)]
    pub network: NetworkConfig,

    /// Guest VM configuration (optional — only needed for `create` command)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guest: Option<GuestConfig>,
}

impl VmConfig {
    /// Load configuration from a TOML file
    pub fn from_file(path: &str) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: Self = toml::from_str(&content)?;
        Ok(config)
    }

    /// Generate a sample configuration
    pub fn sample() -> Self {
        Self {
            target: TargetConfig::default(),
            hypervisor: HypervisorConfig::default(),
            network: NetworkConfig {
                mode: NetworkMode::Bridge,
                bridge_name: "br0".to_string(),
                physical_iface: Some("eth0".to_string()),
            },
            guest: Some(GuestConfig {
                name: "artix-guest-01".to_string(),
                vcpus: 2,
                memory_mib: 4096,
                disk_size_gib: 64,
                disk_format: DiskFormat::Qcow2,
                // Set iso_path to the actual ISO before running `create`
                iso_path: String::new(),
                init: InitSystem::Runit,
                desktop: DesktopEnvironment::None,
                filesystem: Filesystem::Btrfs,
            }),
        }
    }

    /// Run the interactive configuration wizard
    pub fn from_wizard(target_mode: Option<TargetMode>, root: Option<String>) -> Result<Self> {
        use crate::utils::prompt::{prompt_confirm, prompt_input, prompt_select};

        info!("Starting interactive configuration wizard");

        // Target
        let mode = target_mode.unwrap_or(TargetMode::Live);
        let root = if mode == TargetMode::Chroot {
            let r =
                root.map_or_else(|| prompt_input("Chroot root path", Some("/mnt/artix")), Ok)?;
            Some(r)
        } else {
            None
        };
        let target = TargetConfig { mode, root };

        // Hypervisor
        let hv_idx = prompt_select("Hypervisor type", &["KVM (QEMU + libvirt)", "Xen"])?;
        let hypervisor_type = match hv_idx {
            0 => HypervisorType::Kvm,
            _ => HypervisorType::Xen,
        };
        let enable_libvirt = if hypervisor_type == HypervisorType::Kvm {
            prompt_confirm("Enable libvirt management layer?", true)?
        } else {
            false
        };
        let storage_pool = prompt_input("Storage pool path", Some("/var/lib/libvirt/images"))?;
        let lvm_vg = prompt_input("LVM volume group (only used for LVM disk format)", Some("vg-vms"))?;

        let (dom0_mem, dom0_vcpus) = if hypervisor_type == HypervisorType::Xen {
            let mem = prompt_input("Xen dom0 memory (e.g. 2048M,max:4096M)", Some("2048M,max:4096M"))?;
            let vcpus: u32 = prompt_input("Xen dom0 maximum vCPUs", Some("4"))?
                .parse()
                .map_err(|_| DeploytixVmError::ConfigError("Invalid vCPU count".into()))?;
            (mem, vcpus)
        } else {
            (default_dom0_mem(), default_dom0_vcpus())
        };

        let hypervisor = HypervisorConfig {
            hypervisor_type,
            enable_libvirt,
            storage_pool,
            lvm_vg,
            dom0_mem,
            dom0_vcpus,
        };

        // Network
        let net_idx = prompt_select("Network mode", &["Bridge", "NAT", "None"])?;
        let net_mode = match net_idx {
            0 => NetworkMode::Bridge,
            1 => NetworkMode::Nat,
            _ => NetworkMode::None,
        };
        let (bridge_name, physical_iface) = if net_mode == NetworkMode::Bridge {
            let br = prompt_input("Bridge interface name", Some("br0"))?;
            let iface = prompt_input("Physical network interface", Some("eth0"))?;
            (br, Some(iface))
        } else {
            ("br0".to_string(), None)
        };

        let network = NetworkConfig {
            mode: net_mode,
            bridge_name,
            physical_iface,
        };

        // Guest (optional)
        let create_guest = prompt_confirm("Configure a guest VM now?", false)?;
        let guest = if create_guest {
            Some(Self::guest_wizard()?)
        } else {
            None
        };

        Ok(Self {
            target,
            hypervisor,
            network,
            guest,
        })
    }

    /// Interactive wizard for guest VM configuration
    fn guest_wizard() -> Result<GuestConfig> {
        use crate::utils::prompt::{prompt_input, prompt_select};

        let name = prompt_input("VM name", Some("artix-guest-01"))?;
        let vcpus: u32 = prompt_input("Number of vCPUs", Some("2"))?
            .parse()
            .map_err(|_| DeploytixVmError::ConfigError("Invalid vCPU count".into()))?;
        let memory_mib: u64 = prompt_input("Memory (MiB)", Some("4096"))?
            .parse()
            .map_err(|_| DeploytixVmError::ConfigError("Invalid memory size".into()))?;
        let disk_size_gib: u64 = prompt_input("Disk size (GiB)", Some("64"))?
            .parse()
            .map_err(|_| DeploytixVmError::ConfigError("Invalid disk size".into()))?;

        let fmt_idx = prompt_select("Disk image format", &["qcow2", "raw", "LVM"])?;
        let disk_format = match fmt_idx {
            0 => DiskFormat::Qcow2,
            1 => DiskFormat::Raw,
            _ => DiskFormat::Lvm,
        };

        let iso_path = prompt_input("Path to Artix ISO", None)?;

        let init_idx = prompt_select("Init system", &["runit", "openrc", "s6", "dinit"])?;
        let init = match init_idx {
            0 => InitSystem::Runit,
            1 => InitSystem::Openrc,
            2 => InitSystem::S6,
            _ => InitSystem::Dinit,
        };

        let de_idx = prompt_select(
            "Desktop environment",
            &["None (server/headless)", "KDE Plasma", "GNOME", "XFCE"],
        )?;
        let desktop = match de_idx {
            1 => DesktopEnvironment::Kde,
            2 => DesktopEnvironment::Gnome,
            3 => DesktopEnvironment::Xfce,
            _ => DesktopEnvironment::None,
        };

        let fs_idx = prompt_select("Filesystem", &["btrfs", "ext4", "xfs", "f2fs"])?;
        let filesystem = match fs_idx {
            0 => Filesystem::Btrfs,
            1 => Filesystem::Ext4,
            2 => Filesystem::Xfs,
            _ => Filesystem::F2fs,
        };

        Ok(GuestConfig {
            name,
            vcpus,
            memory_mib,
            disk_size_gib,
            disk_format,
            iso_path,
            init,
            desktop,
            filesystem,
        })
    }

    /// Validate the configuration
    pub fn validate(&self) -> Result<()> {
        // Target validation
        if self.target.mode == TargetMode::Chroot {
            let root = self.target.root.as_deref().ok_or_else(|| {
                DeploytixVmError::ValidationError("Chroot target mode requires 'root' path".into())
            })?;
            if !std::path::Path::new(root).is_dir() {
                return Err(DeploytixVmError::ChrootNotFound(root.to_string()));
            }
        }

        // Guest validation (if present)
        if let Some(guest) = &self.guest {
            if guest.name.is_empty() {
                return Err(DeploytixVmError::ValidationError(
                    "Guest VM name cannot be empty".into(),
                ));
            }
            if guest.vcpus == 0 {
                return Err(DeploytixVmError::ValidationError(
                    "Guest vCPU count must be at least 1".into(),
                ));
            }
            if guest.memory_mib < 512 {
                return Err(DeploytixVmError::ValidationError(
                    "Guest memory must be at least 512 MiB".into(),
                ));
            }
            if guest.disk_size_gib < 8 {
                return Err(DeploytixVmError::ValidationError(
                    "Guest disk must be at least 8 GiB".into(),
                ));
            }
            if guest.iso_path.is_empty() {
                return Err(DeploytixVmError::ValidationError(
                    "Guest ISO path cannot be empty; set 'iso_path' in the [guest] section".into(),
                ));
            }
            if !std::path::Path::new(&guest.iso_path).exists() {
                return Err(DeploytixVmError::IsoNotFound(guest.iso_path.clone()));
            }
        }

        Ok(())
    }
}
