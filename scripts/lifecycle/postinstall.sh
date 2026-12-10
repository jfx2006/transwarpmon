#!/bin/sh

[ -n "${IPKG_INSTROOT:-}" ] && exit 0

cleanup() {
    # This is where you remove files that were not needed on this platform / system
    true
}

cleanInstall() {
    printf "\033[32m Post Install of an clean install\033[0m\n"
    if grep -q "@@INTERFACE@@" /etc/config/transwarpmon; then
      # https://unix.stackexchange.com/a/461799
      # Get name of first wireless device
      for dev in /sys/class/net/*; do
          if [ -e "$dev"/phy80211 ]; then
              iwdev=${dev##*/};
              break;
          fi
      done
      # So there is a sensible default in the config
      if [ -n "$iwdev" ]; then
        sed -i -e "s/@@INTERFACE@@/${iwdev}/" /etc/config/transwarpmon
      fi
    fi
}

cleanInstall

cleanup
