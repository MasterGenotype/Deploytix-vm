//! Guest installation orchestrator

use crate::config::{DiskFormat, HypervisorType, VmConfig};
use crate::utils::command::{command_exists, run_command_output, CommandRunner};
use crate::utils::error::{DeploytixVmError, Result};
use crate::vm::{domain, images};
use tracing::info;

/// Orchestrate the creation and installation of an Artix guest VM
pub fn install_guest(cmd: &CommandRunner, config: &VmConfig) -> Result<()> {
    let guest = config.guest.as_ref().ok_or_else(|| {
        DeploytixVmError::ConfigError("Guest configuration is required for VM creation".into())
    })?;

    // Guard: refuse to clobber an existing VM definition
    if !cmd.is_dry_run() {
        match config.hypervisor.hypervisor_type {
            HypervisorType::Kvm => {
                if command_exists("virsh")
                    && run_command_output("virsh", &["dominfo", &guest.name]).is_ok()
                {
                    return Err(DeploytixVmError::VmAlreadyExists(guest.name.clone()));
                }
            }
            HypervisorType::Xen => {
                let cfg = format!("/etc/xen/{}.cfg", guest.name);
                if std::path::Path::new(&cfg).exists() {
                    return Err(DeploytixVmError::VmAlreadyExists(guest.name.clone()));
                }
            }
        }
    }

    info!(
        "Creating guest VM: {} ({} vCPUs, {} MiB RAM, {} GiB disk)",
        guest.name, guest.vcpus, guest.memory_mib, guest.disk_size_gib
    );

    // Phase 1: Create disk image
    info!("Phase 1: Creating disk image");
    let disk_path = images::create_disk_image(cmd, &config.hypervisor, guest)?;

    // Phases 2-3 are wrapped so we can clean up the disk on any failure
    let result = (|| -> Result<()> {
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
                // Write XML to a temp file, define via virsh, then remove the temp file
                let xml_path = format!("/tmp/deploytix-vm-{}.xml", guest.name);
                if !cmd.is_dry_run() {
                    std::fs::write(&xml_path, &domain_config)?;
                } else {
                    println!("  [dry-run] write {} (libvirt XML)", xml_path);
                }
                let define_result = cmd.run("virsh", &["define", &xml_path]);
                // Always remove the temp file, even if define failed
                if !cmd.is_dry_run() {
                    let _ = std::fs::remove_file(&xml_path);
                }
                define_result?;
                cmd.run("virsh", &["start", &guest.name])?;
            }
            HypervisorType::Xen => {
                let cfg_path = format!("/etc/xen/{}.cfg", guest.name);
                if !cmd.is_dry_run() {
                    std::fs::write(&cfg_path, &domain_config)?;
                } else {
                    println!("  [dry-run] write {} (xl.cfg)", cfg_path);
                }
                cmd.run("xl", &["create", &cfg_path])?;
            }
        }

        Ok(())
    })();

    if result.is_err() && !cmd.is_dry_run() {
        // Roll back the disk image so no orphaned storage is left behind
        match guest.disk_format {
            DiskFormat::Lvm => {
                let _ = cmd.force_run("lvremove", &["-f", &disk_path]);
            }
            _ => {
                let _ = std::fs::remove_file(&disk_path);
            }
        }
    }

    result?;

    info!(
        "Guest VM '{}' created and started — attach to console to complete Artix installation",
        guest.name
    );

    Ok(())
}
