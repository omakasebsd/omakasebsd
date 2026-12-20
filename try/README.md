# Try OmakaseBSD image

The factory image of Try OmakaseBSD, the app that runs OmakaseBSD in a VM
on an Apple Silicon Mac (QEMU with hvf). It is OpenBSD/arm64 with the
OmakaseBSD desktop, set up the way the installer sets up a desktop, plus
what the VM needs. The app's side of it is in its repository, in
`docs/factory-image.md`.

Installed OmakaseBSD systems are not affected by anything here: they keep
OpenBSD's kernel and sets. Only this image carries a patched kernel.

## What is in it

- OpenBSD's sets of the release in `upstream.conf`, unchanged, without the
  game set, and OpenBSD's `bsd.rd`.
- The Try kernel as `/bsd`: OpenBSD's GENERIC.MP with the patches in
  `patches/` here, which add `bochsdrm(4)`, a KMS driver for QEMU's
  bochs-display, so that Hyprland has a DRM device. Mesa renders in
  software (llvmpipe, through `kms_swrast`). Its objects are the kernel
  relink kit in `/usr/share/relink/kernel/GENERIC.MP`, in place of
  OpenBSD's (see "OpenBSD's updates").
- The desktop packages of `BUNDLED_PACKAGES_DESKTOP` in `upstream.conf`
  with their dependencies, ours built for arm64, installed and set up by
  the installer's `build/pkg-setup.sh`.
- `wayland/libinput-openbsd` from `ports/` here, our version of OpenBSD's
  port, which passes on the absolute positions of a tablet. The VM's
  pointer is QEMU's usb-tablet, so that the Mac's pointer is not
  captured; with OpenBSD's libinput the pointer would not move in
  Hyprland.
- `setup.sh`, run after the installer's setup: the console on the
  framebuffer (`set tty fb0`), `MESA_LOADER_DRIVER_OVERRIDE=kms_swrast` in
  `/etc/profile`, no root password, the autologin on `ttyC0` (which is
  off in OpenBSD/arm64's `ttys`), and `mount_growfs`, which grows the
  root filesystem when the app gives the VM a larger disk (see the
  comment in it and "Growing the disk") with the image's own growfs,
  `try-growfs`.
- `follow-display`, with `displaywatch.c` and the rc.d script
  `try_display`, which make the desktop follow the size of the app's
  window (see "The display size").
- `kernel-check`, run at every boot, see "OpenBSD's updates".
- The packages the desktop installs the first time a feature is used
  (hyprpicker, hyprsunset, localsend-cli, localsend-gui), not installed,
  in `/usr/local/share/try-packages`; see "First use".
- `display-on.lua`, in the user's `~/.local/state/omarchy/toggles/hypr`,
  whose files Omarchy's Hyprland configuration loads: it turns every
  request to switch the display off (Hyprland's DPMS) into one to switch
  it on. Omarchy's lock screen switches the display off five seconds
  after the last input, which in the app's window is an almost black
  picture that looks like a hung VM until the pointer moves. The Mac puts
  the display to sleep itself. Locking after five idle minutes stays.
- `display-size.lua`, in the same folder: when Hyprland's configuration
  is loaded again (Setup > Keyboard, a theme, `hyprctl reload`), it asks
  for every monitor's current size. The configuration's own rules ask for
  the size the session started with, and the window kept the old size
  until it was resized.
- `firstboot`, run once from `/etc/rc.local`, which applies the answers
  of the app's first-run form; see "The first-run answers".
- `clipboard.c` (`try-clipboard`), `clipboard-start` and
  `clipboard.lua`, the guest's half of the clipboard shared with the Mac,
  over a network interface of its own; see "The shared clipboard".

The disk: GPT, an EFI system partition with OpenBSD's boot loader as
`\EFI\BOOT\BOOTAA64.EFI`, 2G of swap and one filesystem, `/`. The swap
is needed even with memory to spare: without any, the kernel kills a
process with SIGKILL when a page fault cannot get a page at once, and
the VM lost dhcpleased(8) and other daemons while it booted. The network
is configured by DHCP and SLAAC on `vio0` and on `em0`, so either NIC
works. 16G by default (`TRY_DISK_GIB`).

**The image's user is `omakase`, password `omakase`.** The desktop
starts on the console without a login prompt and comes up locked; the
password unlocks it and is the one `doas` asks for. The app asks for a
user, a password and a few settings before a new VM boots for the first
time, and `firstboot` puts them in place of these (see "The first-run
answers"); a VM started without the answers keeps `omakase`, whose
password everybody who has the image knows.

Nothing that has to differ between machines is in the image: ssh host
keys, random seeds and the other keys are made on first boot.

## Separate from the OmakaseBSD build

The Try build is opt-in: it runs only through `build/try-image.sh` and
with `OMAKASE_ARCH` set (`scripts/lib.sh`, `try_build`). Without
`OMAKASE_ARCH`, `scripts/ports.sh` and `build/packages.sh` run the same
commands as they did before this image existed, and nothing in the amd64
build (`scripts/ports.sh`, `build/packages.sh`, `build/image.sh`,
`scripts/src.sh` without `-s try`, `test/`) reads `try/`. The port in
`try/ports/` stays out of the amd64 ports build too, as a dependency
included: there OpenBSD's `libinput-openbsd` is the one Hyprland is built
against and depends on.

## Building

In an OpenBSD/arm64 VM of the release (HACKING.md, "Where to build and
test"), as a user who may use doas:

    export OMAKASE_ARCH=arm64
    scripts/ports.sh build devel/glaze wayland/hyprwayland-scanner \
        wayland/hyprutils wayland/hyprlang wayland/hyprland-protocols \
        wayland/hyprcursor wayland/hyprgraphics wayland/hyprwire \
        wayland/aquamarine wayland/hyprtoolkit wayland/hyprland-guiutils \
        wayland/hyprland wayland/quickshell wayland/omarchy devel/crush \
        www/omakasebsd-firefox net/flare-messenger wayland/libinput-openbsd
    build/packages.sh
    build/try-image.sh

`scripts/ports.sh build` without names builds all ports, the Zcash ones
too, and leaves out `wayland/libinput-openbsd`, which only this image
needs. It is in `try/ports/`, which `scripts/ports.sh` looks in only
with `OMAKASE_ARCH` set. `build/try-image.sh` downloads and verifies the sets and the kernel
source, builds the kernel (again only when the patches change), and
writes `work/out/try/omakasebsd-try80.img` and, with zstd installed,
`omakasebsd-try80.img.zst`, which the app takes:

    make build run FACTORY_IMAGE=/path/to/omakasebsd-try80.img.zst

The part that needs root is `build/mktryimage.sh`.

## The kernel patches

`patches/` is a second patch stack, on `sys/`, kept like the installer's:

    scripts/src.sh -s try init      # work/src-try: OpenBSD's sys/ plus patches/
    cd work/src-try                 # edit, git commit
    scripts/src.sh -s try refresh   # rewrite try/patches/

`build/try-image.sh` applies the committed patches to a fresh copy of the
release's `sys/`, so refresh before building.

A third stack, `growfs-patches/`, on `sbin/growfs/` from `src.tar.gz`,
holds the fixes for the image's growfs (see "Growing the disk"):

    scripts/src.sh -s try-growfs init      # work/src-try-growfs
    scripts/src.sh -s try-growfs refresh   # rewrite try/growfs-patches/ The amd64 kernel
configuration in them has never been built or booted.

## OpenBSD's updates

`syspatch` and the kernel relinking at boot (KARL, `reorder_kernel(8)`)
work on the Try kernel as on OpenBSD's:

- The kernel is built in a directory named `GENERIC.MP`, so its
  `kern.osversion` is OpenBSD's. syspatch takes the objects of a kernel
  erratum for the kernel named there, and reorder_kernel links from
  `/usr/share/relink/kernel/<that name>`.
- The image carries the Try kernel's objects there, with its `Makefile`
  and link script, as the kernel's own `make install` would put them, and
  `/var/db/kernel.SHA256` of `/bsd`. reorder_kernel links a new Try
  kernel at every boot; syspatch puts OpenBSD's objects of an erratum in
  among them and links one with the fix and with `bochsdrm`.
- That only holds while OpenBSD's objects fit ours, so the patches only
  add: `bochsdrm.c`, its line in `files.drm` and the lines in the kernel
  configurations. No file of OpenBSD's is changed and the generated
  headers are the same as GENERIC.MP's (checked with `config` on both);
  only `ioconf.c` and the `Makefile` differ, and errata never carry
  those. The dumb buffers on the render node, which drm(4) refuses, are
  bochsdrm's own business (`bochsdrm_open()`).
- `kernel-check` runs from `/etc/rc.local` at every boot, before
  reorder_kernel. It removes `/usr/share/relink/kernel.tgz`, OpenBSD's
  objects, which come back if the base set is unpacked again and which
  reorder_kernel would unpack over ours. If `/bsd` has no `bochsdrm`, it
  links one from our objects, when they are of the same release, and
  restarts into it once if the running kernel has no display either.

Tried on 8.0 with its 24 kernel errata (001 to 035): `syspatch`
installed them all and relinked, and the VM came up as
`OpenBSD 8.0 (GENERIC.MP) #24` with `bochsdrm0` and the desktop; the
next boots relinked it again.

A new OpenBSD release needs a new image (or a new Try kernel with its
objects): `sysupgrade` brings OpenBSD's kernel and objects of the new
release, and kernel-check does not link the old release's objects into
it.

`omakase-update` (its own package, which Omarchy depends on) runs
syspatch, `fw_update` and `pkg_add -u`, from OmakaseBSD's package repository, which
has arm64 packages under `aarch64`, before OpenBSD's mirror. `PKG_PATH` in `/etc/profile` and
`/etc/doas.conf` names the image's first-use packages, our repository and
OpenBSD's mirror (see "First use"). Images up to the app's 0.1.2 left our
repository out; `omarchy-require-pkg` adds it there.

## First use

The desktop keeps its default packages few: what only one feature needs
is installed the first time that feature is used (`omarchy-require-pkg`
in the omarchy port), with `doas pkg_add`. The image carries those
packages itself, in `/usr/local/share/try-packages`, and `PKG_PATH`
names that directory before the repositories. They are not installed:
first use still shows the install step, and works offline. What they
depend on is installed already; `build/try-image.sh` checks that, and
`TRY_FIRST_USE` there lists them.

pkg_add(1) takes no unsigned package without `-D unsigned`, and our own
packages are not signed until they are published. So `try-image.sh`
signs them with a key made for each image, `omakasebsd-try-80-pkg`:
signify(1) makes it without a passphrase in a private directory outside
`work/`, pkg_sign(1) signs the first-use packages with it, and the secret
key is overwritten and removed right after; it is never in `work/`, in
the image or in anything published. The image gets only the public key,
in `/etc/signify`. Since nobody has the secret key any more, the only
packages that key will ever vouch for are those in that image's
`try-packages` directory; every other package still needs OpenBSD's or
OmakaseBSD's signature.

## The display size

When the app's window changes size, its QEMU writes a new EDID for the
bochs-display, with the window's size as the preferred mode (the app's
patch to QEMU's `hw/display/bochs-display.c`). The guest follows in
three steps, about two to three seconds after the window stops
changing:

1. `bochsdrm(4)` reads the EDID once a second. When it has changed, the
   driver probes the modes again, logs `bochsdrm0: display WxH` and
   sends a hotplug event (a kevent, `EVFILT_DEVICE` with `NOTE_CHANGE`,
   on the DRM device). The device has no interrupt for this.
2. `try-displaywatch` (`displaywatch.c`) waits for that event on the
   render node and prints the connector's new preferred mode, read
   through the primary node, which it opens only for that moment: on
   OpenBSD whoever opens it first becomes the DRM master for as long as
   it keeps it open, and Hyprland could then not set modes.
3. `try-follow-display`, started at boot by `rc.d/try_display` as root,
   has every running Hyprland switch its monitor to that mode
   (`hyprctl eval 'hl.monitor({ output = ..., mode = ... })'`), through
   the socket in `/tmp/run-<uid>/hypr/`.

Hyprland does not follow by itself: on OpenBSD nothing turns the kernel's
event into the udev "change" that aquamarine listens for, and aquamarine
keeps the modes it read when the monitor appeared, so the new size is
set as a mode of Hyprland's own. The bar and the windows are laid out
again; the session goes on. Any size whose frame fits in the VRAM is
accepted; the console keeps the size it started with.

## Growing the disk

The app gives the VM a disk larger than the image (64G by default).
`mount_growfs` grows `/` at the first boot and restarts once. Two
problems of OpenBSD's tools with this are worked around:

- When the cylinder group summary grows (beyond 128 cylinder groups,
  about 25G), growfs(8) moves the used blocks in its way and updates
  every pointer to them. OpenBSD's growfs gets that wrong in four ways
  and damages files; it overwrote 16K of `/bsd`, and the kernel then
  stopped at the next boot. The image has its own growfs,
  `/usr/local/libexec/try-growfs`, built from `sbin/growfs` with the
  fixes in `growfs-patches/`, and `mount_growfs` uses only that one;
  `/sbin/growfs` stays OpenBSD's. As a second line, three placeholder
  files of zeros, `/.growfs-reserve.*`, written right after newfs, hold
  the fragments and blocks after the summary, room for a summary of
  about 13T, so that what growfs moves is zeros and not a file anything
  reads. Do not remove them. (In the image as built, cylinder group 0
  has no free block, so growfs puts the larger summary into the first
  new group instead and moves nothing; the fixes and the placeholders
  matter once group 0 has room.) `upstream-bugs.md` has the report for
  OpenBSD.
- fsck_ffs(8) on the mounted root reloads it, and the reload assumes the
  number of cylinder groups has not changed: after a grow it overwrites
  kernel memory. `mount_growfs` checks the filesystem through a second
  partition over the same sectors instead, so the next boot finds it
  clean (also in `upstream-bugs.md`).

## The first-run answers

Before a new VM boots for the first time, the app asks for a user name,
full name, password, host name, keyboard layout and time zone (the
latter two default to the Mac's). It writes them to a 64K raw disk, the
seed, which its launcher attaches as a second virtio disk only to a VM
it creates in that launch: the first line `OMAKASEBSD-SEED 1`, then
`key=value` lines (`user`, `name`, `password`, `hostname`, `layout`,
`variant`, `timezone`) and `END`, then zeros.

`firstboot` runs from `/etc/rc.local` at the first boot after the root
has grown, before init(8) starts the autologin. It finds the seed by its
first line among the disks other than the root disk, reads it into
memory (not through a here-document, which ksh keeps in `/tmp`) and
overwrites it with zeros at once; the app's copy is a file in its run
directory, which goes when QEMU stops. Then:

- the user `omakase`, its group and home become the new name (`usermod
  -l -m`, `groupmod -n`); its memberships in other groups (`wheel`,
  `_seatd`, `_shutdown`), the autologin in `ttys(5)` and paths
  in its own files follow;
- the full name with `usermod -c`, and the password hashed by
  `encrypt(1)` from its standard input, so it is in no command's
  arguments, with `usermod -p`;
- `/etc/myname`, `/etc/localtime`, and the desktop's keyboard in
  `~/.config/omarchy/keyboard-layouts` (`XKBLAYOUT`, `XKBVARIANT`), which
  Setup > Keyboard changes later;
- the console's keyboard, the wscons table nearest to that layout, with
  `kbd(8)` and in `/etc/kbdtype`. wscons has no Czech or Slovak table:
  their QWERTY variants get `us`, the QWERTZ ones `de`.

An answer that does not pass the same checks as the app's form is left
out and logged by name to syslog, never with its value. The marker
`/var/db/try-firstboot` keeps it from running again. Without a seed it
only writes the marker.

## The shared clipboard

Text copied on the Mac can be pasted in the desktop and the other way
round, up to 1 MiB, UTF-8 text only. The app can turn it off.

The VM has a second network interface for it alone, a QEMU user network
`10.254.254.0/24` with `restrict=on`, which reaches neither the Mac nor
the outside. QEMU hands a connection to `10.254.254.100` port 7277 to a
socket of the app (a `guestfwd`). `setup.sh` gives the interface, found
by its address `52:54:00:0c:1b:0a`, a fixed address in
`/etc/hostname.52:54:00:0c:1b:0a`, which netstart(8) prefers over
`hostname.vio0`: no DHCP and no route beyond that network. pf lets only
the desktop's user, by user ID, connect to the app, and nothing else on
that network.

OpenBSD has no virtio console on arm64 (`viocon(4)` is not in its
GENERIC), and QEMU's USB serial adapter, tried first, passed input from
the Mac at a few kilobytes a second.

`try-clipboard` runs in the desktop session (Hyprland starts
`clipboard-start` through `clipboard.lua` in the toggles folder). It
connects to the app, watches the clipboard with `wl-paste --watch` and
sets it with `wl-copy`. Each message is `OCB1`, a type byte, a 32-bit
big-endian length and the text: `T` for text, `H` for a hello, which
either side sends when it connects and which the app answers with the
Mac's text if it was copied since sharing started. Neither side sends
back what it was just given. What was on either clipboard before
sharing started stays there until it changes, and the app keeps text
that password managers mark as concealed or transient on the Mac.

## Known gaps

- `sysupgrade` to a new release replaces the Try kernel with OpenBSD's,
  which has no display driver for the VM (see "OpenBSD's updates"). The
  previous kernel is not kept as `/obsd`, and the app gives no way to
  the boot prompt to pick another kernel.
- vio(4) under a long inbound stream (2000 MB over ssh from the host)
  stopped with "vio0: device needs reset", QEMU logging that the guest
  moved the used index backwards, and the network was gone until a
  restart. Parallel downloads of about 100 MB each were fine. The same
  stream over e1000e (em0) finished without errors, so e1000e is the
  safer NIC for the VM.
- After a change of the window size, a reload of Hyprland's
  configuration takes the monitor back to the size Hyprland started
  with, until the next change: its own list of modes is the old one.
- `try-displaywatch` opens the primary DRM node for a moment after each
  change of the window size. A Hyprland that starts in that moment does
  not become the DRM master and fails; start-hyprland then starts it
  again.
- Software rendering: moving a window at 1920x1200 takes about two of
  the VM's CPUs and stays at 60 frames per second; at 2560x1600 it drops
  to about 43.
