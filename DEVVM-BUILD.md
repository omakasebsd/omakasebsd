# Build a devvm base locally

On OpenBSD 8.0 amd64 with hardware virtualization and `vmd` running, use a
normal account with `doas vmctl` access. Use a trusted, private destination
directory on a local filesystem with several GiB free. The host needs HTTPS
access, OpenBSD base tools and the release keys in `/etc/signify`.

    devvm build
    devvm build "$HOME/.devvm/another-base.qcow2"

The underlying command is `/usr/local/libexec/devvm-build [profile] [destination]`.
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

## Ubuntu 24.04 LTS Minimal

These profiles use a networked build VM, not the offline OpenBSD installer.
Install the host `qemu` package for `qemu-img` (disk conversion only). Follow
[the PF guide](DEVVM-PF.md) to provision **direct** mode, IPv4 forwarding and
NAT before starting vmd. The builder checks the policy; it never changes it.
The build VM needs 4 GiB RAM, two vCPUs and working public HTTPS and DNS.

Put these trusted inputs in a private `~/.devvm/inputs/` directory:

- `noble.img`: Canonical's Ubuntu Minimal 24.04 LTS amd64 cloud disk,
  QCOW2 format with BIOS boot, serial console, cloud-init and NoCloud support.
  Use the released minimal image, not a root filesystem tarball or live ISO.
- `crush`: the unpacked Linux amd64 executable from a verified
  [Crush release](https://github.com/charmbracelet/crush), compatible with
  `crush --normal` and the gateway configuration.
- `tools.zip` (Android only): Google's Android SDK Command-line Tools for
  Linux, with `cmdline-tools/bin/sdkmanager` inside. Choose a JDK 17 compatible
  version, such as command-line tools 12.0.
- `SHA256`: trusted OpenBSD checksum list for the local filenames. Verify
  Canonical's signed checksums, the Crush release archive and Google's ZIP
  against their publishers before extracting or renaming anything. Only after
  independent verification, record the inputs with the following command
  (omit `tools.zip` for plain Ubuntu):

      (cd ~/.devvm/inputs && sha256 noble.img crush tools.zip >SHA256)

The builder checks private copies and converts the disk to QCOW2 v3 with
16-bit refcounts. OpenBSD 8.0 vmd rejects the v2 header produced by
`compat=0.10` with `unsupported refcount size`. A checksum made
from an unauthenticated download does not establish trust. The input directory
is not shared. Only the public key, selected tools and setup files go on the
NoCloud seed CD. Builds use current signed Ubuntu package indexes and fetch
Android components at provisioning time; they are not reproducible snapshots.

    devvm build ubuntu
    DEVVM_ACCEPT_ANDROID_LICENSES=yes devvm build ubuntu-android

Use the second command only after reviewing and accepting the applicable
Android SDK licenses. It answers the SDK manager's license prompts.
Alternatively, put your SDK's existing `licenses/android-sdk-license` under
`~/.devvm/inputs/` and run `devvm build ubuntu-android` without the variable.
This passes the acceptance record to the guest without accepting new terms.
The Android profile includes OpenJDK 17, SDK platform 35, build-tools 35.0.0 and
platform-tools. Use the project's committed Gradle wrapper, not system Gradle.
Choose a project targeting the installed SDK. The SDK is root-owned; to
change components, rebuild the base. This is for app development, not building
GrapheneOS itself. No emulator, USB passthrough or signing credentials are
provided. Test on a separate device after reviewing the APK.

Outputs are `~/.devvm/ubuntu-base.qcow2` (20 GiB) and
`~/.devvm/ubuntu-android-base.qcow2` (64 GiB), sparse and mode 0400. Use
`devvm build ubuntu /absolute/new.qcow2` for a new revision, then
`devvm create task ubuntu /absolute/new.qcow2`. Always specify the Linux
profile with custom paths. For gateway-only clones, switch the managed policy
with all guests and vmd stopped as described in the PF guide. Gateway mode
cannot fetch Gradle distributions or dependencies.

On first boot verify the Ed25519 fingerprint on `devvm console NAME` before
accepting SSH. The `dev` account has one sudo command, `systemctl poweroff`,
for `devvm stop`. Linux shutdown needs working guest SSH and the matching PF
policy. If unreachable, check the console and `vmctl status` before resorting
to `doas vmctl stop -fw VM_NAME`, which can lose writes.

The builder requires both the provisioning marker and Linux's final
`reboot: Power down` message before publishing a stopped VM's disk.
Run `sh test/devvm-ubuntu.sh` with `qemu-img` installed for checksum, seed,
policy gating, interrupted shutdown, disk conversion and overlay tests.
It simulates privileged VM control and does not boot a guest. To smoke
test live, build both profiles, create and start one sandbox of each type,
check `git --version` and `crush --version` in each shell, then `javac -version`,
`adb version` and `./gradlew assembleDebug` in a trusted, compatible Android
checkout in direct mode. Stop, reset and verify that the host key changes.

## OpenBSD installation

The host fetches `INSTALL.amd64`, `bsd`, `bsd.mp`, `bsd.rd`, base, comp
and man from OpenBSD 8.0 on `cdn.openbsd.org`. It checks `SHA256.sig` and
every file with `signify -C`. Git, quirks and their recursive dependencies
come from the matching `packages/amd64` directory. Crush 1.1.0 comes from
[the OmakaseBSD package repository](https://raw.githubusercontent.com/omakasebsd/pkg/main/8.0/packages/amd64/crush-1.1.0.tgz).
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
