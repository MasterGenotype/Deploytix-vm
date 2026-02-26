//! QEMU/KVM hypervisor setup

use crate::config::{HypervisorConfig, InitSystem, VmConfig};
use crate::deps::packages;
use crate::target::TargetSystem;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use tracing::info;

/// Set up QEMU/KVM on the target system
pub fn setup_kvm(
    cmd: &CommandRunner,
    config: &VmConfig,
    target: &dyn TargetSystem,
    host_init: &InitSystem,
) -> Result<()> {
    info!("Setting up QEMU/KVM hypervisor");

    // Phase 1: Install packages
    let pkgs = packages::kvm_packages(&config.hypervisor, &config.network.mode, host_init);
    let pkg_refs: Vec<&str> = pkgs.iter().map(|s| s.as_str()).collect();
    target.install_packages(cmd, &pkg_refs)?;

    // Phase 2: Load kernel modules
    target.load_kernel_module(cmd, "kvm")?;

    // Detect CPU vendor for appropriate KVM module
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    if cpuinfo.contains("GenuineIntel") {
        target.load_kernel_module(cmd, "kvm_intel")?;
    } else if cpuinfo.contains("AuthenticAMD") {
        target.load_kernel_module(cmd, "kvm_amd")?;
    }

    // Phase 3: Configure storage pool
    setup_storage_pool(cmd, &config.hypervisor, target)?;

    // Phase 4: Enable services
    if config.hypervisor.enable_libvirt {
        target.enable_service(cmd, "libvirtd", host_init)?;
    }

    info!("QEMU/KVM setup complete");
    Ok(())
}

/// Create and configure the VM storage pool directory
fn setup_storage_pool(
    cmd: &CommandRunner,
    config: &HypervisorConfig,
    target: &dyn TargetSystem,
) -> Result<()> {
    let pool_path = target.resolve_path(&config.storage_pool);
    info!("Setting up storage pool: {}", pool_path);

    if cmd.is_dry_run() {
        println!("  [dry-run] mkdir -p {}", pool_path);
    } else {
        std::fs::create_dir_all(&pool_path)?;
    }
    Ok(())
}
