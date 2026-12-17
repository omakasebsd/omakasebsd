# Disposable Crush workspaces on amd64

`devvm` runs Crush, its tools and the checkout in an OpenBSD guest. Each
sandbox has its own writable QCOW2 overlay and a bundle of the host's HEAD.
No host directory is shared. The installer includes the command on desktop
and server; from a checkout use `site/usr/local/bin/devvm` directly.

## Prepare the host once

Check for `vmm0` in `dmesg`. Use a normal account with doas access to
vmctl. Do not give an agent on the host permission to run doas.

    doas rcctl enable vmd
    doas rcctl start vmd
    mkdir -m 700 ~/.devvm
    ssh-keygen -t ed25519 -f ~/.devvm/id_ed25519

**Set the network policy before starting a guest.** `vmctl start -L` gives
it DHCP and a route to the host, not a firewall. On a dedicated host where
all tap interfaces are sandboxes, an example PF policy is:

    pass out quick on tap inet proto tcp to port 22 keep state
    pass in quick on tap inet proto udp from port 68 to port 67
    block in quick on tap all

Place these before broader quick passes, check `doas pfctl -nf /etc/pf.conf`
and review before reloading. Do not use this group-wide example on a host
with unrelated taps. Check SSH from the host and verify that new connections
from the guest to host services, LAN, other guests and the internet fail.
For Crush, allow only your model gateway address and port before the block,
using a separate limited token per VM. Configure the provider in the guest,
not in the base image. An external gateway also requires routing. No PF,
forwarding, DNS or NAT settings are changed by devvm.

## Build a trusted base once

Use a verified OpenBSD amd64 install ISO and a clean QCOW2 disk. For example,
from the directory containing install80.iso:

    doas mkdir -p /var/vmm
    doas vmctl create -s 20G /var/vmm/openbsd-base.qcow2
    doas vmctl start -cL -m 2G -r "$PWD/install80.iso" \
        -d /var/vmm/openbsd-base.qcow2 dev-base

Install with a serial console, DHCP on vio0 and sshd enabled. Use a separate
unprivileged `dev` account without doas. In its `~/.ssh/authorized_keys`
put only the host's `~/.devvm/id_ed25519.pub`. From the guest console as
root install Git, Crush and your toolchain from trusted packages (use local
media or temporarily allow the package mirror during provisioning). Verify
`git` and `crush` are on the noninteractive SSH PATH. Leave `~/project`
absent. Remove guest SSH host keys immediately before powering down so sshd
generates new ones on each clone's first boot. Never include provider or
Git credentials. After shutdown, make the base readable by the host user
and keep it immutable for the lifetime of every overlay:

    doas chgrp "$(id -gn)" /var/vmm/openbsd-base.qcow2
    doas chmod 0440 /var/vmm/openbsd-base.qcow2

Use a new path for each base revision. Pass that path as the last argument
to `devvm create name /absolute/path/to/base.qcow2`.

## One VM per task

Run from a trusted Git checkout. The guest receives **all history reachable
from HEAD**, not uncommitted files, submodule repositories or LFS objects.
Check for secrets in that history. Review project-local Crush configuration
and plugins before starting Crush: they can execute code at startup.

    devvm create login
    devvm start login
    devvm console login

At the guest console check `ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub`.
Detach with `~.` at the beginning of a line. Compare the fingerprint at the
first SSH prompt and again after a reset. The default vmd local prefix and
VM IDs below 256 are required. Set `DEVVM_MEMORY=4G` at start to override 2G.

    devvm shell login
    devvm crush login
    devvm diff login
    devvm export login >login.patch
    git apply --check login.patch

The first shell or Crush session clones the saved bundle. Export compares
against the original commit, including guest commits, deletions and new
nonignored files without staging them in the guest's real index. Stop edits
before exporting. Treat guest output as untrusted: check the exit status,
inspect the patch and only then apply it manually. No automatic apply or push.

    devvm stop login
    devvm reset login --discard
    devvm destroy login --discard

Stop preserves state. Reset discards guest changes and reuses the original
bundle; destroy removes the sandbox including that bundle. Neither removes
the base. Do not operate on the same disk outside devvm, or reset while a
session is active. A killed lifecycle command can leave a `.lock-name`
directory in `~/.devvm`; inspect it after checking no operation is active.

Run `sh test/devvm.sh` on OpenBSD as a normal user. It exercises real Git
and QCOW2 operations with stand-ins for privileged VM control and SSH.
