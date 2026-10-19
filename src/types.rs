use pnet::datalink::MacAddr;
use std::error::Error;
use std::fmt;
use std::net::Ipv4Addr;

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
