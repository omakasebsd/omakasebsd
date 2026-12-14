# Setting up a Hetzner AX42 as build box

How to turn a Hetzner AX42 dedicated server into the machine that builds
OmakaseBSD and runs its QEMU tests (see "Where to build and test" in
`HACKING.md`), installed with the OmakaseBSD installer. **This has not been
done yet.** It is written from Hetzner's documentation, our installer's
code and general OpenBSD practice, not from a finished setup. Fix this file
as you go.

The AX42 has an 8-core Ryzen 7 PRO 8700GE, 64 GB of RAM and two 512 GB NVMe
disks. That is enough for building our ports and for three or four test VMs
at once (each takes 2 cores and 2 GB).

## Decisions up front

- **The OmakaseBSD installer, as a server.** It sets up Hetzner's fixed
  network, installs your ssh key (from GitHub, by user name), turns on sshd
  and turns off password logins over ssh. The build scripts only require the
  release and architecture in `upstream.conf` (`need_native` in
  `scripts/lib.sh`), which an OmakaseBSD install is.
- **Mirrored: the system unencrypted, `/data` encrypted and unlocked over
  ssh.** An encrypted root disk asks for its passphrase in the boot loader,
  before there is any network, so every reboot would need Hetzner's KVM
  console. With its two NVMe disks of the same size, the installer
  therefore sets up the server, without asking, as two mirrors over both
  disks: the system on an unencrypted softraid RAID 1 over a quarter of
  each disk, about 120G, and `/data` on an encrypted RAID 1C over the
  rest, about 360G. The server boots on its own; `doas unlock-data` over
  ssh unlocks and mounts `/data`. The KVM console is only needed once, for
  the install.
- **What that protects.** The checkout, `work/` and the GitHub key are on
  `/data`. Disks that Hetzner swaps out or recycles give away nothing of
  them. The system mirror holds the base system, packages, configuration and
  public keys; `/home`, `/var` and `/tmp` are on it too, so keep nothing
  that needs protecting there. Swap is encrypted by OpenBSD anyway.
  Someone with access to the running server is not stopped by this, and an
  attacker who can change the unencrypted system could capture the
  passphrase at the next unlock. The package signing key is on the box,
  protected by its passphrase: packages are signed only here (see "Package
  repository" in `HACKING.md`).
- **A disk can fail.** Either disk boots the system and holds all of
  `/data`, so the server keeps running, and comes back after a reboot,
  with one disk. Hetzner replaces a failed disk on request; then rebuild
  both mirrors onto it ("Replacing a failed disk of a mirror" in
  `README.md`).
- **The X sets are added after the install.** A server install leaves out
  the X Window System sets, but building our ports needs them (step 6).
- **An image is needed first.** The server questions are in images built
  from `main` since they were added. No such image is published yet, and
  building one needs an OpenBSD 8.0 machine. See step 3.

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
- Note from Robot: the IPv4 address with its prefix length (from the
  netmask, e.g. 255.255.255.192 is /26) and gateway, the IPv6 subnet, and
  the DNS resolvers Hetzner lists, if any. The IPv6 gateway at Hetzner is
  `fe80::1`.

## 2. Find out how the server boots

Activate the rescue system in Robot (server → Rescue, Linux; it lasts for
one boot), reset the server and ssh in as root. Then:

    ls /sys/firmware/efi >/dev/null 2>&1 && echo UEFI || echo BIOS
    lspci -nn | grep -i ether
    ethtool -i eth0
    lsblk

Write down the network driver and check that there are two NVMe disks of
the same size; only then does the installer mirror them.
OpenBSD calls them `sd0` and `sd1`. The installer picks GPT or MBR by the
boot mode itself.

## 3. The install image

You need `omakasebsd80.img` built from `main` with the server mirror, up
to `patches/0013` (the server's hostname), on a URL that Hetzner's
technicians can download from, e.g. a GitHub release of the repository.

- If such an image has been published, use it, and check its checksum
  against the one published with it. Our images are not signed yet.
- If not, build one on an OpenBSD 8.0/amd64 machine with the commands in
  step 8 (`scripts/ports.sh build`, `build/packages.sh`, `build/image.sh`)
  and publish it. Without another OpenBSD machine, set the AX42 up with
  stock OpenBSD first, build the image there, then install it again as
  described here; see "Appendix: bootstrap with stock OpenBSD".

## 4. Install

1. In Robot: server → Support → "Remote console / KVM". In the request,
   ask the technicians to write `omakasebsd80.img` to a USB stick with
   `dd` and attach it, and give them its URL. It is a disk image, not an
   ISO, so it must be written as is. Hetzner does this for free, and the
   console is free for 3 hours.
2. When the console is there, boot from the stick. At the prompt, press
   Return for the OmakaseBSD install. The answers:
   - Keyboard layout: the layout of the keyboard you type on in the
     browser.
   - Desktop or server: `server`. The installer suggests a desktop, as the
     8700GE has graphics that the desktop could run on.
   - Hostname: e.g. `build`, or with its domain, `build.example.org`.
   - IPv4 address: the address from Robot with its prefix length, e.g.
     `203.0.113.10/26`, even if it suggests `autoconf`: only a fixed
     configuration asks for IPv6 too. Gateway: the one from Robot.
   - IPv6 address: from your subnet, e.g. `2001:db8:1234:5678::2/64`.
     Gateway: `fe80::1` (the installer adds the interface).
   - DNS servers: Hetzner's from Robot, or public ones.
   - If it says the gateway does not answer, check the address and
     gateway once more; if they are right, answer `yes`.
   - Login name: `build`.
   - ssh key: paste your public key, or give your GitHub user name and
     pick the key to log in with.
   - The installer says that it mirrors the two disks, with `/data`
     unlocked over ssh; it asks nothing about unlocking or disks.
   - Password: one password for `/data`, for `build` and for root. Store
     it in a password manager.
   - Confirm erasing `sd0` and `sd1`.
3. The install runs on its own and reboots. The server comes up without
   asking for anything. Ask the technicians to remove the stick, or it may
   boot from it next time, and let the console go.

## 5. First login

Over ssh, as `build`:

    doas unlock-data                      # asks for the password
    doas bioctl softraid0                 # a RAID1 (/) and a RAID1C (/data), Online
    df -h /data
    doas sshd -T | grep -i passwordauth   # passwordauthentication no
    cat /etc/installurl                   # a mirror, e.g. https://cdn.openbsd.org/pub/OpenBSD
    route -n show | grep default          # the IPv4 gateway and fe80::1%<card>

`build` is in `wheel`, and `doas` works for it with its password.

## 6. Base system

As root (`doas -s`):

    syspatch
    pkg_add curl expect python%3 qemu

`git` is already installed. If `syspatch` installed a kernel patch, reboot;
the server comes back on its own, and `/data` needs unlocking again.

The X sets, from the mirror, checked against OpenBSD's signature:

    cd /tmp
    m=$(cat /etc/installurl)/8.0/amd64
    ftp $m/SHA256.sig $m/xbase80.tgz $m/xshare80.tgz $m/xfont80.tgz \
        $m/xserv80.tgz
    signify -C -p /etc/signify/openbsd-80-base.pub -x SHA256.sig x*80.tgz
    for s in x*80.tgz; do tar -C / -xzphf $s; done
    ldconfig -m /usr/X11R6/lib
    rm SHA256.sig x*80.tgz

doas for `build` without a password. The scripts call `doas` in the middle
of builds that run for hours, and nobody is there to type the password. The
installer's rule stays; the last matching rule wins:

    echo 'permit nopass setenv { PKG_PATH } build' >> /etc/doas.conf

The default pf rules let everything in. To allow only ssh in, put this in
`/etc/pf.conf`:

    set skip on lo
    block return
    pass out
    pass in proto tcp to port ssh
    pass inet6 proto icmp6
    pass inet proto icmp icmp-type { echoreq unreach }

and run `pfctl -f /etc/pf.conf`. Test a new ssh login before closing the
old one.

## 7. /data for building

Some ports build tools that need W^X exceptions, so mount `/data`
`wxallowed`. As root:

    sed -i '/ \/data ffs /s/rw,/rw,wxallowed,/' /etc/fstab
    umount /data && mount /data

From now on `unlock-data` mounts it that way.

## 8. The checkout and the first run

As `build`, everything on `/data`. The GitHub key too, so that it is only
readable while `/data` is unlocked:

    mkdir -m 700 /data/keys
    ssh-keygen -t ed25519 -f /data/keys/github -N ''
    cat >> ~/.ssh/config <<'EOF'
    Host github.com
        IdentityFile /data/keys/github
    EOF
    cat /data/keys/github.pub     # add as deploy key of the repository

    cd /data
    git clone git@github.com:omakasebsd/omakasebsd.git
    echo 'export OMAKASE_WORK=/data/work' >> ~/.profile
    . ~/.profile

A deploy key with write access lets the box push branches. Without it, it
can only fetch, which is enough for building and testing.

In `tmux`, since everything runs for a long time:

    cd /data/omakasebsd
    scripts/fetch.sh src.tar.gz amd64/install80.img
    scripts/ports.sh build
    build/packages.sh
    build/image.sh
    test/run.sh upstream
    test/run.sh
    test/run.sh server
    test/run.sh server2

Follow the test consoles with `test/watch.sh` in a second tmux window.
`scripts/ports.sh`, `build/packages.sh` and `build/image.sh` have not run
natively before (see `HACKING.md`), so expect fixes on the first run.

## 9. After a reboot

The server comes up with ssh, but `/data` is locked. Log in as `build` and
run:

    doas unlock-data

To lock it again without a reboot, e.g. before handing the server back:
stop what uses `/data`, then `doas umount /data` and `doas bioctl -d sdN`,
with the volume's name from `doas bioctl softraid0`.

## Appendix: bootstrap with stock OpenBSD

Only needed while there is no image to install from (step 3). The point is
a machine that can build the first one; it is installed again afterwards,
so keep it simple: no encryption, one disk.

1. Request the KVM console as in step 4, but have the technicians write
   OpenBSD's own `install80.img` to the stick, from
   `https://cdn.openbsd.org/pub/OpenBSD/8.0/amd64/install80.img`. To check
   it, download it yourself and run `signify -C` against `SHA256.sig` from
   the same directory, with `/etc/signify/openbsd-80-base.pub`.
2. Choose `(I)nstall`. Hostname `build`; the network card from step 2 with
   the fixed IPv4 address and netmask from Robot, its gateway as default
   route, and the IPv6 address with prefix length 64; sshd yes, root login
   over ssh no; user `build`; root disk `sd0`, whole disk, no encryption,
   auto layout; all sets from the stick.
3. The IPv6 gateway: add `!route -qn add -inet6 default fe80::1%em0` (with
   your card's name) to `/etc/hostname.em0`, then `sh /etc/netstart em0`.
4. Put your ssh key in `~build/.ssh/authorized_keys`, then step 6 without
   the X sets (they are installed already) and step 8, with `/home/build`
   in place of `/data`.
5. Publish the image from `work/out/omakasebsd80.img`, then install the
   server again from step 4.
