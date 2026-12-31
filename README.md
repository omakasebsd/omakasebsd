# OmakaseBSD

<img src="web/logo-static.png" alt="OmakaseBSD pixel pufferfish" width="180" height="180">

An opinionated OpenBSD distribution, inspired by
[Omarchy](https://omarchy.org): OpenBSD served finished. Installed in minutes,
encrypted by default, a preconfigured desktop, a thinned base, and a system
built to be a good home for AI coding agents. First target: amd64.

Website: [omakasebsd.org](https://omakasebsd.org) (source in [`web/`](web/)).

[Installing an OmakaseBSD server on DigitalOcean](DIGITALOCEAN.md)

## Scope and versions

The whole distribution is the product. The installer is only the first step:

- **0.1, the installer** (in progress): a few questions, then zero-touch;
  encryption, wifi firmware and offline install by default. Details below.
- **Now, the desktop layer** (in progress): a preconfigured user interface,
  packages and configs, set up by the installer.
- **Then, agents and thinning**: first-class support for AI coding harnesses,
  built on OpenBSD's `pledge(2)`/`unveil(2)` tradition of telling programs no,
  and a thinner, secure-by-default base with fewer services to keep secure.

## On AI

OmakaseBSD is built with heavy AI assistance, in the open. OpenBSD does not
accept AI-generated code, and we respect that: our work stays in a thin patch
stack on top of their release, and nothing is sent upstream.

## The idea

OpenBSD's installer is solid but asks many questions, cannot bring up wifi on
a machine that has no other network (the firmware is not on the install
media), and treats disk encryption as an opt-in. OmakaseBSD makes the choices
for you:

- **A few questions up front, then zero-touch.** Wifi and encryption both
  need a secret, so the installer cannot be literally question-free. It asks:
  - keyboard layout
  - desktop or server; server is the suggestion on a serial console or
    without a graphics driver the desktop can run on
  - wifi network and password (skipped if ethernet has link)
  - a fixed address, gateway and DNS servers, if ethernet gets no address
    by DHCP; a server is offered this even with DHCP
  - username and password, a separate root password, and a separate
    passphrase for the encrypted disk or `/data`
  - for a server, an ssh key for the user: pasted, or fetched from GitHub
    by user name. A pasted key is checked for being whole, as pasting
    through a remote console can lose characters; a fetched key shows its
    SHA256 fingerprint to compare with `ssh-keygen -lf` before accepting it
  - for a server, its hostname
  - for a server, unless it has two disks of the same size, whether to
    unlock the encryption at boot on the console or only `/data` over ssh,
    and where `/data` goes
  - target disk, only if there is more than one, plus one "this erases the
    disk" confirmation
- **Full disk encryption by default** (softraid CRYPTO), not opt-in. A
  server can instead keep its system unencrypted and encrypt only `/data`,
  see below.
- **Two disks of the same size become a mirror**: the computer keeps
  running, and still starts, if one of them fails. On a desktop it is an
  encrypted mirror (softraid RAID 1C) by default, and installing to just one
  of the disks stays a choice. A server is always mirrored so that it boots
  without a console, see below.
- **Wifi works out of the box.** Firmware is bundled on the install image,
  loaded in the installer and installed to the target.
- **Offline install.** The sets are on the image, so the install itself never
  needs the network. Wifi credentials are carried into the installed system.
  With a network, wired or wifi, the install also fetches firmware updates
  and installs the release's binary patches.
- **A desktop needs a disk of at least 32 GB.** OpenBSD's automatic
  layout gives `/usr/local` a share of the disk, and the bundled desktop
  packages take 2.9G there, Firefox alone about 700M. On a smaller disk
  some of them do not fit and are not installed.
- **Servers without a desktop.** A server gets `xbase` for libraries used
  by command line tools, but no X server or desktop packages. It starts
  sshd. With an ssh key, ssh takes no passwords. A fixed network
  configuration makes data center machines without DHCP work.
- **Servers that boot without a console.** An encrypted root disk asks for
  its passphrase in the boot loader, before there is any network, which a
  rented server's console makes painful. A server can therefore keep its
  system unencrypted and encrypt only `/data`. With two disks of the same
  size this is the only layout: the system on an unencrypted mirror
  (softraid RAID 1) over a part of both disks, `/data` on an encrypted
  mirror (RAID 1C) over the rest. Otherwise `/data` goes on a disk of its
  own or on most of the one disk, and the default stays full disk
  encryption. The server boots on its own, and `doas unlock-data` over ssh
  unlocks and mounts `/data`, from a mirror also with one disk missing.
  Everything outside `/data` (the system, `/home`, `/var`, `/tmp`) is not
  encrypted, so keep what needs protecting on `/data`.

## Approach: a thin fork

We fork the source, but only diverge in the installer, and keep shipping
OpenBSD's base sets unmodified for now.

- **Pinned upstream.** Each OmakaseBSD release is based on one OpenBSD release
  (currently 8.0). Our changes are a small patch stack on top of the release
  source, so moving to the next release is a rebase of that stack.
- **Changes confined to the installer.** We touch `distrib/miniroot/`
  (`install.sub`, `dot.profile`, and our front-end `omakase.sh`) and
  `distrib/amd64/` (ramdisk contents, image layout), nothing else.
- **Upstream sets, unmodified.** `base`, `comp`, `x*` and friends are
  OpenBSD's own. That keeps `pkg_add`, `syspatch` and upstream packages
  working. We touch the kernel or userland only once there is a concrete
  reason, because from then on we own security patches and package builds.
- **Reuse autoinstall.** A small front-end script asks the questions, writes
  an `autoinstall(8)` response file and hands off to the existing unattended
  install path, instead of rewriting the install logic.

## Installer changes

1. **Front-end**: asks the questions above, generates `/auto_install.conf`,
   starts the unattended install.
2. **Encryption on by default**: the 8.0 installer already supports a
   passphrase-encrypted root disk in unattended mode (it feeds the passphrase
   to `bioctl -s`). This remains the default for desktops.
   For the mirror, a small patch adds one question to the unattended
   install: which disk mirrors the encrypted root disk.
   When booted via UEFI, the standard installer also offers
   [YubiKey-only unlock](YUBIKEY-UNLOCK.md) with no disk password fallback.
   It requires two YubiKeys at
   installation; either key with its PIN and a touch unlocks the root.
3. **Wifi firmware**: firmware files are bundled on the image, copied into the
   ramdisk's `/etc/firmware` before the interface comes up, and installed to
   the target. The installer scans, shows a network picker and writes
   `hostname.if` with `join`. Once connected and given an address by DHCP,
   the adapter stays up and the install uses it, as it does a wired link;
   its firmware filesystem stays mounted for that. CPU microcode and
   graphics firmware are bundled too and installed to the target, so an
   install without a network still has them.
4. **Sets on the image**, like upstream's `installXX.img`. The front-end
   leaves out the `game` set.
5. **Packages on the image**: Hyprland, Crush, Kitty, Firefox (with
   uBlock Origin) and Flare (a Signal client) with everything they depend
   on are bundled as package files, and a small patch has the
   installer add them to the new system at the end of the install, without
   a network. Log in on the console and run `start-hyprland`.
6. **Desktop or server**: for a server the front-end deselects `xshare`,
   `xfont` and `xserv` and turns on sshd in the response file. The installer
   picks the desktop packages if Xorg is installed and the server packages
   otherwise.
7. **`/data` unlocked over ssh**: for a server that chooses it, the root disk
   is not encrypted. A small patch has the unattended installer create an
   encrypted softraid volume for `/data` at the end of the install, on
   another disk or on a RAID partition that a disklabel template leaves on
   the root disk. It adds `/data` to `fstab` without mounting it at boot,
   and installs `unlock-data`, which attaches and mounts it. For a server
   with two disks of the same size, another question has the installer
   mirror the unencrypted system over partition `a` of both disks, and
   `/data` goes on a RAID 1C over their second RAID partition.

## Build and test

- **Build host**: building is done natively on OmakaseBSD/amd64 machines,
  no longer in VMs on a Mac. The image is put together with the machine's
  own OpenBSD tools, and our ports are built with the OpenBSD ports
  framework. The build compiles the installer kernel with `fido(4)`,
  the enrollment helper and the EFI loaders. The installed kernel and
  sets are OpenBSD's unchanged binaries.
- **Testing**: scripted QEMU installs over the serial console for regression
  tests, run on OmakaseBSD machines as well. Wifi cannot be tested in a VM
  and needs real hardware.
- **Signing**: the image and the site set are to be signed with our own
  `signify(1)` keys (not done yet).

## Replacing a failed disk of a mirror

The installer does not help here; this is plain softraid. `bioctl softraid0`
shows the volume as `Degraded`. Partition the new disk like the old one (a
`RAID` partition spanning the OpenBSD area), rebuild onto it and, when the
rebuild is done, make it bootable. With `sd1` as the new disk and `sd2` as
the volume:

    fdisk -iy sd1                 # on a UEFI machine: fdisk -gy -b 532480 sd1
    echo 'RAID *' | disklabel -w -A -T- sd1
    bioctl -R /dev/sd1a sd2
    installboot sd2

This has not been tested to the end. The two partitioning commands ran in a
VM; `bioctl -R` there refused the bare name `sd1a` ("target not specified"),
hence the device path, and the rebuild itself and `installboot` after it
have not been run yet.

A server's mirror has two volumes on the two disks: the system (RAID 1) on
partition `a`, and `/data` (RAID 1C) on the second RAID partition, `b`.
Partition the new disk as the installer did, unlock `/data` and rebuild
both volumes. With `sd1` as the new disk, `sd2` as the system volume and
`sd3` as `/data` (`bioctl softraid0` names them):

    fdisk -iy sd1                 # on a UEFI machine: fdisk -gy -b 532480 sd1
    print 'RAID 12G-128G 25%\nRAID 4G-* 75%' | disklabel -w -A -T- sd1
    unlock-data
    bioctl -R /dev/sd1a sd2
    bioctl -R /dev/sd1b sd3
    installboot sd2

`unlock-data` finds the disks of `/data` by their DUIDs, which the
installer wrote into it. Replace the old disk's DUID in
`/usr/local/sbin/unlock-data` with the new one's (`disklabel sd1 | grep
duid`), or it keeps unlocking `/data` without the new disk. None of this
has been run yet.

## The desktop layer

The opinionated Omarchy-style part is our ports of Hyprland and Omarchy and
the packages the installer adds (see above), with the desktop started on the
first console. Filling in the rest of the Omarchy UI and a good set of
default software is the current work.

## Milestones

1. An image that boots in QEMU, asks only for a passphrase and produces an
   encrypted, bootable system.
2. Wifi with bundled firmware, on real hardware.
3. The front-end with the full question set.
4. The desktop layer.

## Website

`web/` is a static site (HTML, CSS, a little JavaScript, self-hosted font; no
build step, no third-party requests). Open `web/index.html` directly or serve
the folder with any static server.

On every push to `main` that touches `web/`, the "Publish website" workflow
(`.github/workflows/pages.yml`) mirrors `web/` into the public
`omakasebsd/omakasebsd.github.io` repository, which GitHub Pages serves at
omakasebsd.org. The domain file (`CNAME`) lives only in the Pages
repository; the workflow never touches it. It needs the `PAGES_DEPLOY_KEY` secret: an SSH
deploy key with write access on the Pages repository.

Design context lives in `PRODUCT.md`, `DESIGN.md` and `.impeccable/`.

## Status

The installer works, wifi included, on real hardware. `build/image.sh`
produces an install image that asks a few questions, desktop or server among
them, and installs OpenBSD 8.0 on its own, offline, with the sets verified
against OpenBSD's signature. A desktop is installed onto an encrypted disk.
QEMU tests install the image and boot the result.

The desktop works on amd64, tested on a laptop with Intel graphics: it starts
on the first console with the screen locked, and Hyprland and the Omarchy
shell bring up the bar, menu, launcher and themed terminals. The image also
installs Firefox, Flare, Kitty and Crush. Parts of Omarchy do not work yet,
such as the network and Bluetooth panels; [ports/README.md](ports/README.md)
lists them. The server flavour has been run in QEMU and on a
[DigitalOcean droplet](DIGITALOCEAN.md).

Try OmakaseBSD, an image for running OmakaseBSD in a VM on an Apple
Silicon Mac, is built from `build/try-image.sh` ([try/README.md](try/README.md)):
OpenBSD/arm64 with the desktop set up and a kernel with a display driver
for QEMU. Its user is fixed, `omakase` with the password `omakase`.

Install images for amd64 are on the [releases page](https://github.com/omakasebsd/omakasebsd/releases). They are not signed with our own key yet. The
installer sets the timezone to UTC without asking. See [HACKING.md](HACKING.md)
for how to build and test.
