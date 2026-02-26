//! Configuration parsing and interactive wizard

pub mod deployment;

#[allow(unused_imports)]
pub use deployment::{
    DesktopEnvironment, DiskFormat, Filesystem, GuestConfig, HypervisorConfig, HypervisorType,
    InitSystem, NetworkConfig, NetworkMode, TargetConfig, TargetMode, VmConfig,
};
