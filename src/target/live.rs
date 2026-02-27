//! Live host target — operates directly on the running system

use crate::config::InitSystem;
use crate::target::TargetSystem;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use std::process::Output;
use tracing::info;

/// Target that operates directly on the running host
pub struct LiveTarget;

impl LiveTarget {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LiveTarget {
    fn default() -> Self {
        Self
    }
}

impl TargetSystem for LiveTarget {
    fn install_packages(&self, cmd: &CommandRunner, pkgs: &[&str]) -> Result<()> {
        if pkgs.is_empty() {
            return Ok(());
        }
        info!("Installing packages: {}", pkgs.join(", "));
        let mut args = vec!["--noconfirm", "-S", "--needed"];
        args.extend(pkgs);
        cmd.run("pacman", &args)?;
        Ok(())
    }

    fn enable_service(&self, cmd: &CommandRunner, service: &str, init: &InitSystem) -> Result<()> {
        info!("Enabling service: {} ({})", service, init);
        match init {
            InitSystem::Runit => {
                let source = format!("/etc/runit/sv/{}", service);
                let target = format!("/run/runit/service/{}", service);
                cmd.run("ln", &["-sf", &source, &target])?;
            }
            InitSystem::Openrc => {
                cmd.run("rc-update", &["add", service, "default"])?;
            }
            InitSystem::S6 => {
                cmd.run("s6-rc", &["-u", "change", service])?;
            }
            InitSystem::Dinit => {
                cmd.run("dinitctl", &["enable", service])?;
            }
        }
        Ok(())
    }

    fn load_kernel_module(&self, cmd: &CommandRunner, module: &str) -> Result<()> {
        info!("Loading kernel module: {}", module);
        cmd.run("modprobe", &[module])?;
        Ok(())
    }

    fn write_config(&self, path: &str, content: &str) -> Result<()> {
        info!("Writing config: {}", path);
        if let Some(parent) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, content)?;
        Ok(())
    }

    fn run_command(
        &self,
        cmd: &CommandRunner,
        program: &str,
        args: &[&str],
    ) -> Result<Option<Output>> {
        cmd.run(program, args)
    }

    fn root_path(&self) -> &str {
        ""
    }

    fn resolve_path(&self, path: &str) -> String {
        path.to_string()
    }
}
