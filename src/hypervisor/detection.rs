//! Hardware virtualization capability detection

use crate::utils::command::{command_exists, run_command_output};
use crate::utils::error::{DeploytixVmError, Result};
use tracing::{debug, info};

/// CPU virtualization capability
#[derive(Debug)]
pub struct VirtCapability {
    /// CPU supports hardware virtualization (VT-x or AMD-V)
    pub hw_virt: bool,
    /// CPU vendor string (GenuineIntel, AuthenticAMD)
    pub vendor: String,
    /// Specific extension name (vmx for Intel, svm for AMD)
    pub extension: String,
    /// IOMMU support (VT-d / AMD-Vi)
    pub iommu: bool,
    /// KVM module loaded or available
    pub kvm_available: bool,
    /// Xen hypervisor running (dom0)
    pub xen_running: bool,
}

/// Detect CPU virtualization capabilities
pub fn detect_virt_capability() -> Result<VirtCapability> {
    info!("Detecting virtualization capabilities");

    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").map_err(|e| {
        DeploytixVmError::NoVirtSupport(format!("Cannot read /proc/cpuinfo: {}", e))
    })?;

    // Detect vendor
    let vendor = if cpuinfo.contains("GenuineIntel") {
        "GenuineIntel".to_string()
    } else if cpuinfo.contains("AuthenticAMD") {
        "AuthenticAMD".to_string()
    } else {
        "Unknown".to_string()
    };

    // Detect hardware virt extensions
    let has_vmx = cpuinfo.contains(" vmx ");
    let has_svm = cpuinfo.contains(" svm ");
    let hw_virt = has_vmx || has_svm;
    let extension = if has_vmx {
        "vmx".to_string()
    } else if has_svm {
        "svm".to_string()
    } else {
        "none".to_string()
    };

    debug!("CPU vendor: {}, extension: {}", vendor, extension);

    // Check IOMMU
    let iommu = std::path::Path::new("/sys/class/iommu").exists()
        && std::fs::read_dir("/sys/class/iommu")
            .map(|mut d| d.next().is_some())
            .unwrap_or(false);

    // Check KVM availability
    let kvm_available = std::path::Path::new("/dev/kvm").exists()
        || module_available("kvm")
        || module_available("kvm_intel")
        || module_available("kvm_amd");

    // Check if running under Xen dom0
    let xen_running = std::path::Path::new("/proc/xen/capabilities").exists();

    let cap = VirtCapability {
        hw_virt,
        vendor,
        extension,
        iommu,
        kvm_available,
        xen_running,
    };

    info!(
        "Virt capability: hw_virt={}, ext={}, iommu={}, kvm={}, xen={}",
        cap.hw_virt, cap.extension, cap.iommu, cap.kvm_available, cap.xen_running
    );

    Ok(cap)
}

/// Check if a kernel module is available (loaded or loadable)
fn module_available(module: &str) -> bool {
    // Check if loaded
    let loaded = std::fs::read_to_string("/proc/modules")
        .map(|m| m.lines().any(|l| l.starts_with(module)))
        .unwrap_or(false);
    if loaded {
        return true;
    }

    // Check if modprobe can find it
    if command_exists("modprobe") {
        run_command_output("modprobe", &["--dry-run", module]).is_ok()
    } else {
        false
    }
}

/// Print a human-readable virtualization check report
pub fn print_virt_report(cap: &VirtCapability) {
    println!("Virtualization Capability Report");
    println!("{}", "─".repeat(40));
    println!("  CPU vendor:     {}", cap.vendor);
    println!(
        "  HW virt:        {} ({})",
        if cap.hw_virt { "✓" } else { "✗" },
        cap.extension
    );
    println!("  IOMMU:          {}", if cap.iommu { "✓" } else { "✗" });
    println!(
        "  KVM available:  {}",
        if cap.kvm_available { "✓" } else { "✗" }
    );
    println!(
        "  Xen dom0:       {}",
        if cap.xen_running { "✓" } else { "✗" }
    );
}
