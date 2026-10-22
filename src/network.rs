use crate::types::*;

#[cfg(feature = "arp")]
use crate::arp::*;

#[cfg(feature = "arp")]
pub fn monitor_network(interface_name: &str) -> Result<(), NetworkError> {
    monitor_arp_replies(interface_name)
}
