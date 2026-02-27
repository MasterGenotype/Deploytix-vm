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
        NetworkMode::Nat => setup_nat(cmd, target)?,
        NetworkMode::None => {
            info!("Network mode: none — skipping network setup");
        }
    }
    Ok(())
}

/// Configure a bridge interface and write init-system-appropriate persistence
fn setup_bridge(
    cmd: &CommandRunner,
    config: &NetworkConfig,
    target: &dyn TargetSystem,
    host_init: &InitSystem,
) -> Result<()> {
    let bridge = &config.bridge_name;
    info!("Setting up bridge interface: {}", bridge);

    // Create the bridge on the live system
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

    // Write init-system-specific persistence so the bridge survives reboot
    write_bridge_persistence(cmd, config, target, host_init)?;

    Ok(())
}

/// Write an init-system-appropriate startup script/service to bring up the
/// bridge on every boot.  Artix does not use systemd-networkd, so each init
/// variant needs its own approach.
fn write_bridge_persistence(
    cmd: &CommandRunner,
    config: &NetworkConfig,
    target: &dyn TargetSystem,
    host_init: &InitSystem,
) -> Result<()> {
    let bridge = config.bridge_name.as_str();
    let iface_line = config
        .physical_iface
        .as_deref()
        .map(|iface| {
            format!(
                "ip link set {iface} master {bridge} 2>/dev/null || true\n",
                iface = iface,
                bridge = bridge,
            )
        })
        .unwrap_or_default();

    match host_init {
        InitSystem::Openrc => {
            // OpenRC: /etc/local.d/ scripts are run by the `local` service at boot
            let script = format!(
                "#!/bin/sh\n\
                 # Deploytix-vm: bridge {bridge} setup\n\
                 ip link add name {bridge} type bridge 2>/dev/null || true\n\
                 {iface_line}\
                 ip link set {bridge} up\n",
                bridge = bridge,
                iface_line = iface_line,
            );
            let path = format!("/etc/local.d/deploytix-bridge-{}.start", bridge);
            target.write_config(&path, &script)?;
            if !cmd.is_dry_run() {
                use std::os::unix::fs::PermissionsExt;
                let resolved = target.resolve_path(&path);
                std::fs::set_permissions(&resolved, std::fs::Permissions::from_mode(0o755))?;
            }
        }
        InitSystem::Runit => {
            // Runit: create a supervised service that brings up the bridge
            let run_script = format!(
                "#!/bin/sh\n\
                 # Deploytix-vm: bridge {bridge}\n\
                 ip link add name {bridge} type bridge 2>/dev/null || true\n\
                 {iface_line}\
                 ip link set {bridge} up\n\
                 exec sleep infinity\n",
                bridge = bridge,
                iface_line = iface_line,
            );
            let sv_dir = format!("/etc/runit/sv/deploytix-bridge-{}", bridge);
            let run_path = format!("{}/run", sv_dir);
            target.write_config(&run_path, &run_script)?;
            if !cmd.is_dry_run() {
                use std::os::unix::fs::PermissionsExt;
                let resolved = target.resolve_path(&run_path);
                std::fs::set_permissions(&resolved, std::fs::Permissions::from_mode(0o755))?;
            }
            target.enable_service(cmd, &format!("deploytix-bridge-{}", bridge), host_init)?;
        }
        InitSystem::S6 => {
            // S6: oneshot service using execlineb
            let up_script = format!(
                "#!/bin/execlineb -P\n\
                 foreground {{ ip link add name {bridge} type bridge }}\n\
                 {iface_cmd}\
                 foreground {{ ip link set {bridge} up }}\n",
                bridge = bridge,
                iface_cmd = config
                    .physical_iface
                    .as_deref()
                    .map(|iface| format!(
                        "foreground {{ ip link set {iface} master {bridge} }}\n",
                        iface = iface,
                        bridge = bridge,
                    ))
                    .unwrap_or_default(),
            );
            let s6_dir = format!("/etc/s6/sv/deploytix-bridge-{}", bridge);
            let up_path = format!("{}/up", s6_dir);
            target.write_config(&up_path, &up_script)?;
            if !cmd.is_dry_run() {
                use std::os::unix::fs::PermissionsExt;
                let resolved = target.resolve_path(&up_path);
                std::fs::set_permissions(&resolved, std::fs::Permissions::from_mode(0o755))?;
            }
        }
        InitSystem::Dinit => {
            // Dinit: scripted service + helper shell script
            let setup_script = format!(
                "#!/bin/sh\n\
                 # Deploytix-vm: bridge {bridge} setup\n\
                 ip link add name {bridge} type bridge 2>/dev/null || true\n\
                 {iface_line}\
                 ip link set {bridge} up\n",
                bridge = bridge,
                iface_line = iface_line,
            );
            let script_path = format!("/etc/deploytix-vm/bridge-{}.sh", bridge);
            target.write_config(&script_path, &setup_script)?;
            if !cmd.is_dry_run() {
                use std::os::unix::fs::PermissionsExt;
                let resolved = target.resolve_path(&script_path);
                std::fs::set_permissions(&resolved, std::fs::Permissions::from_mode(0o755))?;
            }
            let dinit_service = format!(
                "# Deploytix-vm: bridge {bridge}\n\
                 type = scripted\n\
                 start-command = /etc/deploytix-vm/bridge-{bridge}.sh\n",
                bridge = bridge,
            );
            let service_path = format!("/etc/dinit.d/deploytix-bridge-{}", bridge);
            target.write_config(&service_path, &dinit_service)?;
            target.enable_service(cmd, &format!("deploytix-bridge-{}", bridge), host_init)?;
        }
    }

    Ok(())
}

/// Configure NAT networking via libvirt's built-in default network.
/// libvirt manages its own dnsmasq instance; we must not start a second one.
fn setup_nat(cmd: &CommandRunner, target: &dyn TargetSystem) -> Result<()> {
    info!("Setting up NAT networking via libvirt default network");

    // Enable IP forwarding persistently
    target.write_config(
        "/etc/sysctl.d/99-deploytix-vm.conf",
        "# Deploytix-vm: enable IP forwarding for NAT\nnet.ipv4.ip_forward = 1\n",
    )?;

    // Apply sysctl immediately
    target.run_command(cmd, "sysctl", &["-p", "/etc/sysctl.d/99-deploytix-vm.conf"])?;

    // Define, enable, and start the libvirt default NAT network.
    // libvirt launches its own dnsmasq instance for this network; do NOT enable
    // the system dnsmasq service separately (that would cause a port 53 conflict).
    target
        .run_command(cmd, "virsh", &["net-autostart", "default"])
        .ok();
    target
        .run_command(cmd, "virsh", &["net-start", "default"])
        .ok();

    Ok(())
}
