#!/usr/bin/env python3
"""
Build OpenWrt 25.12+ (.apk v2, compatible with apk-tools 3.x)
package from a prebuilt static musl `transwarpmon` binary using Python 3 stdlib (zero SDK needed).

This script is a hack and slash of package-openwrt.sh from https://github.com/viogus/keelscale
"""

import argparse
import gzip
import hashlib
import io
import os
import pathlib
import struct
import tarfile
import tomllib
import zlib
from collections import namedtuple

SCRIPT_DIR = os.path.dirname(os.path.abspath(__file__))
REPO_ROOT = os.path.dirname(SCRIPT_DIR)

MAX_BIN_BYTES = 26214400

def fail(msg: str) -> None:
    raise SystemExit(f"package-openwrt error: {msg}")

def read_bytes(path: str) -> bytes:
    with open(path, "rb") as fh:
        return fh.read()

def validate_elf_binary(buf: bytes, expected_arch: str) -> None:
    if not (0 < len(buf) <= MAX_BIN_BYTES):
        fail(f"binary size {len(buf)} out of range (1..={MAX_BIN_BYTES})")
    if len(buf) < 64 or buf[:6] != b"\x7fELF\x02\x01":
        fail("binary is not a 64-bit little-endian ELF executable")
    e_machine = struct.unpack_from("<H", buf, 18)[0]
    want_machine = 0
    if expected_arch.startswith("aarch64"):
        want_machine = 183
    elif expected_arch == "x86_64":
        want_machine = 62
    else:
        fail(f"unsupported OpenWrt arch '{expected_arch}' (expected aarch64* or x86_64)")
    if e_machine != want_machine:
        fail(f"ELF e_machine {e_machine} does not match arch '{expected_arch}' (expected {want_machine})")
    e_phoff = struct.unpack_from("<Q", buf, 32)[0]
    e_phentsize = struct.unpack_from("<H", buf, 54)[0]
    e_phnum = struct.unpack_from("<H", buf, 56)[0]
    if e_phentsize < 4 or e_phoff + e_phentsize * e_phnum > len(buf):
        fail("ELF program header table is truncated")


def build_files(bin_path, arch):
    transwarpmon_bin = read_bytes(bin_path)
    validate_elf_binary(transwarpmon_bin, arch)

    config = read_bytes(os.path.join(REPO_ROOT, "scripts", "config", "transwarpmon"))
    init_procd = read_bytes(os.path.join(REPO_ROOT, "scripts", "init", "transwarpmon"))
    # uci_defaults = read_bytes(
    #     os.path.join(repo_root, "packaging", "openwrt", "keelscale", "files", "99-keelscale.uci-defaults")
    # )
    license_txt = read_bytes(os.path.join(REPO_ROOT, "LICENSE"))
    # notice_txt = read_bytes(os.path.join(repo_root, "NOTICE"))
    # keep_d = b"/etc/keelscale/\n"

    # Explicit parent-before-child directory list required by apk-tools 3.x.
    dirs = [
        ("etc", 0o755),
        ("etc/config", 0o755),
        ("etc/init.d", 0o755),
        # ("lib", 0o755),
        # ("lib/upgrade", 0o755),
        # ("lib/upgrade/keep.d", 0o755),
        ("usr", 0o755),
        ("usr/sbin", 0o755),
        ("usr/share", 0o755),
        ("usr/share/licenses", 0o755),
        ("usr/share/licenses/transwarpmon", 0o755),
    ]

    files = [
        ("etc/config/transwarpmon", config, 0o644),
        ("etc/init.d/transwarpmon", init_procd, 0o755),
        # ("lib/upgrade/keep.d/keelscale", keep_d, 0o644),
        ("usr/sbin/transwarpmon", transwarpmon_bin, 0o755),
        ("usr/share/licenses/transwarpmon/LICENSE", license_txt, 0o644),
    ]

    symlinks = [
    #     ("usr/local/bin/keel", "keelscaled"),
    #     ("usr/bin/keel", "../local/bin/keelscaled"),
    ]

    return dirs, files, symlinks

def get_package_metadata():
    with open("Cargo.toml", "rb") as f:
        metadata = tomllib.load(f)

    MetaData = namedtuple("MetaData", ["version", "release", "description", "license", "url"])

    version = metadata["package"]["version"]
    release = metadata["package"]["metadata"]["release"]
    description = metadata["package"]["description"]
    _license = metadata["package"]["license"]
    url = metadata["package"]["repository"]
    return MetaData(version, release, description, _license, url)


def make_tarinfo(name: str, mode: int, size: int = 0, typ=tarfile.REGTYPE, linkname: str = "") -> tarfile.TarInfo:
    ti = tarfile.TarInfo(name)
    ti.type = bytes(typ, encoding="utf-8")
    ti.mode = mode
    ti.size = size
    ti.uid = 0
    ti.gid = 0
    ti.uname = ""
    ti.gname = ""
    ti.mtime = 0
    if linkname:
        ti.linkname = linkname
    return ti

def build_data_tar(dirs, files, symlinks) -> bytes:
    fmt = tarfile.PAX_FORMAT
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=fmt) as tf:
        for d, mode in dirs:
            tf.addfile(make_tarinfo(d, mode, typ=tarfile.DIRTYPE))
        for name, content, mode in files:
            ti = make_tarinfo(name, mode, size=len(content), typ=tarfile.REGTYPE)
            ti.pax_headers = {
                "APK-TOOLS.checksum.SHA1": hashlib.sha1(content).hexdigest(),
            }
            tf.addfile(ti, io.BytesIO(content))
        for name, target in symlinks:
            ti = make_tarinfo(name, 0o777, size=0, typ=tarfile.SYMTYPE, linkname=target)
            ti.pax_headers = {
                "APK-TOOLS.checksum.SHA1": hashlib.sha1(target.encode("utf-8")).hexdigest(),
            }
            tf.addfile(ti)
    return buf.getvalue()

def build_apk_package(dirs, files, symlinks, out_dir: str, arch: str) -> str:
    apk_data_gz = gzip.compress(build_data_tar(dirs, files, symlinks), compresslevel=9, mtime=0)
    apk_data_hash = hashlib.sha256(apk_data_gz).hexdigest()

    installed_size = sum(len(content) for _, content, _ in files)

    metadata = get_package_metadata()


    pkginfo = (
        f"pkgname = transwarpmon\n"
        f"pkgver = {metadata.version}-r{metadata.release}\n"
        f"pkgdesc = {metadata.description}\n"
        f"url = {metadata.url}\n"
        f"size = {installed_size}\n"
        f"arch = {arch}\n"
        f"origin = transwarpmon\n"
        f"license = {metadata.license}\n"
        f"depend = libc\n"
        f"datahash = {apk_data_hash}\n"
    ).encode()

    # Lifecycle hooks:
    apk_post_install = read_bytes(os.path.join(REPO_ROOT, "scripts", "lifecycle", "postinstall.sh"))
    # apk_post_upgrade =
    apk_pre_deinstall = read_bytes(os.path.join(REPO_ROOT, "scripts", "lifecycle", "predeinstall.sh"))

    ctrl_buf = io.BytesIO()
    with tarfile.open(fileobj=ctrl_buf, mode="w", format=tarfile.USTAR_FORMAT) as tf:
        for name, body, mode in [
            (".PKGINFO", pkginfo, 0o644),
            (".post-install", apk_post_install, 0o755),
            # (".post-upgrade", apk_post_upgrade, 0o755),
            (".pre-deinstall", apk_pre_deinstall, 0o755),
        ]:
            tf.addfile(make_tarinfo(name, mode, size=len(body)), io.BytesIO(body))

    ctrl_raw = ctrl_buf.getvalue()
    end = len(ctrl_raw)
    while end >= 512 and ctrl_raw[end - 512 : end] == b"\x00" * 512:
        end -= 512
    if end == 0:
        fail("APK control tar unexpectedly empty after EOF trimming")
    apk_ctrl_gz = gzip.compress(ctrl_raw[:end], compresslevel=9, mtime=0)

    apk_out = os.path.join(out_dir, f"transwarpmon-{metadata.version}-{metadata.release}-{arch}.apk")
    with open(apk_out, "wb") as fh:
        fh.write(apk_ctrl_gz)
        fh.write(apk_data_gz)

    return apk_out


def verify_apk(path: str, files, symlinks) -> None:
    required_files = {name for name, _, _ in files}
    required_symlinks = dict(symlinks)

    raw = read_bytes(path)
    d1 = zlib.decompressobj(16 + zlib.MAX_WBITS)
    ctrl_bytes = d1.decompress(raw) + d1.flush()
    rem = d1.unused_data
    if not rem:
        fail("APK missing second gzip stream (data.tar.gz)")
    if len(ctrl_bytes) == 0 or len(ctrl_bytes) % 512 != 0 or ctrl_bytes[-512:] == b"\x00" * 512:
        fail("APK control tar must be non-empty 512B-aligned without trailing zero EOF blocks")
    d2 = zlib.decompressobj(16 + zlib.MAX_WBITS)
    data_bytes = d2.decompress(rem) + d2.flush()
    if d2.unused_data:
        fail("APK has unexpected trailing bytes after data.tar.gz")

    with tarfile.open(fileobj=io.BytesIO(ctrl_bytes + b"\x00" * 1024), mode="r:") as ctf:
        names = set(ctf.getnames())
        for req in (".PKGINFO", ".post-install", ".pre-deinstall"):
            if req not in names:
                fail(f"APK control missing {req}")
        info_txt = ctf.extractfile(".PKGINFO").read().decode("utf-8")
        expected_hash = hashlib.sha256(rem).hexdigest()
        if f"datahash = {expected_hash}\n" not in info_txt:
            fail("APK datahash mismatch")
        apk_deps = [
            line.split("=", 1)[1].strip()
            for line in info_txt.splitlines()
            if line.startswith("depend =")
        ]
        if apk_deps != ["libc"]:
            fail(f"APK unexpected depend list: {apk_deps}")

    seen_dirs = set()
    seen_all = set()
    found_files = set()
    found_symlinks = {}
    with tarfile.open(fileobj=io.BytesIO(data_bytes), mode="r:") as dtf:
        for member in dtf.getmembers():
            norm = member.name.rstrip("/")
            if not norm or norm.startswith("/") or ".." in norm.split("/"):
                fail(f"APK unsafe member path: {member.name}")
            if norm in seen_all:
                fail(f"APK duplicate member: {norm}")
            seen_all.add(norm)
            parent = os.path.dirname(norm)
            if parent and parent not in seen_dirs:
                fail(f"APK missing parent dir {parent} before {member.name}")
            if member.isdir():
                seen_dirs.add(norm)
            elif member.isfile():
                body = dtf.extractfile(member).read()
                got = member.pax_headers.get("APK-TOOLS.checksum.SHA1")
                want = hashlib.sha1(body).hexdigest()
                if got != want:
                    fail(f"APK SHA1 PAX mismatch for {member.name}: {got} != {want}")
                found_files.add(norm)
            elif member.issym():
                got = member.pax_headers.get("APK-TOOLS.checksum.SHA1")
                want = hashlib.sha1(member.linkname.encode("utf-8")).hexdigest()
                if got != want:
                    fail(f"APK symlink SHA1 PAX mismatch for {member.name}")
                found_symlinks[norm] = member.linkname
    if not required_files <= found_files:
        fail(f"APK missing payload files: {required_files - found_files}")
    if found_symlinks != required_symlinks:
        fail(f"APK symlinks mismatch: {found_symlinks} != {required_symlinks}")


def main():
    parser = argparse.ArgumentParser(
        prog="package-openwrt",
        description="Build transwarpmon APK"
    )
    parser.add_argument("bin_path", help="Path to transwarpmon binary", type=pathlib.Path)
    parser.add_argument("arch", help="Target architecture", type=str)
    parser.add_argument("out_dir", help="Output directory", type=pathlib.Path)
    args = parser.parse_args()

    dirs, files, symlinks = build_files(args.bin_path, args.arch)
    print(f"Building transwarpmon APK for {args.arch}")
    apk_out = build_apk_package(dirs, files, symlinks, args.out_dir, args.arch)
    verify_apk(apk_out, files, symlinks)
    print(f"Verified APK ({os.path.getsize(apk_out)} B): {apk_out}")


if __name__ == "__main__":
    main()