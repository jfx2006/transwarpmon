use crate::types::{HostList, NetworkError};
use libc::arpreq;
use pnet::datalink::{self, Channel, MacAddr, NetworkInterface};
use pnet::packet::arp::{ArpOperations, ArpPacket};
use pnet::packet::ethernet::{EthernetPacket, MutableEthernetPacket};
use std::mem;
use std::net::Ipv4Addr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArpReply {
    pub sender_ip: Ipv4Addr,
    pub sender_mac: MacAddr,
    pub target_ip: Ipv4Addr,
    pub target_mac: MacAddr,
}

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
                    if let Err(error) = arp_set(&interface, &reply) {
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

/* Functions adapted from https://github.com/rust-swifties/net-tools-rs */

/// Set IP address in arpreq structure
fn set_ip(req: &mut arpreq, ip: Ipv4Addr) -> Result<(), NetworkError> {
    // SAFETY: Casting to sockaddr_in to set IP address
    let sa = unsafe { &mut *(&mut req.arp_pa as *mut libc::sockaddr as *mut libc::sockaddr_in) };
    sa.sin_family = libc::AF_INET as libc::sa_family_t;
    sa.sin_addr.s_addr = u32::from(ip).to_be();

    Ok(())
}

/// Set MAC address in arpreq
fn set_mac(req: &mut arpreq, mac: MacAddr) -> Result<(), NetworkError> {
    let mac_bytes = mac.octets();

    // SAFETY: Set MAC address in arpreq structure
    let ha = unsafe { &mut *(&mut req.arp_ha as *mut libc::sockaddr) };
    ha.sa_family = libc::ARPHRD_ETHER as libc::sa_family_t;
    // SAFETY: Copy 6 bytes of MAC address to sockaddr sa_data
    // mac_bytes is guaranteed to be 6 bytes, sa_data has at least 14 bytes
    unsafe {
        std::ptr::copy_nonoverlapping(mac_bytes.as_ptr(), ha.sa_data.as_mut_ptr() as *mut u8, 6);
    }

    Ok(())
}

/// Set device name in arpreq structure
fn set_device(req: &mut arpreq, device: &str) -> Result<(), NetworkError> {
    let dev_bytes = device.as_bytes();
    if dev_bytes.len() >= libc::IFNAMSIZ {
        return Err(NetworkError::InterfaceNotFound {
            name: device.parse().unwrap(),
        });
    }
    // SAFETY: Casting byte slice to c_char slice for copy
    // Both types are single-byte and the length is preserved
    req.arp_dev[..dev_bytes.len()]
        .copy_from_slice(unsafe { &*(dev_bytes as *const [u8] as *const [libc::c_char]) });
    Ok(())
}

pub fn arp_set(
    interface: &datalink::NetworkInterface,
    reply: &ArpReply,
) -> Result<(), NetworkError> {
    // SAFETY: Creating a socket with valid domain, type, and protocol
    let sockfd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
    if sockfd < 0 {
        return Err(NetworkError::OSError {
            message: std::io::Error::last_os_error().to_string(),
        });
    }

    // SAFETY: Initialize arpreq structure with zeros
    let mut req: arpreq = unsafe { mem::zeroed() };

    set_ip(&mut req, reply.sender_ip).inspect_err(|_e| {
        // SAFETY: Closing valid socket fd before error return
        unsafe {
            libc::close(sockfd);
        }
    })?;

    set_mac(&mut req, reply.sender_mac).inspect_err(|_e| {
        // SAFETY: Closing valid socket fd before error return
        unsafe {
            libc::close(sockfd);
        }
    })?;

    set_device(&mut req, interface.name.as_str()).inspect_err(|_e| {
        // SAFETY: Closing valid socket fd before error return
        unsafe {
            libc::close(sockfd);
        }
    })?;

    req.arp_flags = libc::ATF_COM;

    // SAFETY: Calling ioctl with valid socket fd and properly initialized arpreq structure
    let result = unsafe { libc::ioctl(sockfd, libc::SIOCSARP as _, &req) };

    // SAFETY: Close the socket
    unsafe {
        libc::close(sockfd);
    }

    if result < 0 {
        let err = std::io::Error::last_os_error();
        let err_msg = match err.raw_os_error() {
            Some(libc::ENODEV) => "No such device",
            Some(libc::EPERM) => "Operation not permitted",
            Some(libc::EACCES) => "Permission denied",
            Some(libc::ENXIO) => "No such device or address",
            _ => &err.to_string(),
        };
        return Err(NetworkError::Other {
            message: format!("SIOCSARP: {}", err_msg),
        });
    }

    Ok(())
}
