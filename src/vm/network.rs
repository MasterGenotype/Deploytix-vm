//! Network setup for guest domains

use crate::config::{InitSystem, NetworkConfig, NetworkMode};
use crate::target::TargetSystem;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use tracing::info;

/// Set up networking for VM guests
pub fn setup_network(
    cmd: &CommandRunner,
    config: &NetworkConfig,
    target: &dyn TargetSystem,
    host_init: &InitSystem,
) -> Result<()> {
    match config.mode {
        NetworkMode::Bridge => setup_bridge(cmd, config, target, host_init)?,
        NetworkMode::Nat => setup_nat(cmd, target, host_init)?,
        NetworkMode::None => {
            info!("Network mode: none — skipping network setup");
        }
    }
    Ok(())
}

/// Configure a bridge interface
fn setup_bridge(
    cmd: &CommandRunner,
    config: &NetworkConfig,
    target: &dyn TargetSystem,
    _host_init: &InitSystem,
) -> Result<()> {
    let bridge = &config.bridge_name;
    info!("Setting up bridge interface: {}", bridge);

    // Create the bridge
    target.run_command(
        cmd,
        "ip",
        &["link", "add", "name", bridge, "type", "bridge"],
    )?;
    target.run_command(cmd, "ip", &["link", "set", bridge, "up"])?;

    // Add physical interface to bridge if specified
    if let Some(iface) = &config.physical_iface {
        info!("Adding {} to bridge {}", iface, bridge);
        target.run_command(cmd, "ip", &["link", "set", iface, "master", bridge])?;
    }

    // Write persistent bridge config
    let bridge_conf = format!(
        "# Deploytix-vm bridge configuration\n\
         # Bridge: {bridge}\n\
         [Match]\n\
         Name={bridge}\n\n\
         [Network]\n\
         DHCP=yes\n"
    );

    target.write_config(
        &format!("/etc/systemd/network/50-{}.network", bridge),
        &bridge_conf,
    )?;

    Ok(())
}

/// Configure NAT networking (libvirt default network)
fn setup_nat(cmd: &CommandRunner, target: &dyn TargetSystem, host_init: &InitSystem) -> Result<()> {
    info!("Setting up NAT networking via libvirt default network");

    // Enable IP forwarding
    target.write_config(
        "/etc/sysctl.d/99-deploytix-vm.conf",
        "# Deploytix-vm: enable IP forwarding for NAT\nnet.ipv4.ip_forward = 1\n",
    )?;

    // Apply sysctl
    target.run_command(cmd, "sysctl", &["-p", "/etc/sysctl.d/99-deploytix-vm.conf"])?;

    // Start libvirt default network (if libvirt is available)
    target
        .run_command(cmd, "virsh", &["net-start", "default"])
        .ok();
    target
        .run_command(cmd, "virsh", &["net-autostart", "default"])
        .ok();

    // Enable dnsmasq for DHCP
    target.enable_service(cmd, "dnsmasq", host_init)?;

    Ok(())
}
