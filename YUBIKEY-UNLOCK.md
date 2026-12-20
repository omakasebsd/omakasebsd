# Unlock an encrypted laptop with an enrolled YubiKey

Status: experimental fresh installs only, OpenBSD 8.0/amd64 UEFI. The
combined enrollment and cold boot path still needs physical validation.
Use expendable disks, two test YubiKeys (USB 1050:0407, FIDO2 PIN protocol
2, `credProtect`, `hmac-secret`) and trusted installation media.

## Build and install

Prepare `work/src` and bundled packages as in [HACKING.md](HACKING.md).
Install the Rust and LLVM toolchain described in the [EFI build guide](prototype/yubikey/efi/README.md).
Run on native OpenBSD 8.0/amd64:

```sh
sh build/yubikey.sh
ksh test/yubikey.sh
OMAKASE_YUBIKEY=1 build/image.sh
```

The first command builds and checks the components without making an image.
The last produces `work/out/omakasebsd80-yubikey.img`. Only its installer
kernel is rebuilt with OpenBSD's `fido(4)` driver. The installed kernel,
sets and softraid format are unchanged. Ordinary builds omit this option.

Boot that image in UEFI mode, choose OmakaseBSD and answer **yes** to
YubiKey-only unlock and the lockout warning. The account password is only
for login. Select a disk (CRYPTO) or a mirror (RAID 1C). The erase prompt
is destructive: partitioning precedes enrollment. Follow the console prompts
to enroll the primary, disconnect it, enroll the backup, and verify each in
isolation. A key without a PIN needs first-time PIN setup. Reusing the first
credential's authenticator is rejected via CTAP exclusion. Failure stops the
installation, not a switch to password encryption.

Each member receives the [EFI authenticator](prototype/yubikey/efi/README.md)
at both the fallback and OpenBSD boot paths, the [key-only OpenBSD loader](prototype/yubikey/loader/README.md)
and `EFI/BOOT/KEYS.CBR`. Back up the entire EFI directory offline. Test both
keys separately after a full power-off before trusting any data to the disk.
A stock `installboot` or OS upgrade can replace the authenticator. Preserve
and verify those files before rebooting. Key rotation, migration, rescue and
upgrade automation below are design goals, not implemented commands.

## What the owner gets

Carry one key and keep the other somewhere safe. At a cold boot, insert
**either** key, enter that key's FIDO2 PIN and touch it. Neither key needs
its partner, a network connection or a service on the installed system.
Enrollment requires two independent keys. One key suffices at boot.

**There is no emergency passphrase.** After shutdown, unlocking requires
one usable enrolled key, its PIN, a touch and its matching encrypted record.
If every such pair is lost, the disk is permanently inaccessible. Restore
from an independent encrypted data backup, not from the mirror.

The feature is opt-in. It unlocks the disk, not the user's login session,
screen lock or resume from suspend. It does not provision OTP or PIV, reset
a key, change the FIDO PIN at boot or change other FIDO credentials.
Declining the option preserves the usual desktop and server choices.

## Design and acceptance criteria

### Boot experience

1. Show `Insert an enrolled security key` and offer `Esc: cancel`
   before asking for any PIN. If several keys are attached,
   ask the owner to leave just one connected. Never try a PIN on each key.
2. Check capabilities and select the credential for this volume. Prompt
   `Security key PIN` without echo, then `Touch your security key` when
   the authenticator requests presence. Do not ask for the disk passphrase
   on this path. The keys may have different PINs.
3. Require a fresh verified assertion and authenticated unwrap. Supply the
   resulting passphrase in memory to the normal softraid unlock path. Only
   boot the intended volume after softraid accepts it. Continue through the
   normal OpenBSD kernel handoff and login.
4. On removal, cancellation or 30 seconds without a response, discard the
   attempt and return to the chooser. A wrong PIN consumes a hardware retry:
   never resubmit it automatically. Show remaining retries when available.
   On temporary or permanent PIN block, offer another enrolled key,
   never a reset. Distinguish missing USB support, unsupported key, no
   matching credential and damaged records from an incorrect PIN.
5. Never offer a passphrase prompt or pass the PIN to softraid. If the
   loader is suspect, power off without entering a PIN. Boot independently
   verified, FIDO-capable rescue media and follow the same key policy.

## One internal disk passphrase, one record per key

Keep the existing softraid disk format, KDF and kernel. Generate a random
32-byte value with the operating system CSPRNG and encode it as 64 lowercase
hex characters. Those exact ASCII characters, without a line terminator,
are the internal softraid passphrase. Confirm exact byte handling through
all unlock and rotation paths. Never display, export, print or persist it
in plaintext. Use locked, non-dumpable memory in userspace and wipe all
copies promptly. Persist only a separate authenticated wrapper per key.

This is a custody policy, not a new softraid authentication mechanism.
Softraid still accepts the underlying secret if extracted. Stock media
alone cannot reconstruct it. There is no escrow or password-only record.

| Location | Contents |
| --- | --- |
| Key A | Independent credential A, protected by key A's PIN |
| Key B | Independent credential B, protected by key B's PIN |
| Optional key C | Independently enrolled offsite spare |
| Each EFI system partition (ESP) | Verified loader and all current encrypted records |
| Offline, separate from keys | Current manifest copies, volume UUID, verified rescue media and instructions |
| Independent backup storage | Encrypted data backup with separately managed access |
| Encrypted root | Normal OpenBSD installation and key management utility |

### Credential and record contract

- Use a dedicated, stable relying-party ID reserved for disk unlock, identical
  in enrollment and EFI. Freeze its exact value before creating credentials.
  Create a non-discoverable ES256 credential per key per volume, requesting
  `hmac-secret` at creation. Retain its credential ID and public key. Require
  credential protection with verification required. Reject unsupported keys
  rather than falling back to presence alone.
- Use an established CTAP2 implementation for PIN/UV negotiation and the
  `hmac-secret` extension. Require PIN-based user verification and user
  presence at enrollment and every unlock. Use the verified output at both
  stages: verified and unverified outputs can differ. Check the assertion
  signature, fresh challenge, RP ID hash, allowed credential ID, UP and UV
  flags, and the authenticated extension result. Never use a signature as
  the wrapping secret. Do not require a monotonic signature counter.
- Give each record an independent random 32-byte extension salt. A fresh
  assertion challenge prevents replay; the extension salt stays fixed so
  the same credential can reproduce its 32-byte output. Use the authenticator's
  returned credential ID to select the record. For a multi-ID allow list,
  identify the matching credential before requesting its particular salt,
  or use a tested CTAP selection flow that achieves the same result. Never
  silently spend PIN retries probing records.
- Derive a 32-byte wrapping key with HKDF-SHA-256 from the verified output,
  using the stable softraid volume UUID as salt and a versioned OmakaseBSD
  disk-unlock context plus record ID as info. Encrypt the passphrase with
  XChaCha20-Poly1305 and a fresh random 24-byte nonce per write. Use reviewed
  library implementations, not new cryptographic primitives.
- Version 1 uses bounded, deterministic CBOR. Authenticate the entire public
  record header as associated data: format version, algorithm suite, volume
  UUID, generation, record ID, RP ID, credential ID, credential public key,
  extension salt and nonce. Store ciphertext and tag alongside it. Bind to
  the array, not a disk name, member identifier or boot order. Read the
  expected UUID independently from softraid. Reject duplicate fields or IDs,
  unknown versions, invalid lengths, excessive nesting and trailing data
  before use. Limit a manifest to 64 KiB and four records to allow rotation.
- Public metadata is untrusted. Do not store usernames, PINs, PIN tokens,
  extension outputs, plaintext passphrases or derived keys on the ESP.
  Never pass secrets through command lines, EFI variables, keyboard injection,
  logs or boot arguments. Clear transient secrets on success and all exits,
  preserving only the existing OpenBSD kernel handoff material.

## Enrollment and maintenance

### First enrollment on an existing mirror

1. Require a healthy mirror, a verified independent data backup, trusted
   recovery media and a successful stock unlock with the current passphrase.
   Identify both ESPs and the array UUID. Stop if either member is absent.
2. Set a FIDO2 PIN on each key using trusted userspace tools if needed.
   Explain that the PIN is shared with that key's other FIDO applications.
   Check both keys for supported algorithms, PIN/UV, presence, credential
   protection and `hmac-secret`. Never reset an existing authenticator.
3. Require explicit acknowledgement of permanent lockout risk. Generate
   the internal secret in memory. Enroll A, remove it, then enroll B and
   optionally C. Distinct credentials do not prove distinct devices:
   require a physical swap and test each with all others put away.
4. Stage the verified loader and manifest on both ESPs and back up the
   manifest offline. Read back every copy. Test each key with fresh PIN
   verification and touch against the staged records. Require a byte-exact
   match in memory. Prove rescue media can unwrap the offline records
   without either ESP. Abort before changing softraid if any check fails.
5. Change the array passphrase once, not once per member, through a tested
   OpenBSD interface that accepts the secret privately in memory. Never
   edit softraid metadata directly. Keep the staged records available
   across the change. If interrupted, determine whether the original
   configuration or the staged one is active before retrying. Never create
   a plaintext rescue copy. Stop deployment if safe handoff is unavailable.
6. Verify the original passphrase no longer unlocks current metadata. Test
   cold boots with each key alone and a rescue boot from the offline copy.
   Do not declare enrollment complete until all succeed.

### Add, replace or retire a key

Require local administrator authorization and a fresh PIN-and-touch unlock
with an enrolled key. A mounted filesystem alone is not proof. Add a new
independent record and test it before retiring a
working one. Adding a key does not change the disk passphrase. A normal PIN
change should preserve access; verify it. A FIDO reset destroys access via
that key. Re-enroll it as a new device using another unlock path.

**Lost key:** boot with the spare and enroll a replacement. Generate a new
internal secret and rewrap it for every retained key using fresh assertions.
Require at least two tested keys. Repeat the staging, offline backup and
verification steps before rotating softraid. Omit the lost record.
Removing a record alone does not revoke saved copies.
A passphrase change may leave the underlying data key unchanged. If old
softraid metadata and an unlock secret may have been copied, migrate to a
freshly encrypted volume with new data keys. Neither procedure protects
previously copied plaintext.

### Rescue without a bypass

Refresh and verify offline manifest copies after every change. Store the
complete records, including non-discoverable credential IDs, salts and tags.
Keep trusted rescue media independently bootable and test it periodically.
Neither the media nor the manifest alone grants access.

If both ESPs fail, boot verified rescue media, match the offline manifest
to the array UUID and current generation, then authenticate with any matching
key, PIN and touch. Confirm softraid unlock before repairing either ESP.
Never automatically fall back to stale records. Without TPM binding the same
procedure can run on compatible replacement hardware.

Losing all keys, resetting them, permanently blocking all PINs, or losing
all matching records leaves no unlock path after shutdown. If still mounted,
back up data immediately. Otherwise restore the independent data backup
onto a newly provisioned volume.

### Mirror, updates and removal

The ESPs are separate, not replicated by softraid. Each must boot with
either key when the other disk is absent. Stage a new manifest generation
beside the last good one, flush, read back and verify both ESPs before
activation. Never mix generations or automatically try retired records.
On inconsistent state offer explicit recovery and repair from trusted
userspace. Generation numbers detect drift, not malicious rollback.

After disk replacement, repair the ESP from a verified current copy and
repeat degraded boot tests. After an OS upgrade or `installboot`, verify
both EFI paths and rescue media. Reject changes that leave fewer than two
independently tested keys in key-only mode.
Leaving key-only mode requires a separate, explicit administrator migration
with fresh key authentication. Set and test a new owner-chosen passphrase
under stock boot before removing the loader or records. Never reveal the
old internal secret.

## Trust boundary and delivery gates

The design protects a powered-off laptop against disk theft, including theft
with a key whose PIN is unknown. It does not protect a running machine or
a compromised enrollment host. A substituted loader can capture the PIN
and unwrapped secret. Record authentication alone cannot prevent this.

Normal and rescue paths assume trusted firmware and boot media. Secure Boot
is optional. Physical tampering with the boot chain (an evil maid attack)
and TPM binding are outside the current scope.

The current project confines OpenBSD patches to the installer. Prototype
as a separately built, opt-in EFI artifact on removable media, not a change
to the distribution patch stack. Integrate at the softraid passphrase input
inside the experimental loader. Merely starting the stock loader after a
FIDO check cannot unlock the disk. Shipping a loader fork requires explicit
project approval, a maintainer and review against each pinned release.

Before touching production disks, demonstrate on disposable media:

- UEFI access to the FIDO HID interface on the target laptop, a trustworthy
  preboot random source, masked PIN input, bounded USB timeouts and a viable
  freestanding CTAP and crypto library build. No userspace daemon is present.
- A selection flow that works with either key, distinct salts and different
  PINs, without duplicated PIN submissions. Measure actual touches and
  prompts. Resolve and freeze the wire format with cross-implementation
  test vectors before persisting real credentials.
- Stable array identity, private passphrase handoff, key-only rescue and
  tested interruption handling across degraded boot, rebuild, rotation and
  upgrades. If any gate fails, do not convert the production volume.

## Acceptance tests

Run on native amd64. Extend the existing `mirror` scenario for disposable
volumes and use real hardware for firmware, touch and PIN behavior. Use test
keys only for destructive cases. No test should log secrets.

| Case | Required result |
| --- | --- |
| A only, B only, neither disk missing | Both keys independently boot the same root offline |
| Each disk alone, each key alone | All four degraded combinations boot the intended array |
| Missing, unrelated or multiple keys | No unlock, PIN broadcast or passphrase fallback |
| Wrong PIN, no touch, unplug, timeout, blocked PIN | No unlock or automatic PIN retry; next attempt starts clean |
| Missing UV or UP, replayed assertion, wrong RP or volume | Reject before supplying a passphrase |
| Corrupt header, tag, salt, credential ID or oversized manifest | Fail safely without a crash or downgrade |
| Both ESPs erased | Verified rescue media and offline records work with either key, PIN and touch |
| All keys absent or blocked, offline records present | Neither normal nor rescue boot unlocks |
| All matching records lost | Keys alone cannot unlock; independent data restore succeeds |
| Interrupted enrollment, rotation or ESP update | Pre-change or staged state remains usable without exporting secrets |
| Secure Boot disabled | Normal and rescue paths still require a verified YubiKey assertion |
| Enrollment and rotation | No internal secret in output, logs, persistent files or crash dumps |
| Lost A, rotate with B and C | B and C work; A's old wrapper cannot unlock current metadata |
| FIDO PIN change, then test-key reset | PIN change preserves access; reset requires re-enrollment |
| Disk replacement or OS upgrade | Both keys and verified rescue still work |
| Explicit migration out of key-only mode | Stock boot works with the newly chosen passphrase before cleanup |
