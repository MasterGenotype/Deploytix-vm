//! Guest installation orchestrator

use crate::config::{HypervisorType, VmConfig};
use crate::utils::command::CommandRunner;
use crate::utils::error::{DeploytixVmError, Result};
use crate::vm::{domain, images};
use tracing::info;

/// Orchestrate the creation and installation of an Artix guest VM
pub fn install_guest(cmd: &CommandRunner, config: &VmConfig) -> Result<()> {
    let guest = config.guest.as_ref().ok_or_else(|| {
        DeploytixVmError::ConfigError("Guest configuration is required for VM creation".into())
    })?;

    info!(
        "Creating guest VM: {} ({} vCPUs, {} MiB RAM, {} GiB disk)",
        guest.name, guest.vcpus, guest.memory_mib, guest.disk_size_gib
    );

    // Phase 1: Create disk image
    info!("Phase 1: Creating disk image");
    let disk_path = images::create_disk_image(cmd, &config.hypervisor, guest)?;

    // Phase 2: Generate domain definition
    info!("Phase 2: Generating domain definition");
    let domain_config = domain::generate_domain_config(
        &config.hypervisor.hypervisor_type,
        guest,
        &config.network,
        &disk_path,
    )?;

    // Phase 3: Define and start the domain
    info!("Phase 3: Defining and starting domain");
    match config.hypervisor.hypervisor_type {
        HypervisorType::Kvm => {
            // Write XML and define via virsh
            let xml_path = format!("/tmp/deploytix-vm-{}.xml", guest.name);
            if !cmd.is_dry_run() {
                std::fs::write(&xml_path, &domain_config)?;
            } else {
                println!("  [dry-run] write {} (libvirt XML)", xml_path);
            }
            cmd.run("virsh", &["define", &xml_path])?;
            cmd.run("virsh", &["start", &guest.name])?;

            // Cleanup temp file
            if !cmd.is_dry_run() {
                let _ = std::fs::remove_file(&xml_path);
            }
        }
        HypervisorType::Xen => {
            // Write xl.cfg and create via xl
            let cfg_path = format!("/etc/xen/{}.cfg", guest.name);
            if !cmd.is_dry_run() {
                std::fs::write(&cfg_path, &domain_config)?;
            } else {
                println!("  [dry-run] write {} (xl.cfg)", cfg_path);
            }
            cmd.run("xl", &["create", &cfg_path])?;
        }
    }

    info!(
        "Guest VM '{}' created and started — attach to console to complete Artix installation",
        guest.name
    );

    Ok(())
}
