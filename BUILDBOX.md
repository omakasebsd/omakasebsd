# Setting up a Hetzner AX42 as build box

How to turn a Hetzner AX42 dedicated server into the machine that builds
OmakaseBSD and runs its QEMU tests (see "Where to build and test" in
`HACKING.md`). **This has not been done yet.** It is written from Hetzner's
documentation and general OpenBSD practice, not from a finished setup. Fix
this file as you go.

The AX42 has an 8-core Ryzen 7 PRO 8700GE, 64 GB of RAM and two 512 GB NVMe
disks. That is enough for building our ports and for three or four test VMs
at once (each takes 2 cores and 2 GB).

## Decisions up front

- **Stock OpenBSD, not our own image.** The build scripts only require the
  release and architecture in `upstream.conf` (`need_native` in
  `scripts/lib.sh`), so stock OpenBSD 8.0/amd64 is enough. Our installer
  can now set up Hetzner's fixed network and install the user's ssh key
  (answer "server"), but it still doesn't fit a build box:
  - It always encrypts the root disk. Every boot then needs the passphrase
    on the KVM console. The layout below, with the system unencrypted and
    the work on an encrypted disk unlocked over ssh, is not one of its
    choices.
  - A server install leaves out the X Window System sets, which building
    our ports needs. A desktop install has them, but also the whole
    desktop.
  - It suggests mirroring two disks of the same size, which the AX42 has.
    Installing to one of them stays a choice.

  For a plain server that may ask for its passphrase on the console, the
  OmakaseBSD installer works on an AX42; see "Encrypting the system disk"
  at the end for what that means at Hetzner.
- **One disk for the system, one encrypted disk for the work.** Install
  the system to the first NVMe disk, unencrypted. The second one becomes a
  softraid CRYPTO volume mounted on `/build`. It holds the checkout,
  `work/` (which `OMAKASE_WORK` points the scripts at) and the GitHub key.
  If one disk fails, the system or the work is lost, not both.
- **Unlocked over ssh, after boot.** OpenBSD can only ask for the
  passphrase of an encrypted root disk in the boot loader, before there is
  any network. On a rented server, that means requesting the KVM console for
  every reboot. With the system disk unencrypted, the server boots on its
  own, and you unlock `/build` over ssh (step 9). Swap is encrypted by
  OpenBSD anyway.
- **What that protects.** Disks that Hetzner swaps out or recycles give
  away nothing of the work. The system disk holds only the base system, the
  packages, configuration and public keys. Someone with access to the
  running server is not stopped by this, and an attacker who can change the
  unencrypted system could capture the passphrase at the next unlock. If
  that matters, encrypt the system disk instead (see "Encrypting the system
  disk" at the end). The package signing key does not belong on the box
  either way (see "Package repository" in `HACKING.md`).

## 1. Before ordering

- Pick a location and order the AX42 with no operating system, or with any
  Linux; it gets replaced.
- Check which network card the server has and that OpenBSD 8.0 has a driver
  for it. Hetzner's pages don't say. Once you have the server, boot the
  rescue system (step 2) and run `lspci -nn | grep -i ether` and
  `ethtool -i eth0`. Linux driver to OpenBSD driver: `igb`/`e1000e` → `em`,
  `igc` → `igc`, `ixgbe` → `ix`, `r8169` → `re` or `rge` (check the chip
  against the `re(4)` and `rge(4)` man pages). Without a supported card,
  ask Hetzner for a different one before going on.
- Note from Robot: the IPv4 address, netmask and gateway, and the IPv6
  subnet. The IPv6 gateway at Hetzner is `fe80::1`.

## 2. Find out how the server boots

Activate the rescue system in Robot (server → Rescue, Linux; it lasts for
one boot), reset the server and ssh in as root. Then:

    ls /sys/firmware/efi >/dev/null 2>&1 && echo UEFI || echo BIOS
    lspci -nn | grep -i ether
    ethtool -i eth0
    lsblk

Write down the boot mode, the network driver and the names of the two NVMe
disks. OpenBSD calls them `sd0` and `sd1`.

## 3. Install OpenBSD 8.0

There are two ways. The first is more reliable; the second needs no help
from Hetzner.

### a. KVM console with a USB stick (recommended)

1. In Robot: server → Support → "Remote console / KVM". In the request,
   ask the technicians to write `install80.img` to a USB stick with `dd`
   and attach it. Link them the image on an OpenBSD mirror,
   e.g. `https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/install80.img`. It is
   a disk image, not an ISO, so it must be written as is. Hetzner does this
   for free, and the console is free for 3 hours.
2. Verify that the image they will write is genuine: download it yourself
   and check it with `signify -C` against `SHA256.sig` from the same
   directory, using `/etc/signify/openbsd-80-base.pub`.
3. When the console is there, boot from the stick and choose `(I)nstall`.
   Answers that matter here:
   - Hostname: e.g. `build`.
   - Network interface: the card from step 2. IPv4: the address and
     netmask from Robot, not `autoconf`. IPv6: the address from your subnet
     (e.g. `<subnet>::2`) with prefix length 64. Default IPv4 route: the
     gateway from Robot. Leave the IPv6 route empty; step 4 sets it.
   - Start sshd: yes. Root login over ssh: no.
   - Set up a user: `build`. It becomes a member of `wheel`.
   - X Window System: no; it is not needed.
   - Root disk: `sd0`, whole disk (GPT if the server boots with UEFI, MBR
     otherwise), no encryption (the second disk is encrypted in step 6;
     see "Encrypting the system disk" for the alternative), auto layout.
   - Sets: from the stick (`disk`), all of them. Some ports need the X sets
     to build, so keep them, even if X never runs.
4. Reboot and remove the stick (the technicians do that, or ask them in
   the request).

### b. From the rescue system, in QEMU

The rescue system can run the OpenBSD installer in QEMU on the real disk.
Hetzner's FreeBSD tutorial does the same. The installed system then boots
on the hardware, where the network card has a different name than in QEMU,
so configure it for the real card before rebooting:

    apt-get update && apt-get install -y qemu-system-x86 ovmf
    curl -O https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/install80.img
    # Add, for a server that boots with UEFI:
    #   -bios /usr/share/ovmf/OVMF.fd
    qemu-system-x86_64 -enable-kvm -m 4096 -smp 4 -nographic \
        -drive file=/dev/nvme0n1,format=raw,if=virtio \
        -drive file=install80.img,format=raw,if=virtio \
        -nic user,model=virtio

At `boot>`, type `set tty com0` and `boot` for the serial console. Install
as in 3a, but give the network question `vio0` with `autoconf`. Before
rebooting, choose `(S)hell` at the end, and write the real configuration
into the new system:

    vi /mnt/etc/hostname.em0 /mnt/etc/mygate   # the real card, see 4
    rm -f /mnt/etc/hostname.vio0

Then `halt`, stop QEMU, deactivate the rescue system in Robot and reboot
the server. If it doesn't come up, a KVM console is still the way in. This
way has not been tried with OpenBSD.

## 4. Network

With `em0` as the card, the addresses from the documentation range as
placeholders, and the netmask and gateway from Robot, `/etc/hostname.em0`:

    inet 203.0.113.10 255.255.255.192
    inet6 2001:db8:1234:5678::2 64
    !route -qn add -inet6 default fe80::1%em0

and `/etc/mygate`:

    203.0.113.1

`sh /etc/netstart em0` applies it without a reboot. Test with
`ping -c 3 1.1.1.1` and `ping6 -c 3 2606:4700:4700::1111`.

## 5. Base system

As root, on the console or with `su -` over ssh:

    syspatch
    pkg_add git curl expect python%3 qemu

Make sure `/etc/installurl` names a mirror, e.g. `https://cdn.openbsd.org/pub/OpenBSD`.

ssh with keys only: put your public key into `~build/.ssh/authorized_keys`,
then set in `/etc/ssh/sshd_config`:

    PermitRootLogin no
    PasswordAuthentication no
    KbdInteractiveAuthentication no

and run `rcctl restart sshd`. Test a new login before closing the old one.

doas for the build user without a password. The scripts call `doas` in
the middle of builds that run for hours, and nobody is there to type the
password:

    echo 'permit nopass build' > /etc/doas.conf

The default pf rules let everything in. To allow only ssh in, put this
in `/etc/pf.conf`:

    set skip on lo
    block return
    pass out
    pass in proto tcp to port ssh
    pass inet6 proto icmp6
    pass inet proto icmp icmp-type { echoreq unreach }

and run `pfctl -f /etc/pf.conf`.

## 6. The encrypted second disk

As root. Make the second NVMe disk one `RAID` partition and create a
CRYPTO volume on it. `bioctl` asks for the passphrase twice and prints the
name of the new volume, e.g. `sd2`. Use a passphrase from a password
manager; it is typed or pasted at every unlock.

    fdisk -iy sd1
    echo 'RAID *' | disklabel -w -A -T- sd1
    bioctl -c C -l /dev/sd1a softraid0

On the volume (here `sd2`), one filesystem, mounted `wxallowed` because
some ports build tools that need W^X exceptions:

    dd if=/dev/zero of=/dev/rsd2c bs=1m count=1
    fdisk -iy sd2
    echo '/build 1G-* 100%' | disklabel -w -A -T- sd2
    newfs sd2a
    mkdir /build

It goes into `/etc/fstab` by its DUID, which stays the same whatever `sd`
number the volume gets. Use `noauto` and fsck pass 0, so that the boot does
not stop for a volume that is not unlocked yet:

    echo "$(disklabel sd2 | sed -n 's/^duid: //p').a /build ffs rw,wxallowed,nodev,nosuid,noauto 0 0" >> /etc/fstab
    mount /build
    chown build:build /build

The unlock script, `/usr/local/sbin/unlock-build`:

    #!/bin/sh
    # Unlock the encrypted second disk and mount it on /build.
    set -e
    mount | grep -q ' on /build ' && { echo "/build is mounted"; exit 0; }
    bioctl -c C -l /dev/sd1a softraid0
    fsck -p /build
    mount /build

and `chmod 755 /usr/local/sbin/unlock-build`. `bioctl` asks for the
passphrase. The check of the filesystem matters after a crash or a hard
reset, when `/build` was not unmounted cleanly.

## 7. The checkout

As `build`, everything on `/build`. The GitHub key too, so that it is only
readable while the disk is unlocked:

    mkdir -m 700 /build/keys
    ssh-keygen -t ed25519 -f /build/keys/github -N ''
    cat >> ~/.ssh/config <<'EOF'
    Host github.com
        IdentityFile /build/keys/github
    EOF
    cat /build/keys/github.pub     # add as deploy key of the repository

    cd /build
    git clone git@github.com:omakasebsd/omakasebsd.git
    echo 'export OMAKASE_WORK=/build/work' >> ~/.profile
    . ~/.profile

A deploy key with write access lets the box push branches. Without it, it
can only fetch, which is enough for building and testing.

## 8. First run

In `tmux`, since everything runs for a long time:

    scripts/fetch.sh src.tar.gz amd64/install80.img
    scripts/ports.sh build
    build/packages.sh
    build/image.sh
    test/run.sh upstream
    test/run.sh
    test/run.sh server

Follow the test consoles with `test/watch.sh` in a second tmux window.
`scripts/ports.sh`, `build/packages.sh` and `build/image.sh` have not run
natively before (see `HACKING.md`), so expect fixes on the first run.

## 9. After a reboot

The server comes up with ssh, but without `/build`. Log in as `build`
and run:

    doas unlock-build

To lock it again without a reboot, e.g. before handing the server back:
stop what uses `/build`, then `doas umount /build` and
`doas bioctl -d sd2` (the volume's name, see `bioctl softraid0`).

## Encrypting the system disk

To have nothing unencrypted on the server, answer the installer's
encryption question in step 3 with a passphrase. The root disk becomes a
CRYPTO volume, and the boot loader asks for the passphrase before
anything else runs. There is no way to type it in over the network: every
reboot, also the one after `syspatch` installs a kernel patch, needs the
KVM console (request it in Robot; 3 hours are free each time, and
consoles are limited per data center). If the console isn't available,
the server stays locked until it is. The second disk still needs its own
unlock as in step 9, unless you keep everything on the system disk
instead.
