# Build a devvm base locally

On OpenBSD 8.0 amd64 with hardware virtualization and `vmd` running, use a
normal account with `doas vmctl` access. Use a trusted, private destination
directory on a local filesystem with several GiB free. The host needs HTTPS
access, OpenBSD base tools and the release keys in `/etc/signify`.

    devvm build
    devvm build "$HOME/.devvm/another-base.qcow2"

The underlying command is `/usr/local/libexec/devvm-build [destination]`.
The default is `~/.devvm/openbsd-base.qcow2`. The directory must already
exist unless it is `~/.devvm`. The builder refuses to overwrite a base.
Use a new path for each revision and keep every backing file unchanged
while any overlay refers to it. The base is a sparse 20 GiB QCOW2 image,
mode 0400, not an encrypted disk.

The builder uses `~/.devvm/id_ed25519.pub`. It generates a dedicated key
pair without a passphrase if neither file exists. To use a passphrase,
create the pair yourself before building. It can restore a missing public
key from the private key. Only the validated public key, without its
comment, goes on the install CD. No private key, checkout, host directory,
password or provider credential is supplied to the guest.

## What runs

The host fetches `bsd`, `bsd.mp`, `bsd.rd`, base, comp and man from the
OpenBSD 8.0 amd64 release on `cdn.openbsd.org`. It checks `SHA256.sig` and
every file with `signify -C`. Git, quirks and their recursive dependencies
come from the matching `packages/amd64` directory. Crush 1.0.0 comes from
[the OmakaseBSD package repository](https://raw.githubusercontent.com/omakasebsd/pkg/main/8.0/packages/amd64/crush-1.0.0.tgz).
The host checks each signed archive with `signify -Vz` before reading its
packing list. The builder embeds the project's `omakasebsd-80-pkg.pub`
public key. These are release versions, not a guarantee of current security
patches. Review errata and package updates before using a base; this offline
install does not apply syspatches or fetch packages-stable.

`mkhybrid` makes a read-only CD. The temporary 2 GiB VM boots the verified
stock ramdisk directly, **without any network interface**. No host mounts,
PF changes, DHCP server or HTTP server are needed. Over the serial console
the helper selects the installer shell and runs the installer's own
`/install -af` with the CD's response file. This runs the unattended install
without the usual immediate reboot. After the installer reports success,
the helper runs `pkg_add` inside the new system with only the CD as its
source, provisions the account and powers off. Publication requires both
provisioning and disk-sync messages and confirmation that the VM stopped.
If cleanup fails, check `doas vmctl status` for the printed VM name before
removing any leftover `.devvm-build.*` directory and `~/.devvm/.lock-build-base`.

## First clone

Follow [the firewall guide](DEVVM-PF.md) **before starting a networked
clone**. The guest uses IPv4 DHCP on `vio0`, ignores the DHCP DNS offer and
uses `9.9.9.9`. Gateway mode blocks DNS; use the permitted literal gateway
address. The only SSH login is `dev`, with `/bin/ksh`, no wheel membership
and no doas grant. Root and user password logins are disabled.

Open `devvm console NAME` during boot. Each clone generates its own SSH
host keys. The Ed25519 fingerprint is printed on the serial console by
`/etc/rc.local` on every boot, without a password. If you missed it, stop
and restart the clone and attach early. Compare it against the SSH prompt
before accepting it, including after reset. See [devvm](DEVVM.md) for the
remaining workflow.

Run `sh test/devvm-build.sh` as a normal user on OpenBSD 8.0 amd64. It
uses real key generation, ISO creation and QCOW2 operations with stand-ins
for downloads, verification, package metadata, privileged VM control and
serial interaction. It does not boot a guest.
