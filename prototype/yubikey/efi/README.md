# YubiKey authentication and softraid unlock for amd64 UEFI

The default build is a diagnostic. The separate [opt-in boot build](#opt-in-boot-build)
requires a matching OpenBSD loader and volume-bound records.

The unsigned diagnostic checks whether this laptop exposes the YubiKey
FIDO interface, provides a random nonce and can exchange a CTAPHID
INIT packet followed by read-only CTAP2 `authenticatorGetInfo` and
`authenticatorClientPIN` (`getPINRetries` and `getKeyAgreement`) requests.
It validates the protocol 2 P-256 public key and requests two 32-byte
random samples. It rejects all-zero or identical samples before using
the second as an ephemeral private key. It derives HMAC and AES keys using
ECDH and HKDF-SHA-256. Preflight and the A, B, M and T diagnostics never
submit a PIN. Only U and D request a real PIN. The application does not
create credentials, write disks, mount filesystems or boot OpenBSD. A pass
does not establish entropy quality or a trusted boot chain.

## Build on OpenBSD/amd64

Use Rust 1.98.1, matching Rust library sources and LLVM 22's `lld-link`.
The script builds `core` for UEFI with Cargo's unstable build-std feature.
It looks for sources in the compiler sysroot, then in the local cache below.
To populate the cache without installing packages, run from `prototype/yubikey`:

```sh
mkdir -p target/efi-tools
PKG_CACHE="$PWD/target/efi-tools" pkg_add -n rust-src
/bin/tar xzf target/efi-tools/rust-src-1.98.1.tgz -C target/efi-tools lib/rustlib/src/rust/library
sh efi/build.sh
```

Alternatively set `RUST_LIBRARY_SRC` to the matching `library` directory
and `CARGO_TARGET_X86_64_UNKNOWN_UEFI_LINKER` to the COFF linker. The build
checks the PE machine and subsystem and creates `efi/target/probe.img`,
a 32 MiB FAT16 removable-media filesystem containing only the diagnostic
at `EFI/BOOT/BOOTX64.EFI`. The standalone binary is at
`efi/target/x86_64-unknown-uefi/release/unlock-efi.efi`.

## Opt-in boot build

Run `sh efi/build.sh production` from `prototype/yubikey` to enable the
`production` Cargo feature. This writes `efi/target/BOOTX64.EFI`, not a
bootable disk image. The Cargo release binary reflects the most recent
build of either mode. The feature name selects a boot path, not a claim
of hardware validation. Use disposable media until end-to-end tests pass.

Each trusted ESP needs these three files together in `EFI/BOOT`:

- `BOOTX64.EFI`: the opt-in build above.
- `KEYS.CBR`: a generation-one pair for the intended softraid array.
- `OPENBSD.EFI`: the **custom key-only loader**, never stock OpenBSD.

The application reads the pair from its own filesystem and matches it to
native v6 CRYPTO or RAID 1C metadata. It reads the primary GPT through
whole-disk Block I/O, verifies the header and entry checksums and locates
OpenBSD without requiring the firmware's Partition Info protocol.
It accepts either surviving mirror member but rejects duplicate or
inconsistent members. It loads the child from the same device before
asking for a PIN. Connect one enrolled key, enter its PIN once and touch.
The same two-ID assertion and disk checks described under U and D run
without a diagnostic menu. R starts a fresh attempt after failure. There
is no passphrase prompt, automatic PIN retry or alternate loader.

After verification the parent sets exactly 80 writable bytes of binary
`LoadOptions`: 16 raw array UUID bytes in on-disk order, then the 64
lowercase ASCII hex bytes without a terminator. No EFI variable or shell
command line is used. The custom loader must consume and immediately wipe
the original buffer, check the UUID again and refuse fallback. `StartImage`
does not return on successful boot; on return the parent wipes the buffer
and treats even a success status as a failed boot. Firmware and both EFI
images must be trusted: the parent checks the loader's SHA-256 against the
digest compiled into `BOOTX64.EFI` at build time, but neither image is signed.

## Hardware result

On 2026-12-19 the original text-mode probe found the `1050:0407` FIDO
interface, obtained a UEFI RNG nonce and established a CTAP2 channel on
one laptop. The follow-up boot test passed through GetInfo after adding
support for processing keepalives. The next boot passed the retry query.
The combined masked keyboard, protocol 2 public key, touch and unchanged
retry count checks passed. Local ECDH and key derivation are the next
hardware check.

## Hardware test

Use a dedicated disposable FAT USB drive with no existing bootloader. Copy
the standalone binary to `EFI/BOOT/BOOTX64.EFI` on that drive, not the
internal EFI partitions. Do not overwrite an existing file. If firmware
requires signatures, use a trusted signing process first.
Keep production records and plaintext secrets off this drive.

For the enrollment path, copy only the disposable `target/pair.cbor` made
by [keytest pair](../README.md#automatic-selection-with-two-keys) to the
root of the diagnostic drive as `PAIR.CBOR`. The build does not include it.
Expect `Pair loaded` and `PASS. Assertion inputs prepared`. Press B as
below. Both runs use the same records. R reloads the file. A missing file
selects USB diagnostics only; a malformed or unreadable file stops preflight.

EFI uses the userspace pair decoder and validates both P-256 public keys.
It prepares a fresh challenge, both credential IDs and the protocol 2
`hmac-secret` input with AES-256-CBC and HMAC-SHA-256. It checks the request
size against the key's message limit, reserving room for PIN authorization.
The records are untrusted until authenticated.

## Authenticated tests on disposable media

The build is unsigned. U and D do not require Secure Boot or change firmware
settings. Use trusted boot media, a dedicated test key and no production
secrets. A modified loader could capture the PIN and unwrapped secret.

- **U** verifies a record without accessing softraid. At `Security key PIN`,
  enter the attached test key's actual PIN (4 to 63 printable ASCII characters,
  input hidden), press Enter once, then touch the key. Expect `Test secret
  unwrapped`. Swap keys, rescan with R and repeat U. Do not guess a PIN:
  a wrong entry costs a retry. There is no automatic retry or fallback.
- **D** requires a [volume-bound pair](../README.md#disposable-softraid-exercise-openbsd-80amd64-only)
  as `PAIR.CBOR` and the matching disposable disk exposed via UEFI Block I/O
  with an OpenBSD GPT partition and disklabel. The synthetic enrollment pair
  cannot unlock a disk. The probe matches the native v6 CRYPTO or RAID 1C
  UUID and checks metadata before PIN entry. It derives the bcrypt mask key,
  decrypts the AES-wrapped sector keys and verifies the native HMAC-SHA1
  check. It then decrypts the first two 512-byte sectors with AES-XTS and
  looks for a checksummed OpenBSD disklabel or an OpenBSD or protective MBR
  entry. An unpartitioned test volume can pass the key check but report an
  unknown layout. `Softraid sectors decrypted` means the read succeeded and
  keys were discarded, not that a volume remains attached. XTS does not
  authenticate sector contents. The stock OpenBSD loader cannot inherit
  this application's unlock state.

Both actions perform one RP-scoped protocol 2 PIN token request and one
assertion with both IDs and salts. EFI checks the returned credential ID,
RP hash, presence and verification flags, ES256 signature over authenticator
data and the fresh challenge, then decrypts the signed extension and opens
only the selected generation-one wrapper. Unknown or malformed responses
stop the attempt. Esc cancels; use R to refresh retry state. The last PIN
attempt is reserved. These paths still need real hardware validation.

## PIN-free diagnostics

1. Boot the diagnostic USB drive from the one-time firmware menu without
   a YubiKey. At `Insert your YubiKey`, insert one key. The probe rescans
   every 250 ms. If firmware does not expose newly inserted devices, press
   Esc and try again with the key attached before power-on.
2. Record the displayed result. Esc returns to firmware. A pass
   requires a matching nonce, non-reserved channel and CBOR capability bit.
   `Key capabilities confirmed` means the key also advertised FIDO2, ES256,
   `hmac-secret`, `credProtect`, PIN/UV protocol 2 and a configured client
   PIN with no forced change. If the key reports `maxCredentialCountInList`,
   it must allow both credential IDs in a single assertion request. An absent
   limit is inconclusive, not proof that both IDs work.
   Expect `PASS. Protocol two keys derived` and
   the same remaining retry count reported by
   `keytest status` in OpenBSD. The query does not submit a PIN or consume
   a retry. A temporary block requires reinsertion; at zero retries, use
   another key. Do not deliberately block a key for this test.
3. At `PASS`, press B for both keys. Type `0000`, press Enter and touch the
   flashing key. Never enter a real PIN. The probe checks ECDH and HKDF
   against known outputs, then runs preflight, touch and a retry count
   comparison for each key. Before touch, a 116-byte CTAPHID PING checks
   that two full USB reports round-trip in order with every byte intact.
   When prompted, remove the first key and wait
   for `Insert the second YubiKey` before inserting the backup. Touch it
   and expect `Both runs passed`. The probe observes removal, not identity:
   it cannot tell if you reinserted the same key. If hotplug is unavailable,
   boot separately with each key and press A for the single-key version.
   Expect `All checks passed`. Esc at the results screen returns to firmware.
4. To test the keyboard alone, press M at the results screen.
   Type two zeros, press Backspace, then Enter. Expect one X and no
   submission. Type three more zeros and press Enter. Expect `Keyboard
   test passed`. Esc cancels during entry. The test counts digits only;
   it neither stores their values nor sends them to the key.
5. Press T for touch without the keyboard exercise. The probe rescans for
   one key, repeats preflight and sends CTAP2.1 `authenticatorSelection`. Touch
   the flashing key and expect `Touch test passed`. This confirms presence,
   not identity or enrollment. No credentials or PIN are needed. Older keys
   may report `Selection not supported`. Repeat without touching: expect
   a timeout after 30 seconds or an earlier device timeout. On another run,
   press Esc while the key flashes and expect `Touch cancelled`. The probe
   sends a best-effort CTAPHID cancel on failure and never retries selection.
6. With two matching keys attached, press R and expect
   `Leave just one YubiKey connected`. Remove one to continue. Esc returns
   to firmware from either prompt. No CTAP command is sent until exactly one
   matching interface is visible. Remove the drive before normal boot.

The probe deliberately limits discovery to `1050:0407`, interface 1, with
one 64-byte interrupt endpoint per direction. It does not claim the keyboard
interface or reset the USB bus. Both the diagnostic and boot loader prefer
UEFI RNG. Only when that protocol is absent do they use CPU RDRAND, after
checking CPUID. Each 64-bit word gets up to ten attempts. Zero, all-ones
or consecutive identical words within a sample stop the attempt. A firmware
RNG error or lack of both sources stops unlock before PIN entry.
