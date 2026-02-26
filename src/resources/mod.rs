//! Embedded resource templates
//!
//! Templates for libvirt XML, xl.cfg, bridge configs, etc.
//! These are generated programmatically in vm/domain.rs and vm/network.rs
//! rather than embedded as static files, but this module provides
//! any additional static resources needed.

/// Default libvirt storage pool XML
#[allow(dead_code)]
pub const DEFAULT_POOL_XML: &str = r#"<pool type='dir'>
  <name>default</name>
  <target>
    <path>/var/lib/libvirt/images</path>
  </target>
</pool>"#;

/// Default libvirt NAT network XML
#[allow(dead_code)]
pub const DEFAULT_NAT_NETWORK_XML: &str = r#"<network>
  <name>default</name>
  <forward mode='nat'/>
  <bridge name='virbr0' stp='on' delay='0'/>
  <ip address='192.168.122.1' netmask='255.255.255.0'>
    <dhcp>
      <range start='192.168.122.2' end='192.168.122.254'/>
    </dhcp>
  </ip>
</network>"#;
