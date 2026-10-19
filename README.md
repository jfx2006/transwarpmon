# TransWarpMon
Bridging the gap between MAC and IP. (Finally!)

## About
TransWarpMon watches for ARP replies on your OpenWrt "Dumb" AP and adds them
to the ARP table so hostnames are displayed properly in "Associated Stations".

The idea is deliberately borrowed from [WarpMon](https://forum.openwrt.org/t/warpmon-wireless-arp-monitor/209917)
and aims to provide ready to go packages for OpenWrt.

TransWarpMon is implemented in Rust.

Some code was lifted from [arp-whisper](https://crates.io/crates/arp-whisper) and
[net-tools-rs](https://github.com/rust-swifties/net-tools-rs).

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
