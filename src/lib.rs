//! Deploytix-vm library — Virtualization host setup and Artix guest automation

pub mod cleanup;
pub mod config;
pub mod deps;
pub mod guest;
pub mod hypervisor;
pub mod resources;
pub mod target;
pub mod utils;
pub mod vm;

#[cfg(feature = "gui")]
pub mod gui;

pub use config::VmConfig;
pub use utils::error::DeploytixVmError;
