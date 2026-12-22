# OmakaseBoot probe

Standalone unsigned amd64 UEFI diagnostic. This is not a bootloader or an attestation mechanism. It never requests a PIN, reads credentials, unlocks a disk, writes EFI variables or issues a TPM command other than PCR_Read. Firmware may measure launching the probe itself, so its PCRs are not a baseline for a normal boot.

## Build on OpenBSD/amd64

Use Rust with matching library sources and LLVM 22 as in the [EFI build guide](../yubikey/efi/README.md). Set `RUST_LIBRARY_SRC` to the matching Rust `library` directory if it is not in the sysroot or the sibling YubiKey tools cache. Run `sh build.sh` here. It runs host tests, checks the EFI machine and subsystem and emits `target/omakaseboot-probe.efi` and `target/probe.img` (32 MiB FAT16). Only the standalone diagnostic is included in the image.

The overview and PCR pages use the YubiKey unlock screen's white-on-black font. The probe scales each page to fit the current resolution and keeps the rows left-aligned. It falls back to the firmware text console if graphics are unavailable or the page is too large.

## Hardware check

On dedicated removable FAT media, place the standalone executable at `EFI/BOOT/BOOTX64.EFI` without replacing an existing file. Do not use the internal EFI partition. If Secure Boot enforces signatures, use a trusted signing process; do not disable it to test enforcement. Connect the YubiKey and choose the removable device from the one-time UEFI boot menu.

The overview shows firmware variables, protocol availability, FIDO GetInfo results, TPM capabilities and event log access. `P` reads PCRs 0 through 23, eight at a time per active supported bank. Enter advances, `R` rescans and Esc exits to firmware. Photograph the results if needed; nothing is saved. The firmware may continue its normal boot sequence after exit.

A missing protocol or failed USB transfer does not prove the hardware lacks the feature. FIDO discovery depends on firmware exposing USB I/O and supporting synchronous interrupt input. The probe does not replay the log, certify firmware integrity or verify that custom key enrollment is allowed.
