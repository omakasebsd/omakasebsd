#!/bin/sh
# The screen the desktop fades to on Reboot and Shut Down: OmakaseBSD's fugu
# (U+E900 of artwork/font/omakasebsd.ttf) on black, at the size and place of
# the logo in Omarchy's default/plymouth/shutdown.png, a 3840x2160 frame the
# shell scales to the display. Needs ImageMagick. Writes the omarchy port's
# files/omakasebsd-shutdown.png.
set -eu
cd "$(dirname "$0")/../.."
magick -size 3840x2160 xc:black \
    -font artwork/font/omakasebsd.ttf -pointsize 192 -fill '#e6e6e6' \
    -gravity center -annotate +0+0 "$(printf '\356\244\200')" \
    -depth 8 -strip -define png:compression-level=9 \
    ports/wayland/omarchy/files/omakasebsd-shutdown.png
