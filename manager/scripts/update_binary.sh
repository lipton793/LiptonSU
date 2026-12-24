#!/bin/sh

TMPDIR=/dev/tmp
rm -rf $TMPDIR
mkdir -p $TMPDIR 2>/dev/null

ARCH="$(getprop ro.product.cpu.abi)"
OUTFD=/proc/self/fd/$2

ui_print() {
  echo -e "ui_print $1\nui_print" >> $OUTFD
}

if [ ! "$ARCH" = "arm64-v8a" ]; then
    ui_print "- Unsupported architecture: $ARCH"
    exit 1
fi

# Prefer the renamed daemon; accept older archives during migration.
DAEMON_ENTRY="lib/$ARCH/liblsud.so"
unzip -o "$3" "$DAEMON_ENTRY" -d "$TMPDIR" >&2 2>/dev/null
if [ ! -f "$TMPDIR/$DAEMON_ENTRY" ]; then
    # Compatibility with older manager ZIPs that still bundle libksud.so.
    DAEMON_ENTRY="lib/$ARCH/libksud.so"
    unzip -o "$3" "$DAEMON_ENTRY" -d "$TMPDIR" >&2 || exit 1
fi
LSUD="$TMPDIR/$DAEMON_ENTRY"
chmod 755 "$LSUD"

# use ksud to install or uninstall
case "$3" in
  *uninstall*|*Uninstall*)
    ui_print "- Uninstalling KernelSU-Next..."
    "$LSUD" uninstall 2>&1 | while read -r line; do
      ui_print "$line"
    done
    ;;
  *)
    ui_print "- Installing KernelSU-Next..."
    "$LSUD" boot-patch --flash 2>&1 | while read -r line; do
      ui_print "$line"
    done
    ;;
esac

true
