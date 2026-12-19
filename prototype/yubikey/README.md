# YubiKey unlock prototype

This is a userspace experiment for the [laptop unlock proposal](../../YUBIKEY-UNLOCK.md).
It can enroll test credentials on real keys. It cannot change a disk
passphrase or boot a laptop. Do not use these records for real secrets.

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

Still required: manifest rotation and mirrored storage,
independent test vectors, EFI entropy and USB support, verified boot,
softraid integration and tested rescue media. The host RNG dependency is
not a verified firmware entropy source.
