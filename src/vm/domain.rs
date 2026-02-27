//! Domain definition generation (libvirt XML and Xen xl.cfg)

use crate::config::{DiskFormat, GuestConfig, HypervisorType, NetworkConfig};
use crate::utils::error::Result;
use tracing::info;

/// Generate a libvirt XML domain definition for KVM
pub fn generate_libvirt_xml(
    guest: &GuestConfig,
    network: &NetworkConfig,
    disk_path: &str,
) -> Result<String> {
    info!("Generating libvirt XML for VM: {}", guest.name);

    let disk_driver = match guest.disk_format {
        DiskFormat::Qcow2 => "qcow2",
        DiskFormat::Raw => "raw",
        DiskFormat::Lvm => "raw",
    };

    let disk_type = if guest.disk_format == DiskFormat::Lvm {
        "block"
    } else {
        "file"
    };

    let disk_source = if guest.disk_format == DiskFormat::Lvm {
        format!("<source dev='{}'/>", disk_path)
    } else {
        format!("<source file='{}'/>", disk_path)
    };

    // Use 'q35' (without version pin) so libvirt selects the best supported
    // machine type for the installed QEMU, rather than failing on a missing
    // version-specific alias like 'pc-q35-9.0'.
    // The <emulator> element is intentionally omitted so libvirt auto-detects
    // the correct qemu-system-x86_64 binary from its capabilities.
    let xml = format!(
        r#"<domain type='kvm'>
  <name>{name}</name>
  <memory unit='MiB'>{memory}</memory>
  <vcpu placement='static'>{vcpus}</vcpu>
  <os>
    <type arch='x86_64' machine='q35'>hvm</type>
    <boot dev='cdrom'/>
    <boot dev='hd'/>
  </os>
  <features>
    <acpi/>
    <apic/>
  </features>
  <clock offset='utc'/>
  <on_poweroff>destroy</on_poweroff>
  <on_reboot>restart</on_reboot>
  <on_crash>destroy</on_crash>
  <devices>
    <disk type='{disk_type}' device='disk'>
      <driver name='qemu' type='{disk_driver}'/>
      {disk_source}
      <target dev='vda' bus='virtio'/>
    </disk>
    <disk type='file' device='cdrom'>
      <driver name='qemu' type='raw'/>
      <source file='{iso}'/>
      <target dev='sda' bus='sata'/>
      <readonly/>
    </disk>
    <interface type='bridge'>
      <source bridge='{bridge}'/>
      <model type='virtio'/>
    </interface>
    <graphics type='vnc' port='-1' autoport='yes' listen='127.0.0.1'/>
    <listen type='address' address='127.0.0.1'/>
    <video>
      <model type='virtio'/>
    </video>
    <console type='pty'>
      <target type='serial' port='0'/>
    </console>
  </devices>
</domain>"#,
        name = guest.name,
        memory = guest.memory_mib,
        vcpus = guest.vcpus,
        disk_type = disk_type,
        disk_driver = disk_driver,
        disk_source = disk_source,
        iso = guest.iso_path,
        bridge = network.bridge_name,
    );

    Ok(xml)
}

/// Generate a Xen xl.cfg domain definition
pub fn generate_xl_cfg(
    guest: &GuestConfig,
    network: &NetworkConfig,
    disk_path: &str,
) -> Result<String> {
    info!("Generating xl.cfg for VM: {}", guest.name);

    let disk_format = match guest.disk_format {
        DiskFormat::Qcow2 => "qcow2",
        DiskFormat::Raw => "raw",
        DiskFormat::Lvm => "raw",
    };

    let cfg = format!(
        r#"# Deploytix-vm: Xen domain configuration for {name}
type = "hvm"
name = "{name}"
memory = {memory}
vcpus = {vcpus}

# Disk
disk = [
    '{disk_path},format={disk_format},vdev=xvda,rw',
    '{iso},format=raw,vdev=xvdd:cdrom,r',
]

# Network
vif = ['bridge={bridge}']

# Boot
boot = "dc"

# VNC console — bound to localhost only; use SSH tunnelling for remote access
vnc = 1
vnclisten = "127.0.0.1"

# Serial console
serial = 'pty'
"#,
        name = guest.name,
        memory = guest.memory_mib,
        vcpus = guest.vcpus,
        disk_path = disk_path,
        disk_format = disk_format,
        iso = guest.iso_path,
        bridge = network.bridge_name,
    );

    Ok(cfg)
}

/// Generate domain definition based on hypervisor type
pub fn generate_domain_config(
    hypervisor_type: &HypervisorType,
    guest: &GuestConfig,
    network: &NetworkConfig,
    disk_path: &str,
) -> Result<String> {
    match hypervisor_type {
        HypervisorType::Kvm => generate_libvirt_xml(guest, network, disk_path),
        HypervisorType::Xen => generate_xl_cfg(guest, network, disk_path),
    }
}
