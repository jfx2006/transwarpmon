#!/bin/sh

[ -n "${IPKG_INSTROOT:-}" ] && exit 0

if [ -x /etc/init.d/transwarpmon ]; then
  /etc/init.d/transwarpmon stop 2>/dev/null || true
  /etc/init.d/transwarpmon disable 2>/dev/null || true
fi
exit 0