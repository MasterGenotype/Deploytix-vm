//! Deploytix-vm — Automated Virtualization Host Setup & Artix Guest Installer
//!
//! A portable CLI tool for setting up Xen or QEMU/KVM on an Artix Linux host
//! and automating guest domain installation.

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::info;
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

mod cleanup;
mod config;
mod deps;
mod guest;
mod hypervisor;
mod resources;
mod target;
mod utils;
mod vm;

use crate::config::{HypervisorType, InitSystem, TargetMode, VmConfig};
use crate::utils::error::DeploytixVmError;

#[derive(Parser)]
#[command(name = "deploytix-vm")]
#[command(
    author,
    version,
    about = "Automated virtualization host setup and Artix Linux guest installer"
)]
#[command(propagate_version = true)]
struct Cli {
    /// Enable verbose output
    #[arg(short, long, global = true)]
    verbose: bool,

    /// Dry run mode — show what would be done without making changes
    #[arg(short = 'n', long, global = true)]
    dry_run: bool,

    /// Target mode: "live" (default) or "chroot"
    #[arg(long, global = true, default_value = "live")]
    target: String,

    /// Root path for chroot target (required when --target chroot)
    #[arg(long, global = true)]
    root: Option<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Set up hypervisor and dependencies on the target system
    Setup {
        /// Path to configuration file
        #[arg(short, long)]
        config: Option<String>,
    },

    /// Create a new VM and install Artix Linux guest
    Create {
        /// Path to configuration file
        #[arg(short, long)]
        config: Option<String>,
    },

    /// List existing VMs
    List,

    /// Start a VM
    Start {
        /// VM name
        name: String,
    },

    /// Stop a VM
    Stop {
        /// VM name
        name: String,
    },

    /// Destroy a VM and remove its resources
    Destroy {
        /// VM name
        name: String,
    },

    /// Check host virtualization capability
    Check,

    /// Generate a sample configuration file
    GenerateConfig {
        /// Output path
        #[arg(short, long, default_value = "deploytix-vm.toml")]
        output: String,
    },

    /// Validate a configuration file
    Validate {
        /// Path to configuration file
        config: String,
    },

    /// Cleanup: remove VMs, bridges, and host configuration
    Cleanup {
        /// Specific VM to destroy (omit for full cleanup)
        #[arg(short = 'm', long)]
        vm: Option<String>,
    },
}

fn init_logging(verbose: bool) {
    let filter = if verbose {
        EnvFilter::new("debug")
    } else {
        EnvFilter::new("info")
    };

    tracing_subscriber::registry()
        .with(fmt::layer().with_target(false))
        .with(filter)
        .init();
}

fn parse_target_mode(s: &str) -> Result<TargetMode> {
    match s.to_lowercase().as_str() {
        "live" => Ok(TargetMode::Live),
        "chroot" => Ok(TargetMode::Chroot),
        _ => Err(anyhow::anyhow!(
            "Invalid target mode: '{}'. Valid options: live, chroot",
            s
        )),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    init_logging(cli.verbose);

    utils::signal::install_signal_handlers();

    let dry_run = cli.dry_run;
    if dry_run {
        info!("Running in dry-run mode — no changes will be made");
    }

    let target_mode = parse_target_mode(&cli.target)?;

    match cli.command {
        Some(Commands::Setup {
            config: config_path,
        }) => {
            cmd_setup(config_path, target_mode, cli.root, dry_run)?;
        }
        Some(Commands::Create {
            config: config_path,
        }) => {
            cmd_create(config_path, target_mode, cli.root, dry_run)?;
        }
        Some(Commands::List) => {
            cmd_list()?;
        }
        Some(Commands::Start { name }) => {
            cmd_start(&name, dry_run)?;
        }
        Some(Commands::Stop { name }) => {
            cmd_stop(&name, dry_run)?;
        }
        Some(Commands::Destroy { name }) => {
            cmd_destroy(&name, dry_run)?;
        }
        Some(Commands::Check) => {
            cmd_check()?;
        }
        Some(Commands::GenerateConfig { output }) => {
            cmd_generate_config(&output)?;
        }
        Some(Commands::Validate { config }) => {
            cmd_validate(&config)?;
        }
        Some(Commands::Cleanup { vm: vm_name }) => {
            cmd_cleanup(vm_name, dry_run)?;
        }
        None => {
            // Default: run interactive setup wizard
            cmd_setup(None, target_mode, cli.root, dry_run)?;
        }
    }

    Ok(())
}

fn cmd_setup(
    config_path: Option<String>,
    target_mode: TargetMode,
    root: Option<String>,
    dry_run: bool,
) -> Result<()> {
    if !nix::unistd::geteuid().is_root() {
        return Err(DeploytixVmError::NotRoot.into());
    }

    let config = if let Some(path) = config_path {
        info!("Loading configuration from {}", path);
        VmConfig::from_file(&path)?
    } else {
        info!("Starting interactive setup wizard");
        VmConfig::from_wizard(Some(target_mode.clone()), root.clone())?
    };

    let cmd = utils::command::CommandRunner::new(dry_run);
    let tgt = target::create_target(&config.target.mode, config.target.root.as_deref());

    // Detect host init system (default to runit for Artix)
    let host_init = detect_host_init();

    // Phase 1: Check capabilities
    info!("Phase 1: Checking virtualization capabilities");
    let cap = hypervisor::detection::detect_virt_capability()?;
    if !cap.hw_virt {
        return Err(DeploytixVmError::NoVirtSupport(
            "CPU does not support hardware virtualization (VT-x/AMD-V)".into(),
        )
        .into());
    }

    // Phase 2: Setup hypervisor
    info!("Phase 2: Setting up hypervisor");
    match config.hypervisor.hypervisor_type {
        HypervisorType::Kvm => {
            hypervisor::kvm::setup_kvm(&cmd, &config, tgt.as_ref(), &host_init)?;
        }
        HypervisorType::Xen => {
            hypervisor::xen::setup_xen(&cmd, &config, tgt.as_ref(), &host_init)?;
        }
    }

    // Phase 3: Setup networking
    info!("Phase 3: Setting up networking");
    vm::network::setup_network(&cmd, &config.network, tgt.as_ref(), &host_init)?;

    println!("✓ Hypervisor setup complete");
    Ok(())
}

fn cmd_create(
    config_path: Option<String>,
    target_mode: TargetMode,
    root: Option<String>,
    dry_run: bool,
) -> Result<()> {
    if !nix::unistd::geteuid().is_root() {
        return Err(DeploytixVmError::NotRoot.into());
    }

    let config = if let Some(path) = config_path {
        info!("Loading configuration from {}", path);
        VmConfig::from_file(&path)?
    } else {
        info!("Starting interactive VM creation wizard");
        VmConfig::from_wizard(Some(target_mode), root)?
    };

    config.validate()?;

    let cmd = utils::command::CommandRunner::new(dry_run);
    guest::installer::install_guest(&cmd, &config)?;

    println!("✓ Guest VM created");
    Ok(())
}

fn cmd_list() -> Result<()> {
    // Try virsh first, fall back to xl
    let cmd = utils::command::CommandRunner::new(false);
    if let Ok(Some(output)) = cmd.run_output("virsh", &["list", "--all"]) {
        println!("{}", output);
    } else if let Ok(Some(output)) = cmd.run_output("xl", &["list"]) {
        println!("{}", output);
    } else {
        println!("No hypervisor management tools found (virsh or xl).");
    }
    Ok(())
}

fn cmd_start(name: &str, dry_run: bool) -> Result<()> {
    let cmd = utils::command::CommandRunner::new(dry_run);
    // Try virsh, fall back to xl
    if cmd.run("virsh", &["start", name]).is_err() {
        cmd.run("xl", &["create", &format!("/etc/xen/{}.cfg", name)])?;
    }
    println!("✓ Started VM: {}", name);
    Ok(())
}

fn cmd_stop(name: &str, dry_run: bool) -> Result<()> {
    let cmd = utils::command::CommandRunner::new(dry_run);
    if cmd.run("virsh", &["shutdown", name]).is_err() {
        cmd.run("xl", &["shutdown", name])?;
    }
    println!("✓ Stopped VM: {}", name);
    Ok(())
}

fn cmd_destroy(name: &str, dry_run: bool) -> Result<()> {
    let cleaner = cleanup::Cleaner::new(dry_run);
    // Try KVM first, then Xen
    if cleaner.destroy_vm(name, &HypervisorType::Kvm).is_err() {
        cleaner.destroy_vm(name, &HypervisorType::Xen)?;
    }
    println!("✓ Destroyed VM: {}", name);
    Ok(())
}

fn cmd_check() -> Result<()> {
    let cap = hypervisor::detection::detect_virt_capability()?;
    hypervisor::detection::print_virt_report(&cap);
    Ok(())
}

fn cmd_generate_config(output: &str) -> Result<()> {
    let sample = VmConfig::sample();
    let content = toml::to_string_pretty(&sample)?;
    std::fs::write(output, content)?;
    println!("✓ Sample configuration written to {}", output);
    Ok(())
}

fn cmd_validate(config_path: &str) -> Result<()> {
    let config = VmConfig::from_file(config_path)?;
    config.validate()?;
    println!("✓ Configuration is valid");
    Ok(())
}

fn cmd_cleanup(vm_name: Option<String>, dry_run: bool) -> Result<()> {
    if !nix::unistd::geteuid().is_root() {
        return Err(DeploytixVmError::NotRoot.into());
    }

    let cleaner = cleanup::Cleaner::new(dry_run);

    if let Some(name) = vm_name {
        // Destroy specific VM
        if cleaner.destroy_vm(&name, &HypervisorType::Kvm).is_err() {
            cleaner.destroy_vm(&name, &HypervisorType::Xen)?;
        }
        println!("✓ Destroyed VM: {}", name);
    } else {
        cleaner.full_cleanup(&HypervisorType::Kvm, None)?;
        println!("✓ Full cleanup complete");
    }

    Ok(())
}

/// Detect the host's init system
fn detect_host_init() -> InitSystem {
    if std::path::Path::new("/run/runit").exists() {
        InitSystem::Runit
    } else if std::path::Path::new("/run/openrc").exists() {
        InitSystem::Openrc
    } else if std::path::Path::new("/run/s6-rc").exists()
        || std::path::Path::new("/etc/s6-rc").exists()
    {
        InitSystem::S6
    } else if utils::command::command_exists("dinitctl") {
        InitSystem::Dinit
    } else {
        // Default for Artix
        InitSystem::Runit
    }
}
