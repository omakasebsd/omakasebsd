# YubiKey unlock prototype

See [YubiKey-only installation](../../YUBIKEY-UNLOCK.md) for the experimental
fresh-install path, EFI authenticator and OpenBSD loader. The installer-only
`keytest install` command creates a real encrypted volume and is destructive.
The exercises below are separate diagnostics. Use disposable disks and keys.

On OpenBSD/amd64 with Rust and the base system's libfido2, run here:

```sh
cargo test --locked
cargo run --locked --bin probe -- /dev/fido/0
```

The Rust probe calls the system libfido2 API to read authenticator
capabilities. It does not request a PIN, enumerate credentials or write
settings. Exit 0 means all advertised prerequisites passed, 1 means usage
or device error, and 2 means a prerequisite is missing. A successful probe
does not prove PIN verification, touch or preboot USB operation.

The `no_std` Rust library generates an internal disk secret and wraps it
once per credential. Tests substitute independent random-looking test inputs
for verified `hmac-secret` outputs. No hardware is needed for the tests.
Each record is a deterministic CBOR array of header bytes, ciphertext and
tag. The authenticated header binds version, suite, volume, generation,
record ID, provisional RP ID, credential ID, raw ES256 public key, salt,
nonce and COSE algorithm. The encoding and RP ID are not frozen.

## Hardware exercise

Use one attached key at a time. Run `cargo build --locked` here. Replace
`/dev/fido/0` if needed. The status command reads retry state without
submitting a PIN. Only run `setup-pin` if there is no PIN and you want to
set one for all FIDO applications on this device. It requires confirmation
and cannot reset or change an existing PIN. Never enter a PIN in chat.

```sh
./target/debug/keytest status /dev/fido/0
./target/debug/keytest setup-pin /dev/fido/0
```

Start with the primary attached. These files are disposable: `cargo clean`
removes them. The commands never overwrite existing records.

```sh
./target/debug/keytest enroll /dev/fido/0 target/primary.cbor
./target/debug/keytest verify /dev/fido/0 target/primary.cbor
./target/debug/keytest backup /dev/fido/0 target/primary.cbor target/backup.cbor
./target/debug/keytest verify /dev/fido/0 target/backup.cbor
```

`backup` first authenticates the primary, then prompts for a physical swap.
Use the same port. If needed, it offers first-time PIN setup on the backup.
It excludes the primary credential during creation and wraps the original
random test secret for the second key. Leave the backup attached for the
last command. A wrong PIN consumes a device retry. Stop and check which key
is connected rather than guessing. The utility does not retry failed PINs.

The CLI locks process memory and disables core dumps. It verifies signed
assertions and checks presence and verification flags before unwrapping.
It does not validate manufacturer trust or independently establish the
volume UUID: this exercise uses a synthetic volume and one file per key.

## Automatic selection with two keys

```sh
./target/debug/keytest pair target/primary.cbor target/backup.cbor target/pair.cbor
./target/debug/keytest unlock /dev/fido/0 target/pair.cbor
```

Run `unlock` once with each key alone. The same command works for both.
The CLI briefly retries opening the device after a swap, never a PIN.
A single CTAP assertion carries both credential IDs and both salts. The
returned ID selects the verification key and corresponding 32-byte half
of the authenticated 64-byte output. Missing or unexpected IDs fail closed.
There is no fallback to trying each record. This requires two-salt support.

The version 1 pair is a bounded canonical CBOR array containing version 1
and two encoded records as byte strings. Packaging checks structure, shared
volume and generation, and distinct identifiers, keys and salts. It does
not authenticate the set or prevent rollback. Only the selected record is
authenticated at unlock. Verify both keys before relying on a test pair.

## Disposable softraid exercise (OpenBSD 8.0/amd64 only)

Use an isolated test host with exclusive control of the image, disklabel,
virtual disk mapping and controller. Use a trusted build and trusted record
paths. The example assumes a **pre-existing, disposable** single-member
CRYPTO volume on a RAID partition of at most 1 GiB with 512-byte sectors.
Only `/dev/vnd0a` through `/dev/vnd3a` are accepted. The raw character device
number is checked; no arbitrary block device path is forwarded. Use native
v6 metadata with one AES-XTS-256 crypto option and bcrypt PBKDF (16–1024
rounds). Mirrors, key disks, boot volumes and production disks are out of scope.

Run with access to the devices. `enroll-vnd` reads the existing test
passphrase (exactly 64 lowercase hex characters) once on a local terminal
without echo. It checks the native encrypted key material before creating
a credential, then binds the record to the actual array UUID. The original
passphrase still works; this is **not** key-only custody. Never put the
passphrase in an argument, environment variable, file or chat.

```sh
./target/debug/keytest enroll-vnd /dev/fido/0 target/vnd-primary.cbor /dev/vnd0a
./target/debug/keytest backup /dev/fido/0 target/vnd-primary.cbor target/vnd-backup.cbor
./target/debug/keytest pair target/vnd-primary.cbor target/vnd-backup.cbor target/vnd-pair.cbor
./target/debug/keytest verify-vnd /dev/fido/0 target/vnd-pair.cbor /dev/vnd0a
```

Repeat `verify-vnd` with each key alone. It checks generation 1 and the
independent array UUID before PIN entry, authenticates the selected record,
then repeats the native bcrypt, AES-ECB and HMAC-SHA1 key check in memory.
Neither enrollment nor verification assembles or writes to the volume.
The native metadata checksums detect damage, not malicious replacements.
OpenBSD 8.0 `sr_meta_init` hashes only the first 16 bytes of the chunk;
the UUID and sizes are checked separately. Renamed chunks with stale
checksums are rejected.

**Assembly is not read-only.** Only for a detached test image that already
has zero volume flags, with no other writer or reconfiguration possible:

```sh
./target/debug/keytest unlock-vnd /dev/fido/0 target/vnd-pair.cbor /dev/vnd0a
```

This repeats verification and re-reads metadata before submitting only the
mask key to `softraid0`. The kernel updates normal assembly metadata and
leaves the unlocked device attached. No filesystem is mounted. Check the
controller state after any error before retrying. The read and ioctl are
not atomic; do not use a shared or untrusted image.

OpenBSD 8.0 shares `BIOCCREATERAID` between creation and assembly. With
`NODEV` and only `BIOC_SCDEVT`, `sr_crypto_meta_create` refuses new
passphrase volumes. But assembly with those flags would clear an existing
`noautoassemble` bit. `unlock-vnd` therefore refuses such volumes before
PIN entry, **including normally detached `bioctl` test volumes**. Use
`verify-vnd` instead; do not edit metadata or change flags for this test.
A general assembly-only interface preserving that bit is still needed.

Still required: manifest rotation and mirrored storage, independent test
vectors, firmware integration and tested rescue media.
The host RNG dependency is not a verified firmware entropy source.
