//! Disk image creation and management

use crate::config::{DiskFormat, GuestConfig, HypervisorConfig};
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use tracing::info;

/// Create a disk image for a VM
pub fn create_disk_image(
    cmd: &CommandRunner,
    hypervisor: &HypervisorConfig,
    guest: &GuestConfig,
) -> Result<String> {
    let image_path = format!(
        "{}/{}.{}",
        hypervisor.storage_pool,
        guest.name,
        match guest.disk_format {
            DiskFormat::Qcow2 => "qcow2",
            DiskFormat::Raw => "img",
            DiskFormat::Lvm => "img", // LVM handled separately
        }
    );

    let size = format!("{}G", guest.disk_size_gib);

    match guest.disk_format {
        DiskFormat::Qcow2 => {
            info!("Creating qcow2 image: {} ({})", image_path, size);
            cmd.run("qemu-img", &["create", "-f", "qcow2", &image_path, &size])?;
        }
        DiskFormat::Raw => {
            info!("Creating raw image: {} ({})", image_path, size);
            cmd.run("qemu-img", &["create", "-f", "raw", &image_path, &size])?;
        }
        DiskFormat::Lvm => {
            let vg = &hypervisor.lvm_vg;
            info!("Creating LVM logical volume: {}/{} ({})", vg, guest.name, size);
            cmd.run("lvcreate", &["-L", &size, "-n", &guest.name, vg])?;
            return Ok(format!("/dev/{}/{}", vg, guest.name));
        }
    }

    Ok(image_path)
}
