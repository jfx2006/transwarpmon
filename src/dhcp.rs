use crate::types::NetworkError;
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::io::Write;
use std::net::Ipv4Addr;
use std::time::{Duration, SystemTime};

use pnet::datalink::{DataLinkReceiver, MacAddr};
use pnet::packet::Packet;
use pnet::packet::dhcp::{DhcpOperations, DhcpPacket};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket};
use pnet::packet::ip::IpNextHeaderProtocols;
use pnet::packet::ipv4::Ipv4Packet;
use pnet::packet::udp::UdpPacket;

const DHCP_SERVER_PORT: u16 = 67;
const DHCP_CLIENT_PORT: u16 = 68;
const DHCP_MAGIC_COOKIE: [u8; 4] = [0x63, 0x82, 0x53, 0x63];
const DHCP_ACK_MESSAGE: [u8; 3] = [0x35, 0x01, 0x05];
const DHCP_LEASE_TIME_OPTION: u8 = 51;
const LEASE_PRUNE_INTERVAL: Duration = Duration::from_mins(60);

const ETHERS_FILE: &str = "/etc/ethers";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DhcpAck {
    target_ip: Ipv4Addr,
    target_mac: MacAddr,
    lease_start: SystemTime,
    lease_time: Duration,
}

struct HostMap {
    _map: HashMap<Ipv4Addr, DhcpAck>,
    _last_prune: SystemTime,
}

impl HostMap {
    pub fn new() -> Self {
        Self {
            _map: HashMap::new(),
            _last_prune: SystemTime::now(),
        }
    }

    pub fn update(&mut self, reply: DhcpAck) -> Result<(), io::Error> {
        let mut pruned = false;
        let target_ip = reply.target_ip;
        let updated = match self._map.get(&target_ip) {
            None => {
                self._map.insert(target_ip, reply.clone());
                true
            }
            Some(_dhcp_ack) => {
                self._map
                    .entry(target_ip)
                    .and_modify(|ack| *ack = reply.clone());
                true
            }
        };
        if self.needs_pruning() {
            pruned = self.prune_expired_leases();
        }
        if updated || pruned {
            log::debug!(
                "Ethers entry updated: {} {}",
                reply.target_mac,
                reply.target_ip
            );
            return self.write_ethers();
        }
        Ok(())
    }

    fn needs_pruning(&self) -> bool {
        let now = SystemTime::now();
        now.duration_since(self._last_prune)
            .expect("last prune time is in the future")
            > LEASE_PRUNE_INTERVAL
    }

    fn prune_expired_leases(&mut self) -> bool {
        let mut __map = &mut self._map;
        let mut remove_list: Vec<Ipv4Addr> = vec![];
        for (ip, dhcpack) in &mut *__map {
            let now = SystemTime::now();
            let lease_duration = now
                .duration_since(dhcpack.lease_start)
                .expect("lease start time is in the future");
            if lease_duration > dhcpack.lease_time {
                remove_list.push(*ip)
            }
        }
        let num_pruned = remove_list.len();
        if !remove_list.is_empty() {
            for ip in remove_list {
                __map.remove(&ip);
            }
            self._last_prune = SystemTime::now();
            log::debug!("Pruned {} expired leases", num_pruned);
            return true;
        }
        false
    }

    fn write_ethers(&self) -> io::Result<()> {
        let mut file = File::create(ETHERS_FILE)?;
        for (ip, dhcpack) in &self._map {
            writeln!(file, "{} {}", dhcpack.target_mac, ip)?;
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

fn get_lease_duration(dhcp_payload: &[u8]) -> Result<Option<Duration>, NetworkError> {
    let mut byte: usize = 4; // Skip the magic cookie bytes
    while dhcp_payload[byte] != 255 {
        // 255 marks end of DHCP options
        let option = dhcp_payload[byte];
        let option_length = dhcp_payload[byte + 1] as usize;
        if option == DHCP_LEASE_TIME_OPTION {
            let option_value = &dhcp_payload[byte + 2..byte + 2 + (option_length)];
            let seconds = u32::from_be_bytes(option_value.try_into().unwrap());
            let duration = Duration::from_secs(u64::from(seconds));
            return Ok(Some(duration));
        }
        byte += 2 + option_length;
    }
    Err(NetworkError::InvalidDhcpPacket)
}

fn extract_dhcp_packet(frame: &[u8]) -> Result<Option<DhcpPacket<'_>>, NetworkError> {
    let ethernet_packet = EthernetPacket::new(frame).ok_or(NetworkError::InvalidFrame)?;
    if ethernet_packet.get_ethertype() != EtherTypes::Ipv4 {
        return Ok(None);
    }

    let ip_offset = EthernetPacket::minimum_packet_size();
    let ip_packet = Ipv4Packet::new(&frame[ip_offset..]).ok_or(NetworkError::InvalidIpPacket)?;
    if ip_packet.get_next_level_protocol() != IpNextHeaderProtocols::Udp {
        return Ok(None);
    }

    let udp_offset = ip_offset + Ipv4Packet::minimum_packet_size();
    let udp_packet = UdpPacket::new(&frame[udp_offset..]).ok_or(NetworkError::InvalidUdpPacket)?;
    if udp_packet.get_source() != DHCP_SERVER_PORT
        && udp_packet.get_destination() != DHCP_CLIENT_PORT
    {
        return Ok(None);
    }

    let dhcp_offset = udp_offset + UdpPacket::minimum_packet_size();
    let dhcp_packet =
        DhcpPacket::new(&frame[dhcp_offset..]).ok_or(NetworkError::InvalidDhcpPacket)?;
    if dhcp_packet.get_op() != DhcpOperations::Reply {
        return Ok(None);
    }

    Ok(Some(dhcp_packet))
}

pub fn parse_dhcp_ack(frame: &[u8]) -> Result<Option<DhcpAck>, NetworkError> {
    let dhcp_packet = match extract_dhcp_packet(frame)? {
        Some(packet) => packet,
        None => return Ok(None),
    };

    let dhcp_payload = dhcp_packet.payload();
    if !is_dhcp_ack(dhcp_payload) {
        return Ok(None);
    }

    let lease_duration =
        get_lease_duration(dhcp_payload)?.ok_or(NetworkError::InvalidDhcpPacket)?;
    Ok(Some(DhcpAck {
        target_ip: dhcp_packet.get_yiaddr(),
        target_mac: dhcp_packet.get_chaddr(),
        lease_start: SystemTime::now(),
        lease_time: lease_duration,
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
                if let Err(error) = known_hosts.update(reply) {
                    log::warn!("Failed to update {ETHERS_FILE}.");
                    return Err(NetworkError::OSError {
                        message: error.to_string(),
                    });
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
