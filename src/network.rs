use pnet::datalink::{self, Channel, NetworkInterface};
use pnet::packet::arp::{ArpOperations, ArpPacket};
use pnet::packet::ethernet::{EthernetPacket, MutableEthernetPacket};

use crate::arp;
use crate::types::*;

pub fn parse_arp_reply(frame: &[u8]) -> Result<Option<ArpReply>, NetworkError> {
    let arp_offset = MutableEthernetPacket::minimum_packet_size();
    let arp_bytes = frame.get(arp_offset..).ok_or(NetworkError::InvalidFrame)?;
    let arp_packet = ArpPacket::new(arp_bytes).ok_or(NetworkError::InvalidFrame)?;

    if arp_packet.get_operation() != ArpOperations::Reply {
        return Ok(None);
    }

    Ok(Some(ArpReply {
        sender_ip: arp_packet.get_sender_proto_addr(),
        sender_mac: arp_packet.get_sender_hw_addr(),
        target_ip: arp_packet.get_target_proto_addr(),
        target_mac: arp_packet.get_target_hw_addr(),
    }))
}

pub fn process_arp_frame(
    interface: &NetworkInterface,
    frame: &[u8],
) -> Result<Option<ArpReply>, NetworkError> {
    let ethernet_packet = EthernetPacket::new(frame).unwrap();

    if Some(ethernet_packet.get_source()) == interface.mac
        || Some(ethernet_packet.get_destination()) == interface.mac
    {
        log::debug!("Skipping reply to/from me: {}", interface.mac.unwrap());
        return Ok(None);
    }

    let Some(reply) = parse_arp_reply(frame)? else {
        return Ok(None);
    };

    Ok(Some(reply))
}

pub fn monitor_arp_replies(interface_name: &str) -> Result<(), NetworkError> {
    let interface = datalink::interfaces()
        .into_iter()
        .find(|iface| iface.name == interface_name)
        .ok_or_else(|| NetworkError::InterfaceNotFound {
            name: interface_name.to_owned(),
        })?;

    let (_sender, mut receiver) = match datalink::channel(&interface, Default::default()) {
        Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
        Ok(_) => return Err(NetworkError::UnsupportedChannel),
        Err(error) => {
            return Err(NetworkError::ChannelOpen {
                message: error.to_string(),
            });
        }
    };

    let mut host_list: HostList = HostList::new();

    log::info!("Listening for ARP replies on {}.", interface_name,);

    loop {
        let frame = match receiver.next() {
            Ok(frame) => frame,
            Err(error) => {
                log::warn!("Failed to read frame: {error}");
                continue;
            }
        };

        match process_arp_frame(&interface, frame) {
            Ok(Some(reply)) => {
                if host_list.is_known(&reply.sender_ip) {
                    log::debug!(
                        "Skipping known host {} to {} on {}.",
                        reply.sender_ip,
                        reply.sender_mac,
                        interface_name,
                    );
                }
                if !host_list.is_known(&reply.sender_ip) {
                    if let Err(error) = arp::arp_set(&interface, &reply) {
                        log::error!(
                            "Failed to set ARP entry for {} to {} on {}.",
                            reply.sender_ip,
                            reply.sender_mac,
                            interface_name,
                        );
                        return Err(error);
                    }
                    host_list.add_or_update(reply.sender_ip, reply.sender_mac);
                    log::debug!(
                        "Set ARP entry for {} to {} on {}.",
                        reply.sender_ip,
                        reply.sender_mac,
                        interface_name,
                    );
                } else {
                    log::debug!(
                        "Skipping known host {} to {} on {}.",
                        reply.sender_ip,
                        reply.sender_mac,
                        interface_name,
                    );
                }
            }
            Ok(None) => {}
            Err(NetworkError::InvalidFrame) => {
                log::warn!("Ignoring malformed Ethernet or ARP frame");
            }
            Err(error) => {
                log::warn!("Ignoring frame due to error: {error}");
            }
        }
    }
}
