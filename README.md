# TransWarpMon
Bridging the gap between MAC and IP. (Finally!)

## About
TransWarpMon watches Wi-Fi traffic on your OpenWrt "Dumb" AP and fills in
missing IPs/hostnames in "Associated Stations".

The idea is deliberately borrowed from [WarpMon](https://forum.openwrt.org/t/warpmon-wireless-arp-monitor/209917)
and aims to provide ready to go packages for OpenWrt.

TransWarpMon is implemented in Rust.

## What
OpenWrt can be configured as a "Dumb" Access Point, meaning that it only
handles Wi-Fi and does not handle DHCP or DNS.

A side effect of this is that hostnames are not displayed properly in
"Associated Stations".

<img src="./assets/associated_stations_before.png" width="726" height="113">

TransWarpMon has two method of fixing this.

First method is to watch for DHCP ACK packets and write the MAC->IP to /etc/ethers.

The other method is watching ARP replies and adding them to the system ARP
table.

The method used is determined at compile-time via Cargo features "dhcp" and "arp".

Either method to get IP addresses to display properly in Associated Stations.
Set OpenWrt to use a DNS server that can resolve your network's hostnames to display
hostnames as well.

<img src="./assets/associated_stations_after.png" width="726" height="113">

Yes, I realize that the name of the project no longer makes sense if it's monitoring
DHCP traffic instead of ARP. I'm not changing it now though.

## Status

This is mostly a proof of concept currently, but it is functional.

The ARP method is problematic as there is a lot of ARP traffic on a Wifi
network causing TransWarpMon to constantly be updating the ARP table. There's
probably a way to optimize that, but I chose to implement the DHCP ACK method
instead. There will be significantly fewer DHCP ACKs than ARP replies. 

The DHCP method writes MAC→IP pairs to /etc/ethers. It tracks the lease
time of each host, to avoid keeping stale entries. Lease pruning runs
roughly once an hour when an ACK is seen. **Note that Transwarpmon
will overwrite the existing file contents.** You've been warned.

### Missing Features

* APK package
* Luci support
* Init script
* Handling DHCP Releases
* Multiple devices<sup>1</sup>
* Unit tests

I will likely implement these features when I have time. In the meantime
PRs are welcome.

I only have one OpenWRT device on my network. TransWarpMon runs as designed
on it. This does not mean it will work on your device without modification.

<small>
1: Multiple device support is not yet implemented. If your WiFi network has
a 2.4Ghz and a 5Ghz (6Ghz) that are bridged, you can monitor the bridge
device. Don't try to run multiple Transwarpmon instances as they will interfere
with each other.
</small>

## Installing

Packages are not yet available. Binaries are available for aarch64-unknown-linux-musl
in the Releases section. The provided binary is built with DHCP support only.

## Using

**transwarpmon** used pcap to monitor network traffic for DHCP ACKs or ARP replies,
depending on how it was built. Root privileges are required.

```
Usage: transwarpmon [OPTIONS] <NETWORK_INTERFACE>

Arguments:
  <NETWORK_INTERFACE>

Options:
  -v, --verbose  
  -h, --help     Print help
  -V, --version  Print version
```

## Building

Cross compile for OpenWrt devices using [cross](https://github.com/cross-rs/cross).

```aiignore
cross build --target aarch64-unknown-linux-musl
```
or whatever your device's target might be.

Alternatively, something like this works:

- Install the OpenWrt toolchain for your device
- Add your device's target triple to Rust using Rustup

Then:
```bash
TOOLCHAIN_ROOT=$HOME/openwrt/toolchain-aarch64_cortex-a53_gcc-14.3.0_musl
TOOLCHAIN_PREFIX=aarch64-openwrt-linux-musl

export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=$TOOLCHAIN_PREFIX-gcc
export CC_aarch64_unknown_linux_musl=$TOOLCHAIN_PREFIX-gcc
export CXX_aarch64_unknown_linux_musl=$TOOLCHAIN_PREFIX-g++
export AR_aarch64_unknown_linux_musl=$TOOLCHAIN_PREFIX-ar

export PATH=$TOOLCHAIN_ROOT/bin:$PATH
```


## Future

Apparently there are DHCPLEASEQUERY and DHCPBULKLEASEQUERY operations that
might negate the need to monitor network traffic at all. Dnsmasq supports
DHCPLEASEQUERY. Might be interesting to look into.

## License

`TransWarpMon` is licensed under GPL-3.0-only. See LICENCE for details.

TransWarpMon contains code from [arp-whisper](https://crates.io/crates/arp-whisper) and
[net-tools-rs](https://github.com/rust-swifties/net-tools-rs) projects. net-tools-rs is
licensed under GPL-2.0-or-later, while arp-whisper is licensed under GPL-3.0-only. The
GPL-3.0 only licensing of this project is compatible with both.

Copyright (C) 2026 Rob Lemley
