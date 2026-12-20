# Disposable Crush workspaces on amd64

`devvm` runs Crush, its tools and the checkout in a disposable guest. Each
sandbox has its own writable QCOW2 overlay and a bundle of the host's HEAD.
No host directory is shared. Both desktop and server installers include the
command. From a checkout use `site/usr/local/bin/devvm` directly.

## Choose a profile

| Profile | Guest | RAM | vCPUs | Sparse disk |
| --- | --- | ---: | ---: | ---: |
| `openbsd` (default) | OpenBSD 8.0 | 2 GiB | 1 | 20 GiB |
| `ubuntu` | Ubuntu 24.04 LTS Minimal | 2 GiB | 2 | 20 GiB |
| `ubuntu-android` | Ubuntu Minimal with JDK 17 and Android SDK 35 | 8 GiB | 4 | 64 GiB |

For **Ubuntu**, follow the [Linux build instructions](DEVVM-BUILD.md#ubuntu-2404-lts-minimal)
first. Unlike OpenBSD, both builds require managed direct PF and verified
local inputs. Then select the base when creating a sandbox:

    devvm create backend ubuntu
    devvm create mobile ubuntu-android
    devvm start mobile --direct
    devvm console mobile
    devvm shell mobile

Use direct mode only for trusted projects needing public HTTPS, such as a
Gradle build fetching dependencies. The profile persists across resets.
`DEVVM_MEMORY` and `DEVVM_CPUS` override the defaults at start.

## Prepare the OpenBSD base

Check for `vmm0` in `dmesg`. Use a normal account with doas access for VM
and firewall administration. Never give a host agent those privileges.

    doas rcctl enable vmd
    doas rcctl start vmd
    devvm build

[Build the OpenBSD base locally](DEVVM-BUILD.md) from verified media.
Do not modify or move `~/.devvm/openbsd-base.qcow2` while any overlay uses
it. Build subsequent revisions at a new path, then select one with
`devvm create name /absolute/path/to/base.qcow2`. Keep private keys,
provider credentials and project files out of the base.

The builder runs without a guest NIC. After it finishes, stop vmd and
[configure managed PF isolation](DEVVM-PF.md) before starting a sandbox.
This requires a dedicated host: the policy covers every tap interface.
Restart vmd after provisioning. A local vmd interface alone is not isolation. Start and SSH operations
require the active policy to match the requested mode. Console and discard
remain available if a policy check fails. OpenBSD stops through vmd;
Ubuntu uses SSH for graceful shutdown and needs the matching policy. Do not disable PF or
change the rules while guests run. Verify the policy on your network
before transferring code. The checks are not a continuous monitor.

## One VM per task

Run from a trusted Git checkout. The guest receives **all history reachable
from HEAD**, not uncommitted files, submodule repositories or LFS objects.
Check for secrets in that history. Review project-local Crush configuration
and plugins before starting Crush: they can execute code at startup.

    devvm create login
    devvm start login
    devvm console login

Check the SSH host key fingerprint at the guest console. Detach with `~.`
at the beginning of a line. Compare the fingerprint at the first SSH prompt
and again after a reset. The default vmd local prefix and VM IDs below 256
are required.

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

## Model access

Gateway mode is the default. Supply an OpenAI-compatible HTTPS gateway
reachable under your PF policy. `devvm crush` prompts inside the guest for
its base URL, model ID and a scoped token. Use a certificate valid for the
address you enter. The generated Crush configuration in the guest reads the
token from the process environment, not the repository or command line.
Guest processes can still read it. Limit its lifetime and spend, and revoke
it after use. The gateway itself is not bundled.

Direct provider access requires **both** the direct PF policy and an explicit
`devvm start name --direct` on every boot. Configure a separate limited
credential through Crush in that guest. Direct mode allows broader egress;
never use it for an untrusted checkout. Changing modes requires a fresh
sandbox or a destructive reset. Export your work first.

## Tests

Run `sh test/devvm.sh` on OpenBSD as a normal user. It exercises real Git
and QCOW2 operations with stand-ins for privileged VM control, PF and SSH.
See the linked guides for the builder and firewall checks.
