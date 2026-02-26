//! Error types for Deploytix-vm

use thiserror::Error;

#[derive(Error, Debug)]
#[allow(dead_code)]
pub enum DeploytixVmError {
    #[error("Must be run as root")]
    NotRoot,

    #[error("Virtualization not supported: {0}")]
    NoVirtSupport(String),

    #[error("Hypervisor not found: {0}")]
    HypervisorNotFound(String),

    #[error("Hypervisor error: {0}")]
    HypervisorError(String),

    #[error("VM not found: {0}")]
    VmNotFound(String),

    #[error("VM already exists: {0}")]
    VmAlreadyExists(String),

    #[error("VM is running: {0}")]
    VmRunning(String),

    #[error("Network error: {0}")]
    NetworkError(String),

    #[error("Disk image error: {0}")]
    DiskImageError(String),

    #[error("ISO not found: {0}")]
    IsoNotFound(String),

    #[error("Chroot target not found: {0}")]
    ChrootNotFound(String),

    #[error("Package installation failed: {0}")]
    PackageError(String),

    #[error("Service error: {0}")]
    ServiceError(String),

    #[error("Command failed: {command}\n{stderr}")]
    CommandFailed { command: String, stderr: String },

    #[error("Command not found: {0}")]
    CommandNotFound(String),

    #[error("Configuration error: {0}")]
    ConfigError(String),

    #[error("Validation error: {0}")]
    ValidationError(String),

    #[error("User cancelled operation")]
    UserCancelled,

    #[error("Operation interrupted by signal")]
    Interrupted,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("TOML parse error: {0}")]
    TomlParse(#[from] toml::de::Error),

    #[error("TOML serialize error: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    #[error("Nix error: {0}")]
    Nix(#[from] nix::Error),
}

pub type Result<T> = std::result::Result<T, DeploytixVmError>;
