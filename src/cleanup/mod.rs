//! Teardown VMs, remove bridges, undo host configuration

use crate::config::HypervisorType;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use tracing::info;

/// Handles VM cleanup and host configuration removal
pub struct Cleaner {
    cmd: CommandRunner,
}

impl Cleaner {
    pub fn new(dry_run: bool) -> Self {
        Self {
            cmd: CommandRunner::new(dry_run),
        }
    }

    /// Destroy and undefine a specific VM
    pub fn destroy_vm(&self, name: &str, hypervisor: &HypervisorType) -> Result<()> {
        info!("Destroying VM: {}", name);

        match hypervisor {
            HypervisorType::Kvm => {
                // Force stop if running
                self.cmd.force_run("virsh", &["destroy", name]).ok();
                // Undefine
                self.cmd
                    .force_run("virsh", &["undefine", name, "--remove-all-storage"])?;
            }
            HypervisorType::Xen => {
                // Force shutdown
                self.cmd.force_run("xl", &["destroy", name]).ok();
                // Remove config
                let cfg_path = format!("/etc/xen/{}.cfg", name);
                if !self.cmd.is_dry_run() {
                    let _ = std::fs::remove_file(&cfg_path);
                } else {
                    println!("  [dry-run] rm {}", cfg_path);
                }
            }
        }

        Ok(())
    }

    /// Remove bridge interface
    pub fn remove_bridge(&self, bridge: &str) -> Result<()> {
        info!("Removing bridge: {}", bridge);
        self.cmd
            .force_run("ip", &["link", "set", bridge, "down"])
            .ok();
        self.cmd
            .force_run("ip", &["link", "delete", bridge, "type", "bridge"])
            .ok();
        Ok(())
    }

    /// Full cleanup: destroy all Deploytix-vm managed resources
    pub fn full_cleanup(&self, hypervisor: &HypervisorType, bridge: Option<&str>) -> Result<()> {
        info!("Running full cleanup");

        // Remove bridge if configured
        if let Some(br) = bridge {
            self.remove_bridge(br)?;
        }

        // Remove sysctl config
        if !self.cmd.is_dry_run() {
            let _ = std::fs::remove_file("/etc/sysctl.d/99-deploytix-vm.conf");
        } else {
            println!("  [dry-run] rm /etc/sysctl.d/99-deploytix-vm.conf");
        }

        // Remove module load config
        if !self.cmd.is_dry_run() {
            let _ = std::fs::remove_file("/etc/modules-load.d/deploytix-vm.conf");
        } else {
            println!("  [dry-run] rm /etc/modules-load.d/deploytix-vm.conf");
        }

        info!("Cleanup complete");
        let _ = hypervisor; // used in extended cleanup
        Ok(())
    }
}
