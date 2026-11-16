use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkError {
    InvalidFrame,
    InterfaceNotFound {
        name: String,
    },
    ChannelOpen {
        message: String,
    },
    UnsupportedChannel,
    InvalidIpPacket,
    InvalidUdpPacket,
    InvalidDhcpPacket,
    #[allow(unused)]
    Other {
        message: String,
    },
    OSError {
        message: String,
    },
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
            Self::InvalidIpPacket => write!(f, "invalid ip packet"),
            Self::InvalidUdpPacket => write!(f, "invalid udp packet"),
            Self::InvalidDhcpPacket => write!(f, "invalid dhcp packet"),
            Self::Other { message } => write!(f, "{message}"),
            Self::OSError { message } => write!(f, "{message}"),
        }
    }
}

impl Error for NetworkError {}
