# USB preflight for amd64 UEFI

This unsigned diagnostic checks whether this laptop's firmware exposes the
YubiKey FIDO interface, provides an RNG nonce and can exchange a CTAPHID
INIT packet followed by read-only CTAP2 `authenticatorGetInfo` and
`authenticatorClientPIN` (`getPINRetries` and `getKeyAgreement`) requests.
It validates the protocol 2 P-256 public key without deriving a shared
secret or authenticating the device. It never asks for a
PIN, loads records, creates credentials, writes disks or boots OpenBSD. A pass
does not establish entropy quality, verified boot or disk unlock support.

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

## Hardware result

On 2026-12-19 the original text-mode probe found the `1050:0407` FIDO
interface, obtained a UEFI RNG nonce and established a CTAP2 channel on
one laptop. The follow-up boot test passed through GetInfo after adding
support for processing keepalives. The next boot passed the retry query.
The masked keyboard and optional touch tests also passed. The protocol 2
public key check still needs hardware verification.

## Hardware test

Use a dedicated disposable FAT USB drive with no existing bootloader. Copy
the standalone binary to `EFI/BOOT/BOOTX64.EFI` on that drive, not the
internal EFI partitions. Do not overwrite an existing file or disable Secure
Boot. If firmware requires signatures, use a trusted signing process first.
Do not put the test records or other secrets on the diagnostic drive.

1. Boot the diagnostic USB drive from the one-time firmware menu without
   a YubiKey. At `Insert your YubiKey`, insert one key. The probe rescans
   every 250 ms. If firmware does not expose newly inserted devices, press
   Esc and try again with the key attached before power-on.
2. Record the displayed result. Esc returns to firmware. A pass
   requires a matching nonce, non-reserved channel and CBOR capability bit.
   `Key capabilities confirmed` means the key also advertised FIDO2, ES256,
   `hmac-secret`, `credProtect`, PIN/UV protocol 2 and a configured client
   PIN with no forced change. Expect `PASS. P256 public key valid` and
   the same remaining retry count reported by
   `keytest status` in OpenBSD. The query does not submit a PIN or consume
   a retry. A temporary block requires reinsertion; at zero retries, use
   another key. Do not deliberately block a key for this test.
3. At `PASS`, press A for the combined test. Type `0000`, press Enter and
   touch the flashing key. Never enter a real PIN. After keyboard input the
   probe rescans, repeats the full preflight, requests touch and checks that
   the retry count did not change. Expect `All checks passed`. Swap keys,
   press R to rescan and repeat with A. No reboot is required if firmware
   supports hotplug. Esc at the results screen returns to firmware.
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
interface or reset the USB bus. Boot firmware that does not expose USB I/O
or an RNG protocol is an unresolved platform dependency, not a bad PIN.
