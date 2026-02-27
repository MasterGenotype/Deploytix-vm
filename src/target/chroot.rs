//! Chroot target — operates inside a mounted root filesystem
//!
//! Used when installing the hypervisor stack into a system being deployed
//! by Deploytix, so it boots VM-ready.

use crate::config::InitSystem;
use crate::target::TargetSystem;
use crate::utils::command::{command_exists, CommandRunner};
use crate::utils::error::Result;
use std::process::Output;
use tracing::info;

/// Wrap a string in single quotes for safe use inside `bash -c '...'`.
/// Any embedded single quotes are escaped as `'\''`.
fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Target that operates inside a chroot
pub struct ChrootTarget {
    root: String,
}

impl ChrootTarget {
    pub fn new(root: &str) -> Self {
        Self {
            root: root.to_string(),
        }
    }
}

impl TargetSystem for ChrootTarget {
    fn install_packages(&self, cmd: &CommandRunner, pkgs: &[&str]) -> Result<()> {
        if pkgs.is_empty() {
            return Ok(());
        }
        info!(
            "Installing packages into chroot {}: {}",
            self.root,
            pkgs.join(", ")
        );

        // Use basestrap if available (Artix), otherwise pacman inside chroot
        if command_exists("basestrap") {
            let mut args = vec![self.root.as_str()];
            args.extend(pkgs);
            cmd.run("basestrap", &args)?;
        } else {
            // Fallback: pacman inside chroot
            let pkg_list = pkgs.join(" ");
            let pacman_cmd = format!("pacman --noconfirm -S --needed {}", pkg_list);
            cmd.run_in_chroot(&self.root, &pacman_cmd)?;
        }
        Ok(())
    }

    fn enable_service(&self, cmd: &CommandRunner, service: &str, init: &InitSystem) -> Result<()> {
        info!(
            "Enabling service in chroot {}: {} ({})",
            self.root, service, init
        );
        match init {
            InitSystem::Runit => {
                let chroot_cmd = format!(
                    "ln -sf /etc/runit/sv/{} /run/runit/service/{}",
                    service, service
                );
                cmd.run_in_chroot(&self.root, &chroot_cmd)?;
            }
            InitSystem::Openrc => {
                let chroot_cmd = format!("rc-update add {} default", service);
                cmd.run_in_chroot(&self.root, &chroot_cmd)?;
            }
            InitSystem::S6 => {
                let chroot_cmd = format!("s6-rc -u change {}", service);
                cmd.run_in_chroot(&self.root, &chroot_cmd)?;
            }
            InitSystem::Dinit => {
                let chroot_cmd = format!("dinitctl enable {}", service);
                cmd.run_in_chroot(&self.root, &chroot_cmd)?;
            }
        }
        Ok(())
    }

    fn load_kernel_module(&self, cmd: &CommandRunner, module: &str) -> Result<()> {
        // In chroot mode we configure modules to load on boot rather than loading now
        info!("Configuring kernel module for boot in chroot: {}", module);
        const CONF_PATH: &str = "/etc/modules-load.d/deploytix-vm.conf";

        if cmd.is_dry_run() {
            println!(
                "  [dry-run] append '{}' to {}{}",
                module,
                self.root,
                CONF_PATH
            );
            return Ok(());
        }

        let resolved = self.resolve_path(CONF_PATH);
        let content = if std::path::Path::new(&resolved).exists() {
            let existing = std::fs::read_to_string(&resolved)?;
            if existing.lines().any(|l| l.trim() == module) {
                return Ok(()); // already present
            }
            format!("{}\n{}\n", existing.trim_end(), module)
        } else {
            format!("# Deploytix-vm: hypervisor kernel modules\n{}\n", module)
        };

        // write_config takes the un-resolved path and resolves it internally
        self.write_config(CONF_PATH, &content)
    }

    fn write_config(&self, path: &str, content: &str) -> Result<()> {
        let resolved = self.resolve_path(path);
        info!("Writing config in chroot: {}", resolved);
        if let Some(parent) = std::path::Path::new(&resolved).parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&resolved, content)?;
        Ok(())
    }

    fn run_command(
        &self,
        cmd: &CommandRunner,
        program: &str,
        args: &[&str],
    ) -> Result<Option<Output>> {
        // Shell-quote each argument with single quotes so values containing
        // spaces or metacharacters are passed correctly to bash -c.
        let mut parts = vec![shell_quote(program)];
        parts.extend(args.iter().map(|a| shell_quote(a)));
        let full_cmd = parts.join(" ");
        cmd.run_in_chroot(&self.root, &full_cmd)
    }

    fn root_path(&self) -> &str {
        &self.root
    }

    fn resolve_path(&self, path: &str) -> String {
        format!("{}{}", self.root, path)
    }
}
