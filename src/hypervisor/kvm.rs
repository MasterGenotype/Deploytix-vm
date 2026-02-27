//! QEMU/KVM hypervisor setup

use crate::config::{HypervisorConfig, InitSystem, VmConfig};
use crate::deps::packages;
use crate::hypervisor::detection::VirtCapability;
use crate::target::TargetSystem;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use tracing::info;

/// Set up QEMU/KVM on the target system.
/// `cap` is the already-detected virt capability — avoids re-reading /proc/cpuinfo.
pub fn setup_kvm(
    cmd: &CommandRunner,
    config: &VmConfig,
    target: &dyn TargetSystem,
    host_init: &InitSystem,
    cap: &VirtCapability,
) -> Result<()> {
    info!("Setting up QEMU/KVM hypervisor");

    // Phase 1: Install packages
    let pkgs = packages::kvm_packages(&config.hypervisor, &config.network.mode, host_init);
    let pkg_refs: Vec<&str> = pkgs.iter().map(|s| s.as_str()).collect();
    target.install_packages(cmd, &pkg_refs)?;

    // Phase 2: Load kernel modules — use vendor detected during capability check
    target.load_kernel_module(cmd, "kvm")?;
    match cap.vendor.as_str() {
        "GenuineIntel" => target.load_kernel_module(cmd, "kvm_intel")?,
        "AuthenticAMD" => target.load_kernel_module(cmd, "kvm_amd")?,
        _ => {} // Unknown vendor: base kvm module only
    }

    // Phase 3: Configure storage pool (directory + libvirt pool definition)
    setup_storage_pool(cmd, &config.hypervisor, target)?;

    // Phase 4: Enable services
    if config.hypervisor.enable_libvirt {
        target.enable_service(cmd, "libvirtd", host_init)?;
    }

    info!("QEMU/KVM setup complete");
    Ok(())
}

/// Create the storage pool directory and register it with libvirt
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

    // Register the pool with libvirt so virsh/virt-install can find it.
    // Errors are ignored: pool may already be defined, or libvirt may not be running yet.
    if config.enable_libvirt {
        cmd.run(
            "virsh",
            &["pool-define-as", "default", "dir", "--target", &pool_path],
        )
        .ok();
        cmd.run("virsh", &["pool-autostart", "default"]).ok();
        cmd.run("virsh", &["pool-start", "default"]).ok();
    }

    Ok(())
}
