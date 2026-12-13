#!/bin/sh
#
# Follow the serial consoles of the test VM and the builder VM, for runs in
# progress and later ones.
#
# usage: watch.sh
#
# Run it in a second terminal next to test/run.sh. On macOS,
# "open -a Terminal test/watch.sh" opens it in a new window.

ROOT=$(cd "$(dirname "$0")/.." && pwd)
. "$ROOT/scripts/lib.sh"

mkdir -p "$WORK/test" "$WORK/builder"
cd "$WORK"
exec tail -n 20 -F test/install.log test/boot.log test/boot-degraded.log \
    builder/install.log builder/console.log
