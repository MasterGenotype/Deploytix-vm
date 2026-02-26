//! Package lists for each hypervisor setup

use crate::config::{HypervisorConfig, InitSystem, NetworkMode};

/// Return the list of packages needed for QEMU/KVM
pub fn kvm_packages(
    config: &HypervisorConfig,
    net_mode: &NetworkMode,
    init: &InitSystem,
) -> Vec<String> {
    let suffix = init.package_suffix();
    let mut pkgs = vec![
        "qemu-base".to_string(),
        "qemu-img".to_string(),
        "iptables-nft".to_string(),
        "dmidecode".to_string(),
    ];

    if config.enable_libvirt {
        pkgs.push("libvirt".to_string());
        pkgs.push(format!("libvirt-{}", suffix));
        pkgs.push("virt-install".to_string());
        pkgs.push("virt-viewer".to_string());
    }

    match net_mode {
        NetworkMode::Bridge => {
            pkgs.push("bridge-utils".to_string());
        }
        NetworkMode::Nat => {
            pkgs.push("dnsmasq".to_string());
        }
        NetworkMode::None => {}
    }

    pkgs
}

/// Return the list of packages needed for Xen
pub fn xen_packages(init: &InitSystem) -> Vec<String> {
    let suffix = init.package_suffix();
    vec![
        "xen".to_string(),
        format!("xen-{}", suffix),
        "xen-docs".to_string(),
        "bridge-utils".to_string(),
        "iptables-nft".to_string(),
    ]
}

/// Return common packages needed regardless of hypervisor
#[allow(dead_code)]
pub fn common_packages() -> Vec<String> {
    vec!["wget".to_string(), "curl".to_string()]
}
