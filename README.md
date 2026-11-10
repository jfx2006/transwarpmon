# TransWarpMon
Bridging the gap between MAC and IP. (Finally!)

## About
TransWarpMon watches for ARP replies on your OpenWrt "Dumb" AP and adds them
to the ARP table so hostnames are displayed properly in "Associated Stations".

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

## Status

This is mostly a proof of concept currently, but it is functional.

The ARP method is problematic as there is a lot of ARP traffic on a Wifi
network causing TransWarpMon to constantly be updating the ARP table. There's
probably a way to optimize that, but I chose to implement the DHCP ACK method
instead and write to /etc/ethers. There will be significantly less DHCP traffic
so the file should not be written too often (assuming the lease time is something
sane).

The DHCP method does not take into account the lease time, so it's possible
to have state entries in the file. This won't be a problem for networks where
it's a known set of devices like a home network. Something like a coffee shop
or hotel public Wi-Fi network will eventually have a lot of state entries.

There is no Luci support, no init script to run at startup, and no package
available.

I will likely implement these features when I have time. In the meantime
PRs are welcome.

I only have one OpenWRT device on my network. TransWarpMon runs as designed
on it. This does not mean it will work on your device without modification.

## Installing

Packages and binaries are not yet available.

## Using

**transwarpmon** modifies the ARP table, so root privileges are required.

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

## License

`TransWarpMon` is licensed under GPL-3.0-only. See LICENCE for details.

TransWarpMon contains code from [arp-whisper](https://crates.io/crates/arp-whisper) and
[net-tools-rs](https://github.com/rust-swifties/net-tools-rs) projects. net-tools-rs is
licensed under GPL-2.0-or-later, while arp-whisper is licensed under GPL-3.0-only. The
GPL-3.0 only licensing of this project is compatible with both.

Copyright (C) 2026 Rob Lemley
