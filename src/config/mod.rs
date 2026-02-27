//! Configuration parsing and interactive wizard

pub mod deployment;

// These types are part of the library's public API and are used by the GUI
// binary and external consumers, even when not imported by the CLI binary.
#[allow(unused_imports)]
pub use deployment::{
    DesktopEnvironment, DiskFormat, Filesystem, GuestConfig, HypervisorConfig, HypervisorType,
    InitSystem, NetworkConfig, NetworkMode, TargetConfig, TargetMode, VmConfig,
};
