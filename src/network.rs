use crate::types::*;
use pnet::datalink;
use pnet::datalink::{Channel, DataLinkReceiver, NetworkInterface};

#[cfg(feature = "arp")]
use crate::arp::*;

#[cfg(feature = "dhcp")]
use crate::dhcp::*;

fn get_interface(interface_name: &str) -> Result<Option<NetworkInterface>, NetworkError> {
    let interface = datalink::interfaces()
        .into_iter()
        .find(|iface| iface.name == interface_name)
        .ok_or_else(|| NetworkError::InterfaceNotFound {
            name: interface_name.to_owned(),
        })?;

    Ok(Some(interface))
}

fn get_channel_receiver(
    interface: &NetworkInterface,
) -> Result<Option<Box<dyn DataLinkReceiver>>, NetworkError> {
    match datalink::channel(interface, Default::default()) {
        Ok(Channel::Ethernet(_, rx)) => Ok(Some(rx)),
        Ok(_) => Err(NetworkError::UnsupportedChannel),
        Err(error) => Err(NetworkError::ChannelOpen {
            message: error.to_string(),
        }),
    }
}

#[cfg(feature = "arp")]
pub fn monitor_network(interface_name: &str) -> Result<(), NetworkError> {
    let interface = match get_interface(interface_name)? {
        Some(interface) => interface,
        None => {
            return Err(NetworkError::InterfaceNotFound {
                name: interface_name.to_owned(),
            });
        }
    };

    let receiver = match get_channel_receiver(&interface)? {
        Some(rx) => rx,
        None => {
            return Err(NetworkError::ChannelOpen {
                message: "No receiver returned".to_string(),
            });
        }
    };
    log::info!("Listening for ARP replies on {}.", interface_name,);
    monitor_arp_replies(&interface, receiver)
}

#[cfg(feature = "dhcp")]
pub fn monitor_network(interface_name: &str) -> Result<(), NetworkError> {
    let interface = match get_interface(interface_name)? {
        Some(interface) => interface,
        None => {
            return Err(NetworkError::InterfaceNotFound {
                name: interface_name.to_owned(),
            });
        }
    };

    let receiver = match get_channel_receiver(&interface)? {
        Some(rx) => rx,
        None => {
            return Err(NetworkError::ChannelOpen {
                message: "No receiver returned".to_string(),
            });
        }
    };
    log::info!("Listening for DHCP ACKs on {}.", interface_name,);
    monitor_dhcp_acks(receiver)
}
