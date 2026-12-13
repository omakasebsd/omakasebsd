# Working on OmakaseBSD

## Layout

    upstream.conf     the OpenBSD release we are based on
    upstream/         release signing key and signed checksum files, per release
    patches/          our changes to the OpenBSD source, one file per commit
    scripts/          host-side tooling (runs on macOS, Linux, OpenBSD)
    build/            builds the install image, with the help of an OpenBSD VM
    ports/            OpenBSD ports we add (Hyprland), see ports/README.md
    test/             QEMU install and boot test
    site/             files for the installed system (not on the image yet)
    work/             downloads, unpacked source, VM disks, logs (not tracked)

## Host requirements

`git`, `curl`, `expect`, `python3`, `ssh`, and `qemu` (which provides
`qemu-system-x86_64` and `qemu-img`) for building and testing. `signify` is
optional but recommended: with it, downloads are verified against the release
signature, not just against the checksum files committed here. On macOS:

    brew install qemu signify-osx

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

`work/src` is disposable; `patches/` is the source of truth. `src.sh init`
refuses to overwrite an existing `work/src`, so run `refresh` before removing
it.

## Building the install image

The build needs OpenBSD tools (`rdsetroot`, `vnconfig`, FFS), so that part
runs in a builder VM. Create it once; it is a stock OpenBSD install made from
the pinned install image:

    build/vm.sh create

Then, with `work/src` set up:

    build/image.sh

writes `work/out/omakasebsd80.img`. It boots the builder with an empty image
file and the OpenBSD install image attached as disks and runs
`build/mkimage.sh` there, which makes a new image with:

- the EFI and BIOS boot loaders from the builder's `/usr/mdec`;
- OpenBSD's ramdisk kernel, with the installer scripts in its ramdisk
  replaced by the ones from `work/src` (the files that
  `distrib/amd64/ramdisk_cd/list` names with `SCRIPT`);
- the sets, copied from the OpenBSD image, with OpenBSD's signed
  `SHA256.sig`, so the installer verifies them;
- the firmware packages named by `BUNDLED_FIRMWARE` in `upstream.conf`. The
  installer adds them to the installed system;
- a second filesystem (partition `b`) with that firmware unpacked, plus the
  base system's. The front-end mounts it on `/etc/firmware` so that the
  ramdisk kernel can start wifi adapters.

The kernel itself and all sets are OpenBSD's binaries, unchanged. This is a
shortcut that works as long as we only change installer scripts: nothing is
compiled. Changing the kernel configuration or the programs in the ramdisk
needs a real build in `distrib/amd64/ramdisk_cd`, which is not set up. The
ramdisk has about 290K of free space.

Firmware packages are fetched from OpenBSD's firmware mirror and checked
against the committed `upstream/<version>/firmware/SHA256.sig`. The mirror
replaces packages when firmware is updated; when a download fails for that
reason, update the committed checksum file from the mirror.

`build/vm.sh start`, `stop` and `ssh` are there to poke around in the
builder by hand. Always shut the builder down with `stop`: it waits for the
kernel relink that every OpenBSD boot does, and powering off in the middle
of that can leave the builder unbootable.

The host ports for the builder's SSH and for the test's HTTP server are
derived from the path of the checkout, so several checkouts can build and
test on one machine at once. `OMAKASE_SSH_PORT` and `OMAKASE_HTTP_PORT`
override them.

## Testing

    test/run.sh             # install, then boot
    test/run.sh install
    test/run.sh boot
    test/run.sh mirror
    test/run.sh upstream

`install` boots the OmakaseBSD image in QEMU, switches to the serial console,
answers the front-end's questions (login name, password, erase confirmation)
and waits for the unattended install onto a fresh 20G disk. `boot` starts the
installed disk, enters the passphrase, logs in as root and checks that `/` is
on a softraid CRYPTO volume.

`mirror` installs onto two 20G disks, taking the default answer of the disk
question, the mirror. It boots the result and checks that `/` is on a
softraid RAID 1C volume, then boots the second disk alone and checks that
the system comes up on the degraded volume.

`upstream` is the baseline: the same checks against the stock OpenBSD install
image, driven by an `autoinstall(8)` response file served over HTTP. Use it
to tell our bugs from upstream behaviour, and when moving to a new release.

Console logs are in `work/test/install.log`, `work/test/boot.log` and
`work/test/boot-degraded.log`. To
watch the consoles live, run `test/watch.sh` in a second terminal (on macOS:
`open -a Terminal test/watch.sh`).

`OMAKASE_FIRMWARE=uefi` runs install and boot with UEFI firmware instead of
BIOS, and `OMAKASE_NET=none` in a VM without network interfaces, which takes
the offline path of the installer.

Not covered: wifi (QEMU has no wifi adapter; the picker has only been run
against made-up scan output), the keyboard layout question (not asked on a
serial console) and picking one of several disks (only the mirror answers
the disk question). Those need a real machine.

## Package repository

Our packages are served from `https://pkg.omakasebsd.org/<release>/<arch>/`,
which is GitHub Pages on the public repository `omakasebsd/pkg`. It holds only
what `ports/` builds; everything else comes from OpenBSD's mirrors.
`site/usr/local/sbin/omakase-update` lists ours first in `PKG_PATH`.

Once, on the OpenBSD build machine, make the signing key and keep a backup of
it and its passphrase off that machine. The name has to end in `-pkg`, or
`pkg_add` does not accept the signatures.

    doas signify -G -p /etc/signify/omakasebsd-80-pkg.pub \
        -s /etc/signify/omakasebsd-80-pkg.sec

The public key belongs in `site/etc/signify/`. To publish, with the ports
built on that machine:

    export OMAKASE_BUILD_HOST=<ssh name>
    scripts/repo.sh build      # needs doas there; watch /home/build.log
    scripts/repo.sh fetch
    scripts/repo.sh sign       # asks for the passphrase
    scripts/repo.sh publish

`publish` replaces the packages of the current release and architecture and
keeps the other releases. The repository keeps one commit. GitHub limits a
file to 100 MB and the site to about 1 GB.

## Moving to a new OpenBSD release

1. Set `OPENBSD_VERSION` in `upstream.conf`.
2. Add `upstream/<version>/openbsd-<rev>-base.pub`, `upstream/<version>/SHA256.sig`
   and `upstream/<version>/amd64/SHA256.sig` from the mirror, and
   `openbsd-<rev>-fw.pub` and `firmware/SHA256.sig` from the firmware
   mirror. Check the keys against a second source: each release ships the next release's key in
   `/etc/signify/`, and it is in the OpenBSD source tree under `etc/signify/`.
3. Run `scripts/src.sh refresh` if `work/src` has unsaved commits, remove
   `work/src`, then run `scripts/src.sh init`. Patches that no longer apply
   stop `git am`; resolve them in `work/src`, then `refresh`.
4. Remove `work/builder` and run `build/vm.sh create`, so that the builder
   runs the new release.
5. Run `test/run.sh upstream`, then `build/image.sh` and `test/run.sh`.

## Not there yet

- Wifi on real hardware: written, not yet seen working.
- The timezone: there is deliberately no question. It is UTC unless the
  install is online and OpenBSD's mirror service guesses it; detecting it on
  the installed system is future work.
- Signing the image with our own key.
