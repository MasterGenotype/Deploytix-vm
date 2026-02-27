//! Xen hypervisor setup

use crate::config::{InitSystem, VmConfig};
use crate::deps::packages;
use crate::target::TargetSystem;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use tracing::info;

/// Set up Xen hypervisor on the target system
pub fn setup_xen(
    cmd: &CommandRunner,
    config: &VmConfig,
    target: &dyn TargetSystem,
    host_init: &InitSystem,
) -> Result<()> {
    info!("Setting up Xen hypervisor");

    // Phase 1: Install packages
    let pkgs = packages::xen_packages(host_init);
    let pkg_refs: Vec<&str> = pkgs.iter().map(|s| s.as_str()).collect();
    target.install_packages(cmd, &pkg_refs)?;

    // Phase 2: Configure GRUB for Xen boot
    configure_xen_grub(cmd, config, target)?;

    // Phase 3: Configure storage
    let pool_path = target.resolve_path(&config.hypervisor.storage_pool);
    if cmd.is_dry_run() {
        println!("  [dry-run] mkdir -p {}", pool_path);
    } else {
        std::fs::create_dir_all(&pool_path)?;
    }

    // Phase 4: Enable Xen services
    target.enable_service(cmd, "xenstored", host_init)?;
    target.enable_service(cmd, "xenconsoled", host_init)?;

    info!("Xen setup complete — reboot into Xen dom0 kernel to activate");
    Ok(())
}

/// Configure GRUB to boot the Xen hypervisor using dom0 limits from config
fn configure_xen_grub(cmd: &CommandRunner, config: &VmConfig, target: &dyn TargetSystem) -> Result<()> {
    info!("Configuring GRUB for Xen boot");

    let grub_xen_config = format!(
        "# Deploytix-vm: Xen hypervisor GRUB configuration\n\
         # Ensure Xen is loaded as the primary bootloader\n\
         GRUB_CMDLINE_XEN_DEFAULT=\"dom0_mem={dom0_mem} dom0_max_vcpus={dom0_vcpus} dom0_vcpus_pin\"\n\
         GRUB_CMDLINE_LINUX_XEN_REPLACE_DEFAULT=\"console=hvc0 earlyprintk=xen\"\n",
        dom0_mem = config.hypervisor.dom0_mem,
        dom0_vcpus = config.hypervisor.dom0_vcpus,
    );

    target.write_config("/etc/default/grub.d/xen.cfg", &grub_xen_config)?;

    // Regenerate GRUB config
    target.run_command(cmd, "grub-mkconfig", &["-o", "/boot/grub/grub.cfg"])?;

    Ok(())
}
