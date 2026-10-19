use crate::types::{ArpReply, NetworkError};
use libc::arpreq;
use pnet::datalink::{self, MacAddr};
use std::mem;
use std::net::Ipv4Addr;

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
pub(super) fn set_mac(req: &mut arpreq, mac: MacAddr) -> Result<(), NetworkError> {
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
pub(super) fn set_device(req: &mut arpreq, device: &str) -> Result<(), NetworkError> {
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

    let flags = libc::ATF_PERM | libc::ATF_COM;
    req.arp_flags = flags;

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
