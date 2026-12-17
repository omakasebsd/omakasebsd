# AGENTS.md

Guidance for coding agents working in this repository.

## What this is

OmakaseBSD is an opinionated OpenBSD distribution for amd64: a thin fork that
pins one OpenBSD release (see `upstream.conf`), changes only the installer
through a small patch stack, and adds its own ports and packages for the
desktop. OpenBSD's sets ship unmodified.

Read these before changing anything in their area:

- `README.md`: scope, approach and status.
- `HACKING.md`: layout, patch stack, image build, tests, moving to a new
  OpenBSD release.
- `BUILDBOX.md`: setting up a Hetzner server as the build and test machine.
- `ports/README.md`: the ports we add and their status.
- `PRODUCT.md`, `DESIGN.md`, `web/README.md`: the website in `web/`.

## Rules

### Build and test on the architecture of the CPU, never in emulation

Building and testing are done on a machine, or in a VM, whose CPU runs the
target architecture natively. They are not done in a VM that emulates
another architecture: amd64 emulated on an Apple Silicon Mac is too slow.
This covers the install image, the packages from our ports and the QEMU
install tests.

- amd64 is built and tested natively on OmakaseBSD/amd64 machines. Do not
  build or test amd64 in a VM on an Apple Silicon Mac, and do not start the
  amd64 test VM (`test/run.sh`) there.
- arm64 may be built and tested in an OpenBSD/arm64 VM on an Apple Silicon
  Mac, where the hypervisor runs it at native speed. That is how the arm64
  kernel, packages and disk image of Try OmakaseBSD are made.
- The build scripts (`build/image.sh`, `build/packages.sh`,
  `scripts/ports.sh`, `scripts/pkg-publish.sh`) use the machine's own
  OpenBSD tools and refuse to run on anything else: run them inside the
  machine or VM of the target architecture.
- `HACKING.md`, "Where to build and test", says which parts of the native
  build have been run and which have not.
- If a build or test step cannot be done under this rule, say so and stop
  there. Do not fall back to emulating the architecture.
- Editing, the patch stack (`scripts/src.sh`) and the website are fine on a
  Mac.

### The patch stack

- Never edit files in `patches/` by hand. Work in `work/src` and regenerate
  them with `scripts/src.sh refresh` (see `HACKING.md`).
- Keep changes to the OpenBSD source confined to the installer
  (`distrib/miniroot/`, `distrib/amd64/`). The interactive OpenBSD install
  must keep working as upstream ships it.
- `work/` is not tracked and is disposable; `patches/` is the source of
  truth.

### Desktop keybindings

Keep default keybindings as close to upstream Omarchy as possible. When
adapting a command for OpenBSD, keep its original shortcut. Avoid adding
alternate shortcuts for existing actions.

### Git and GitHub

- No merge commits. The GitHub repository only allows squash and rebase
  merges; update a branch by rebasing it onto `main`, not by merging `main`
  into it.
- Commit subjects are one imperative sentence without a prefix, e.g. "Offer
  an encrypted mirror for two disks of the same size". The body says what
  changed and why.

## Layout

    upstream.conf     the OpenBSD release we are based on, bundled firmware
                      and packages
    upstream/         release keys and signed checksum files, per release
    patches/          our changes to the OpenBSD source, one file per commit
    build/            builds the install image
    scripts/          tooling: downloads, patch stack, ports builds, package
                      publishing
    ports/            OpenBSD ports we add
    signify/          public key of our package repository
    test/             QEMU install and boot tests
    web/              the website, static files
    artwork/          the fugu and wordmark as a font and as text, built by
                      artwork/font/build.py
    work/             downloads, unpacked source, disks, logs (not tracked)

## Common commands

    scripts/fetch.sh src.tar.gz amd64/install80.img   # verified downloads
    scripts/src.sh init | refresh | status            # the patch stack
    scripts/ports.sh build [port ...]                 # our ports, natively
    build/packages.sh                                 # bundled packages
    build/image.sh                                    # the install image
    test/run.sh [install | boot | all | mirror | upstream]   # not emulated
    test/watch.sh                                     # follow test consoles

Shell scripts are POSIX `sh` on the host side and `ksh` in the installer;
check them with `sh -n` or `ksh -n` before running them.
