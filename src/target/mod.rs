//! Target system abstraction
//!
//! All system-mutating operations go through [`TargetSystem`], which dispatches
//! to either [`LiveTarget`] (direct host calls) or [`ChrootTarget`] (operations
//! inside a mounted root filesystem).

pub mod chroot;
pub mod live;

use crate::config::InitSystem;
use crate::utils::command::CommandRunner;
use crate::utils::error::Result;
use std::process::Output;

pub use chroot::ChrootTarget;
pub use live::LiveTarget;

/// Abstraction over the target system (live host or chroot)
pub trait TargetSystem {
    /// Install packages via the appropriate package manager
    fn install_packages(&self, cmd: &CommandRunner, pkgs: &[&str]) -> Result<()>;

    /// Enable a service for the target's init system
    fn enable_service(&self, cmd: &CommandRunner, service: &str, init: &InitSystem) -> Result<()>;

    /// Load a kernel module
    fn load_kernel_module(&self, cmd: &CommandRunner, module: &str) -> Result<()>;

    /// Write a configuration file to the target system
    fn write_config(&self, path: &str, content: &str) -> Result<()>;

    /// Run an arbitrary command on the target system
    fn run_command(
        &self,
        cmd: &CommandRunner,
        program: &str,
        args: &[&str],
    ) -> Result<Option<Output>>;

    /// Return the root path (empty string for live, chroot path otherwise)
    #[allow(dead_code)]
    fn root_path(&self) -> &str;

    /// Resolve a path relative to the target root
    fn resolve_path(&self, path: &str) -> String;
}

/// Create the appropriate target system based on configuration
pub fn create_target(
    mode: &crate::config::TargetMode,
    root: Option<&str>,
) -> Box<dyn TargetSystem> {
    match mode {
        crate::config::TargetMode::Live => Box::new(LiveTarget::new()),
        crate::config::TargetMode::Chroot => {
            let root_path = root.unwrap_or("/mnt/artix");
            Box::new(ChrootTarget::new(root_path))
        }
    }
}
