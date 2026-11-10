use std::io::Write;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::net::Ipv4Addr;
use crate::types::{NetworkError};

use pnet::datalink::{DataLinkReceiver, MacAddr};
use pnet::packet::dhcp::{DhcpOperations, DhcpPacket};
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::Packet;
use pnet::packet::udp::UdpPacket;

const DHCP_SERVER_PORT: u16 = 67;
const DHCP_CLIENT_PORT: u16 = 68;
const DHCP_MAGIC_COOKIE: [u8; 4] = [0x63, 0x82, 0x53, 0x63];
const DHCP_ACK_MESSAGE: [u8; 3] = [0x35, 0x01, 0x05];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DhcpAck {
    pub target_ip: Ipv4Addr,
    pub target_mac: MacAddr,
}

struct HostMap {
    _map: HashMap<Ipv4Addr, MacAddr>,
}

impl HostMap {
    pub fn new() -> Self {
        Self { _map: HashMap::new() }
    }

    pub fn update(&mut self, reply: DhcpAck) {
        let mut updated = false;
        match self._map.get(&reply.target_ip) {
            None => {
                self._map.insert(reply.target_ip, reply.target_mac);
                updated = true;
            }
            Some(target_mac) => {
                if *target_mac != reply.target_mac {
                    self._map.entry(reply.target_ip).and_modify(|mac| *mac = reply.target_mac);
                    updated = true;
                }
            }
        }
        if updated {
            self.write_ethers().unwrap();
            log::debug!("Ethers entry updated: {} {}", reply.target_mac, reply.target_ip);
        }
    }

    pub fn write_ethers(&self) -> io::Result<()> {
        let mut file = File::create("/etc/ethers")?;
        for (ip, mac) in &self._map {
            writeln!(file, "{} {}", mac, ip)?;
        }
        file.flush()?;
        Ok(())
    }
}

fn is_dhcp_ack(dhcp_payload: &[u8]) -> bool {
    //
    if dhcp_payload.len() < 7 {
        return false;
    }

    // Payload is 4-byte magic cookie followed by other options.
    // First option is the dhcp message type.
    // 3 bytes: [Message Type Option: 53, length: 1, Message Type: 5 (ACK)]
    let magic_cookie = &dhcp_payload[0..4];
    if magic_cookie != DHCP_MAGIC_COOKIE {
        return false;
    }
    let first_option = &dhcp_payload[4..7];
    first_option == DHCP_ACK_MESSAGE
}

pub fn parse_dhcp_ack(frame: &[u8]) -> Result<Option<DhcpAck>, NetworkError> {
    let e_packet = EthernetPacket::new(frame).ok_or(NetworkError::InvalidFrame)?;
    if e_packet.get_ethertype() != EtherTypes::Ipv4 {
        return Ok(None);
    }
    let ip_packet = Ipv4Packet::new(e_packet.payload()).ok_or(NetworkError::InvalidIpPacket)?;
    if ip_packet.get_next_level_protocol() != IpNextHeaderProtocols::Udp {
        return Ok(None);
    }
    let udp_packet = UdpPacket::new(ip_packet.payload()).ok_or(NetworkError::InvalidUdpPacket)?;
    let udp_source = udp_packet.get_source();
    let udp_destination = udp_packet.get_destination();
    if udp_source != DHCP_SERVER_PORT && udp_destination != DHCP_CLIENT_PORT {
        return Ok(None);
    }
    let dhcp_packet = DhcpPacket::new(udp_packet.payload()).ok_or(NetworkError::InvalidDhcpPacket)?;

    if dhcp_packet.get_op() != DhcpOperations::Reply {
        return Ok(None);
    }

    if !is_dhcp_ack(dhcp_packet.payload()) {
        return Ok(None);
    }

    Ok(Some(DhcpAck {
        target_ip: dhcp_packet.get_yiaddr(),
        target_mac: dhcp_packet.get_chaddr(),
    }))
}


fn process_dhcp_frame(frame: &[u8]) -> Result<Option<DhcpAck>, NetworkError> {
    let Some(reply) = parse_dhcp_ack(frame)? else {
        return Ok(None);
    };

    Ok(Some(reply))
}

pub fn monitor_dhcp_acks(mut receiver: Box<dyn DataLinkReceiver>) -> Result<(), NetworkError> {
    let mut known_hosts: HostMap = HostMap::new();

    loop {
        let frame = match receiver.next() {
            Ok(frame) => frame,
            Err(error) => {
                log::warn!("Failed to read frame: {error}");
                continue;
            }
        };
        match process_dhcp_frame(frame) {
            Ok(Some(reply)) => {
               known_hosts.update(reply);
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



