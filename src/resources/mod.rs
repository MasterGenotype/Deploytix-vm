//! Embedded resource templates
//!
//! Domain XML, xl.cfg, and bridge configs are generated programmatically in
//! vm/domain.rs and vm/network.rs.  The libvirt storage pool and NAT network
//! are now provisioned via virsh CLI calls in hypervisor/kvm.rs and
//! vm/network.rs, so no static XML templates are needed here.
