use pnet::datalink::MacAddr;
use std::error::Error;
use std::fmt;
use std::net::Ipv4Addr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    pub ip_address: Ipv4Addr,
    pub mac_address: MacAddr,
}

pub struct HostList {
    hosts: Vec<Host>,
}

impl HostList {
    pub fn new() -> Self {
        Self { hosts: Vec::new() }
    }

    pub fn add_or_update(&mut self, ip_address: Ipv4Addr, mac_address: MacAddr) {
        if let Some(existing) = self
            .hosts
            .iter_mut()
            .find(|h| h.ip_address == ip_address)
        {
            *existing = Host {ip_address, mac_address};
        } else {
            log::debug!("Adding new host {} to {}.", ip_address, mac_address);
            self.hosts.push(Host {ip_address, mac_address});
        }
    }

    pub fn is_known(&self, ip: &Ipv4Addr) -> bool {
        self.hosts.iter().any(|h| &h.ip_address == ip)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpReply {
    pub sender_ip: Ipv4Addr,
    pub sender_mac: MacAddr,
    pub target_ip: Ipv4Addr,
    pub target_mac: MacAddr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkError {
    InvalidFrame,
    InterfaceNotFound { name: String },
    ChannelOpen { message: String },
    UnsupportedChannel,
    Other { message: String },
    OSError { message: String },
}

impl fmt::Display for NetworkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrame => write!(f, "frame is too short or malformed"),
            Self::InterfaceNotFound { name } => write!(f, "interface not found: {name}"),
            Self::ChannelOpen { message } => {
                write!(f, "failed to open datalink channel: {message}")
            }
            Self::UnsupportedChannel => write!(f, "unsupported datalink channel"),
            Self::Other { message } => write!(f, "{message}"),
            Self::OSError { message } => write!(f, "{message}"),
        }
    }
}

impl Error for NetworkError {}
