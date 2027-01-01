# Working on OmakaseBSD

## Layout

    upstream.conf     the OpenBSD release we are based on
    upstream/         release signing key and signed checksum files, per release
    patches/          our changes to the OpenBSD source, one file per commit
    try/              the Try OmakaseBSD image for the Mac app: its kernel
                      patches and setup, see try/README.md
    scripts/          tooling: downloads, patch stack, ports, packages
    build/            builds the install image
    ports/            OpenBSD ports we add (Hyprland), see ports/README.md
    formal/           TLA+ model of the installer's questions and secrets
    test/             QEMU install and boot test
    site/             files for the installed system (not on the image yet)
    artwork/          OmakaseBSD's marks: the font omakasebsd.ttf (the fugu,
                      the wordmark) and text versions, made by
                      artwork/font/build.py from SVG sources
    work/             downloads, unpacked source, ports tree, packages,
                      test disks, logs (not tracked)

## Where to build and test

Building and testing are done natively on OmakaseBSD/amd64 machines. amd64
is no longer built or tested in VMs on an Apple Silicon Mac, which has to
emulate it: no builder VM, no ports VM and no QEMU test VM there. The rule
is about emulation, not about VMs: an OpenBSD/arm64 VM on such a Mac runs
at native speed and may be used to build and test arm64. A Mac is also
fine for editing, for the patch stack (`scripts/src.sh`) and for the
website.

The build scripts (`build/image.sh`, `build/packages.sh`,
`scripts/ports.sh`, `scripts/pkg-publish.sh`) use the machine's own OpenBSD
tools and refuse to run anywhere else: the machine must run the OpenBSD
release and architecture named in `upstream.conf`. They run as a normal
user and call `doas` for the steps that need root, so the user must be
allowed to use it. `BUILDBOX.md` describes setting up a rented Hetzner
server as such a machine.

These scripts were ported from a flow that did the same steps in VMs. On a
laptop running OmakaseBSD they have been run from the patched source
through `scripts/ports.sh build` of all our ports in one go,
`build/packages.sh` and `build/image.sh`, and that image passed
`test/run.sh server` and the test that is now `serverdisk` in QEMU there.
An image with Firefox passed `test/run.sh all` there too.
Not run natively yet: the `mirror` test.

The build scripts build for the architecture in `upstream.conf`, amd64,
unless `OMAKASE_ARCH` names another. `OMAKASE_ARCH=arm64` is used in an
OpenBSD/arm64 VM on an Apple Silicon Mac for the Try OmakaseBSD image
(`try/README.md`) and for the arm64 packages of the package repository:
`scripts/ports.sh`, `build/packages.sh`, `build/try-image.sh` and
`scripts/pkg-publish.sh` have been run there. The OmakaseBSD install image
(`build/image.sh`) is amd64 only.

The Try build is opt-in, through `OMAKASE_ARCH` and `build/try-image.sh`.
Without `OMAKASE_ARCH` the build scripts run exactly the commands they
ran before it was added: the few differences are blocks guarded by
`try_build` (`scripts/lib.sh`), and the amd64 build does not read `try/`,
whose port (`try/ports/wayland/libinput-openbsd`) would otherwise replace
OpenBSD's as a dependency of Hyprland.

## Host requirements

`git`, `curl`, `expect`, `python3` and `qemu` (which provides
`qemu-system-x86_64` and `qemu-img`). `ssh` and `signify` are part of the
base system; with `signify`, downloads are verified against the release
signature, not just against the checksum files committed here.

## Upstream files

    scripts/fetch.sh src.tar.gz amd64/install80.img

downloads release files into `work/dl/` and verifies them. Files are named
relative to the release directory on the mirror. Only files listed in the
committed `upstream/<version>/**/SHA256.sig` can be fetched.

## The patch stack

    scripts/src.sh init

unpacks `distrib/` from the release source into `work/src`, a scratch git
repository, tags it `upstream` and applies `patches/` on top, one commit per
patch. To change the installer:

    cd work/src
    # edit, git commit; git rebase -i upstream to reorder, squash or reword
    cd ../..
    scripts/src.sh refresh      # rewrite patches/ from the commits
    git add patches && git commit

To export a single pending patch without committing in the scratch tree,
use `scripts/src.sh refresh --working-tree 0024-name 'Subject'`. This writes
only the named patch from tracked changes against the scratch HEAD. Check
that it applies in a separate clean `OMAKASE_WORK` tree.

`work/src` is disposable; `patches/` is the source of truth. `src.sh init`
refuses to overwrite an existing `work/src`, so run `refresh` before removing
it.

A second stack, `try/patches/`, changes the kernel (`sys/`) of the Try
OmakaseBSD image only, never an installed system. `src.sh -s try` works on
it the same way, in `work/src-try`; see `try/README.md`. A third,
`try/growfs-patches/` (`src.sh -s try-growfs`, in `work/src-try-growfs`),
fixes the growfs(8) that only the Try image uses.

## Building the install image

The build needs OpenBSD tools (`rdsetroot`, `vnconfig`, FFS), which is why
it runs on an OmakaseBSD machine. First build our ports and collect the
packages that go on the image, see below:

    scripts/ports.sh build
    build/packages.sh

Install Rust, matching Rust library sources and LLVM as described in the
[EFI build guide](prototype/yubikey/efi/README.md). Then, with `work/src` set up:

    build/image.sh

writes `work/out/omakasebsd80.img`. It runs `build/mkimage.sh` as root,
through `doas`, which attaches an empty image file and the OpenBSD install
image as `vnd(4)` disks, the way OpenBSD's own release build does, and makes
a new image with:

- the EFI and BIOS boot loaders from the machine's `/usr/mdec`;
- the installer kernel rebuilt with `fido(4)`, with the scripts in its ramdisk
  replaced by the ones from `work/src` (the files that
  `distrib/amd64/ramdisk_cd/list` names with `SCRIPT`);
- the sets, copied from the OpenBSD image, with OpenBSD's signed
  `SHA256.sig`, so the installer verifies them;
- the firmware packages named by `BUNDLED_FIRMWARE` (wifi) and
  `BUNDLED_FIRMWARE_SYSTEM` (CPU microcode and graphics) in `upstream.conf`.
  The installer adds them to the installed system, so that it has them
  without a network;
- a directory `packages` with the package files to bundle, the list of
  those to install (`install`) and `build/pkg-setup.sh` as `setup`. At the
  end of the install the installer mounts the media in the new system, runs
  `pkg_add` there for the packages on the list, and then runs `setup` with
  the login name of the user. `setup` also installs the public key of our package
  repository, which is in that directory too, and puts the repository in
  front of OpenBSD's in `PKG_PATH`, so `pkg_add -u` updates our packages.
  For Firefox it raises the soft data size limit of the login class
  `staff`, which the user is in, to 4G and creates `~/Downloads`, the
  directory Firefox's unveil(2) sandbox lets it save to;
- a second filesystem (partition `b`) with the wifi firmware unpacked, plus the
  base system's, taken from the base set. The front-end mounts it on `/etc/firmware` so that the
  ramdisk kernel can start wifi adapters.

The standard image offers [YubiKey-only unlock](YUBIKEY-UNLOCK.md) on UEFI.
The build reuses the release ramdisk filesystem and puts the static enrollment
helper and EFI binaries on partition `a`. The installer checks their hashes
against the ramdisk before use. Run `ksh test/yubikey.sh` with `work/src`
initialized to exercise the installer without writing any disks.

The installed kernel, `bsd.rd` in the sets directory and all release sets
remain OpenBSD's binaries.

Firmware packages are fetched from OpenBSD's firmware mirror and checked
against the committed `upstream/<version>/firmware/SHA256.sig`. The mirror
replaces packages when firmware is updated; when a download fails for that
reason, update the committed checksum file from the mirror.

The packages to install are named in `upstream.conf`:
`BUNDLED_PACKAGES_DESKTOP` for a desktop and `BUNDLED_PACKAGES_SERVER` for a
server, which includes `xbase` but not `xshare`, `xfont` or `xserv`.
The image carries both lists, as `packages/install-desktop` and
`packages/install-server`, and the package files of both.
Those from our own ports must be in `work/packages/amd64/ours/` (see
`ports/README.md` for building them) and are not signed.
`build/packages.sh` gets the rest without installing anything: it follows
the `@depend` lines of the packing lists, fetches each package from the
release's package directory on the mirror and checks it against OpenBSD's
package key with `signify`. They end up in `work/packages/amd64/deps/`. Run
it again after changing the list. (`pkg_add -n` cannot do this on a machine
that has packages installed: it compares against the machine's files and
libraries.)

The host port of the test's HTTP server is derived from the path of the
checkout, so several checkouts can test on one machine at once.
`OMAKASE_HTTP_PORT` overrides it.

## Testing

    test/run.sh             # install, then boot
    test/run.sh install
    test/run.sh boot
    test/run.sh mirror
    test/run.sh server
    test/run.sh server2
    test/run.sh serverdisk
    test/run.sh upstream

`install` boots the OmakaseBSD image in QEMU, switches to the serial console,
answers the front-end's questions (desktop or server, login name, password,
erase confirmation)
and waits for the unattended install onto a fresh 40G disk. `boot` starts the
installed disk, enters the passphrase, logs in as root and checks that `/` is
on a softraid CRYPTO volume, that the bundled packages are installed, and
the setup Firefox needs: the data size limit of the class `staff` and the
user's `~/Downloads`. The desktop tests need 40G: on a 20G disk the
automatic layout makes `/usr/local` 1.9G, which the desktop packages no
longer fit into (up to 2.9G, 700M of it Firefox and what only it needs);
at 40G it is 4.9G. The smallest disk the README promises a desktop, one
sold as 32 GB (32,000,000,000 bytes, `DISK_SIZE=31250000K`), gets 3.4G
and passes `all` too.

`mirror` installs onto two 40G disks, taking the default answer of the disk
question, the mirror. It boots the result and checks that `/` is on a
softraid RAID 1C volume, then boots the second disk alone and checks that
the system comes up on the degraded volume.

`install` installs a desktop. `server` installs a server with a hostname,
which it first gives with a blank and expects refused, a fixed network
configuration (QEMU's addresses, IPv6 with a link-local gateway), a
throwaway ssh key, which it first pastes cut short and expects refused, and
`/data` unlocked over ssh, on part of the one disk. It boots it without a
passphrase and checks that the server has `xbase` but no Xorg, none of the
desktop-only packages, sshd enabled, the hostname, the network
configuration, the key, no password logins over ssh, `/data` not mounted
after boot, and that `unlock-data` unlocks and mounts it as a CRYPTO
volume.

`server2` does the same with two 20G disks, which a server always mirrors:
it checks that `/` is on an unencrypted RAID 1 volume and that
`unlock-data` brings up `/data` as a RAID 1C volume. Then it boots the
second disk alone and checks both volumes again, degraded. `serverdisk`
installs onto two disks of different sizes, the system on the first and
`/data` on the second.
A server that unlocks at boot on the console is not tested separately; it
is the desktop's disk setup.

`upstream` is the baseline: the same checks against the stock OpenBSD install
image, driven by an `autoinstall(8)` response file served over HTTP. Use it
to tell our bugs from upstream behaviour, and when moving to a new release.

Console logs are in `work/test/install.log`, `work/test/boot.log` and
`work/test/boot-degraded.log`. To watch the consoles live, run
`test/watch.sh` in a second terminal.

The tests run on an OmakaseBSD machine like the build, not emulated on a Mac. QEMU
has no hardware virtualization on OpenBSD, so the test VM is emulated.

`OMAKASE_FIRMWARE=uefi` runs install and boot with UEFI firmware instead of
BIOS, and `OMAKASE_NET=none` in a VM without network interfaces, which takes
the offline path of the installer.

Not covered: wifi (QEMU has no wifi adapter; the picker has only been run
against made-up scan output), the keyboard layout question (not asked on a
serial console), picking one of several disks (only the mirror answers
the disk question) and fetching ssh keys from GitHub (the test pastes its
key). Those need a real machine.

## Formal model

    formal/run.sh Installer.cfg        # current installer, expected to pass
    formal/run.sh InstallerLegacy.cfg  # old shared password, expected to fail

`formal/Installer.tla` is a small TLA+ state machine for the interactive
front-end's questions, the `/auto_install.conf` response file, the
autoinstall replay, secret handling and cleanup. It is checked with TLC;
`formal/README.md` says what it covers and how to run it on OpenBSD. The
legacy configuration models the old single password and mailed answers and
should report an invariant violation.

## Package repository

Our packages are served from
`http://pkg.omakasebsd.org/<release>/packages/<arch>/`, the layout of an
OpenBSD mirror, which is GitHub Pages on the public repository
`omakasebsd/pkg`. It is http for now: Pages has not issued a certificate for
the domain, so https fails. `pkg_add` checks the packages' signatures. It holds only
what `ports/` builds; everything else comes from OpenBSD's mirrors.
`omakase-update`, a package of ours (`ports/sysutils/omakase-update`), lists
ours first in `PKG_PATH`.

It has packages for amd64 and for arm64, in `amd64/` and `aarch64/`: the
directory is named as `arch -s` names the architecture, which `pkg_add`
puts in for `%a`. Each is built on a machine of its architecture, amd64 on
the build server and arm64 in the OpenBSD/arm64 VM of the Try build
(`try/README.md`, with `OMAKASE_ARCH=arm64`).

Packages are signed only on those build machines, by
`scripts/pkg-publish.sh`, which runs there. The signature is inside each
`.tgz` (`pkg_sign -s signify2`, as with `signify -zS`); there are no
separate signature files. To check one by hand:

    signify -zV -p signify/omakasebsd-80-pkg.pub -x foo-1.0.tgz -m /dev/null

Once per release, on the build server, make the signing key, with a
passphrase, and keep a backup of it and its passphrase off that machine.
The name has to end in `-pkg`, or `pkg_add` does not accept the signatures.

    mkdir -p ~/.config/omakasebsd
    signify -G -p signify/omakasebsd-80-pkg.pub \
        -s ~/.config/omakasebsd/omakasebsd-80-pkg.sec

`PKG_KEY` names another secret key. The public key is committed in
`signify/`; an installed system needs it in `/etc/signify/`. To publish,
after `scripts/ports.sh build` on the build server:

    scripts/pkg-publish.sh -n   # build the site in work/pkg-site, no push
    scripts/pkg-publish.sh      # sign, build the site and push; asks for
                                # the key's passphrase

It starts from the published site (cloned read-only over https), signs
the packages of every architecture in `work/packages/*/ours/` and replaces
those architectures with them; the other architectures and releases on the
site are kept as published, so a publish from one machine does not drop
another's packages. The repository keeps one commit. GitHub limits a file
to 100 MB, which the script checks, and the site to about 1 GB.

A machine that cannot push to the repository, such as the arm64 VM,
builds the site with `-n`; copy `work/pkg-site` to the same place in a
checkout that can, and push it from there with `scripts/pkg-publish.sh -p`,
which needs no key and no OpenBSD:

    # in the VM: sign and build the site
    PKG_KEY=/path/to/omakasebsd-80-pkg.sec scripts/pkg-publish.sh -n
    # on a machine that can push, with work/pkg-site copied from the VM
    scripts/pkg-publish.sh -p

Publish soon after building the site, and from one machine at a time: a
site built from an older state of the repository drops what was published
in between.

## Moving to a new OpenBSD release

1. Set `OPENBSD_VERSION` in `upstream.conf`.
2. Add `upstream/<version>/openbsd-<rev>-base.pub`, `upstream/<version>/SHA256.sig`,
   `upstream/<version>/amd64/SHA256.sig` and `upstream/<version>/arm64/SHA256.sig`
   from the mirror, and
   `openbsd-<rev>-fw.pub` and `firmware/SHA256.sig` from the firmware
   mirror. Check the keys against a second source: each release ships the next release's key in
   `/etc/signify/`, and it is in the OpenBSD source tree under `etc/signify/`.
3. Run `scripts/src.sh refresh` if `work/src` has unsaved commits, remove
   `work/src`, then run `scripts/src.sh init`. Patches that no longer apply
   stop `git am`; resolve them in `work/src`, then `refresh`.
4. Move the build machine to the new release, remove `work/ports` and
   rebuild the ports and packages (`scripts/ports.sh build`,
   `build/packages.sh`).
5. Run `test/run.sh upstream`, then `build/image.sh` and `test/run.sh`.
6. Remove `work/src-try`, run `scripts/src.sh -s try init` and fix the
   kernel patches that no longer apply, then build the Try image
   (`try/README.md`).

## Not there yet

- The parts of the native build that have not been run, see "Where to build
  and test".
- The tests have not been run with an OmakaseBSD machine as the host.
- Signing the image with our own key.
- The desktop: parts of Omarchy do not work yet, see "Status" in
  `ports/README.md`.
