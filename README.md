# OmakaseBSD

An opinionated OpenBSD distribution, inspired by
[Omarchy](https://omarchy.org): OpenBSD served finished. Installed in minutes,
encrypted by default, a preconfigured desktop, a thinned base, and a system
built to be a good home for AI coding agents. First target: amd64.

Website: [omakasebsd.org](https://omakasebsd.org) (source in [`web/`](web/)).

## Scope and versions

The whole distribution is the product. The installer is only the first step:

- **0.1, the installer** (in progress): a few questions, then zero-touch;
  encryption, wifi firmware and offline install by default. Details below.
- **Next, the desktop layer**: a preconfigured user interface, packages and
  configs, set up on first boot.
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
  - username and one password, reused as the disk passphrase
  - for a server, an ssh key for the user: pasted, or fetched from GitHub
    by user name. A pasted key is checked for being whole, as pasting
    through a remote console can lose characters
  - for a server, whether to unlock the encryption at boot on the console
    or only `/data` over ssh, and where `/data` goes
  - target disk, only if there is more than one, plus one "this erases the
    disk" confirmation
- **Full disk encryption by default** (softraid CRYPTO), not opt-in. A
  server can instead keep its system unencrypted and encrypt only `/data`,
  see below.
- **Two disks of the same size become an encrypted mirror** (softraid
  RAID 1C) by default: the computer keeps running, and still starts, if one
  of them fails. Installing to just one of them stays a choice.
- **Wifi works out of the box.** Firmware is bundled on the install image,
  loaded in the installer and installed to the target.
- **Offline install.** The sets are on the image, so the install itself never
  needs the network. Wifi credentials are carried into the installed system.
- **Servers without a desktop.** A server gets neither the X Window System
  sets nor the desktop packages, only a few command line tools, and starts
  sshd. With an ssh key, ssh takes no passwords. A fixed network
  configuration makes data center machines without DHCP work.
- **Servers that boot without a console.** An encrypted root disk asks for
  its passphrase in the boot loader, before there is any network, which a
  rented server's console makes painful. A server can therefore keep its
  system unencrypted and encrypt only `/data`: on a disk of its own or on
  most of the one disk. It boots on its own, and `doas unlock-data` over
  ssh unlocks and mounts `/data`. Everything outside `/data` (the system,
  `/home`, `/var`, `/tmp`) is not encrypted, so keep what needs protecting
  on `/data`. The default stays full disk encryption.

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
   to `bioctl -s`), so the front-end only has to always ask for it.
   For the mirror, a small patch adds one question to the unattended
   install: which disk mirrors the encrypted root disk.
3. **Wifi firmware**: firmware files are bundled on the image, copied into the
   ramdisk's `/etc/firmware` before the interface comes up, and installed to
   the target. The installer scans, shows a network picker and writes
   `hostname.if` with `join`.
4. **Sets on the image**, like upstream's `installXX.img`.
5. **Packages on the image**: Hyprland, Crush, Kitty and Firefox (with
   uBlock Origin) with everything they depend on are bundled as package files, and a small patch has the
   installer add them to the new system at the end of the install, without
   a network. Log in on the console and run `start-hyprland`.
6. **Desktop or server**: for a server the front-end deselects the `x*` sets
   and turns on sshd in the response file. The installer picks the desktop
   or the server package list depending on whether the X sets were
   installed, so a plain OpenBSD install from our image without them gets
   the server packages too.
7. **`/data` unlocked over ssh**: for a server that chooses it, the root disk
   is not encrypted. A small patch has the unattended installer create an
   encrypted softraid volume for `/data` at the end of the install, on
   another disk or on a RAID partition that a disklabel template leaves on
   the root disk. It adds `/data` to `fstab` without mounting it at boot,
   and installs `unlock-data`, which attaches and mounts it.

## Build and test

- **Build host**: building is done natively on OmakaseBSD/amd64 machines,
  no longer in VMs on a Mac. The image is put together with the machine's
  own OpenBSD tools, and our ports are built with the OpenBSD ports
  framework. Nothing in the installer is compiled so far:
  we replace the installer scripts inside OpenBSD's own ramdisk kernel.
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

## Later: the desktop layer

The opinionated Omarchy-style part starts with the packages the installer
adds (see above). Configuration files and starting the desktop at login are
still to come.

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

`build/image.sh` produces an install image that asks for a wifi network (if
there is no wired link), a login name, one password and a confirmation, then
installs OpenBSD 8.0 onto an encrypted disk on its own, offline, with the
sets verified against OpenBSD's signature. A QEMU test installs it and boots
the result, with BIOS and UEFI, with and without network. The wifi step has
not been confirmed on real hardware yet. Hyprland, Crush, Kitty and Firefox
are installed, but Hyprland has not been seen drawing a frame on OpenBSD yet,
and it is not configured or started automatically. The timezone is not
done. See [HACKING.md](HACKING.md) for how to build and test.
