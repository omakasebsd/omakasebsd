# OmakaseBoot probe

Standalone unsigned amd64 UEFI diagnostic. This is not a bootloader or an attestation mechanism. It never requests a PIN, reads credentials, unlocks a disk, writes EFI variables or issues a TPM command other than PCR_Read. Firmware may measure launching the probe itself, so its PCRs are not a baseline for a normal boot.

## Build on OpenBSD/amd64

Use Rust with matching library sources and LLVM 22 as in the [EFI build guide](../yubikey/efi/README.md). Set `RUST_LIBRARY_SRC` to the matching Rust `library` directory if it is not in the sysroot or the sibling YubiKey tools cache. Run `sh build.sh` here. It runs host tests, checks the EFI machine and subsystem and emits `target/omakaseboot-probe.efi` and `target/probe.img` (32 MiB FAT16). Only the standalone diagnostic is included in the image.

The overview and PCR pages use the YubiKey unlock screen's white-on-black font. The probe scales each page to fit the current resolution and keeps the rows left-aligned. It falls back to the firmware text console if graphics are unavailable or the page is too large.

## Hardware check

On dedicated removable FAT media, place the standalone executable at `EFI/BOOT/BOOTX64.EFI` without replacing an existing file. Do not use the internal EFI partition. If Secure Boot enforces signatures, use a trusted signing process; do not disable it to test enforcement. Connect the YubiKey and choose the removable device from the one-time UEFI boot menu.

Photograph the overview and `U` pages. Enter advances, `R` rescans and Esc exits to firmware. Nothing is saved. Firmware may continue its normal boot sequence after exit.

- `U` lists the USB interfaces visible to UEFI, six per page, even without a TPM. Compare with `usbdevs` in OpenBSD. For the YubiKey `1050:0407`, look for interface 1, class `03/00/00`, and the FIDO endpoints. OUT `00` means no interrupt output endpoint. If the key is missing, try a direct port before power-on. If it is present, distinguish a rejected interface from an INIT or GetInfo failure on the overview.
- The overview checks whether PK, KEK, db and dbx are populated, not which keys they contain. It compares two 32-byte RNG samples for zero or repeated output, not entropy quality. A passing software SHA256 test means hashing is available without firmware Hash or Hash2 services.
- The probe reads SHA256 PCRs 0, 2, 4 and 7 when active. `OK` means a nonzero digest was returned, not that the boot is trusted. `P` displays PCRs 0 through 23, eight at a time per supported active bank. Check event log availability and truncation separately.

A missing protocol or failed USB transfer does not prove the hardware lacks the feature. FIDO discovery depends on firmware exposing USB I/O and supporting synchronous interrupt input. The probe does not replay the log, certify firmware integrity or verify that custom key enrollment is allowed.
