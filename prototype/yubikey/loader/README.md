# Experimental second-stage OpenBSD loader

On native OpenBSD 8.0/amd64, with Rust installed, run from the repository root:

```sh
prototype/yubikey/loader/build.sh /path/to/8.0/sys.tar.gz
```

The archive defaults to `work/dl/8.0/sys.tar.gz`. The script checks the
committed signed release checksum, unpacks a clean temporary tree under
`work/loader`, and builds the amd64 EFI boot program there. It redirects six
imports in individual objects with llvm-objcopy and links one freestanding
Rust object. It does not patch OpenBSD sources or install anything. Only the
Rust crate containing the variadic console sink uses `RUSTC_BOOTSTRAP`.

The result is `work/loader/OPENBSD.EFI`. On **disposable test media only**,
place it at `\EFI\BOOT\OPENBSD.EFI` beside the parent `BOOTX64.EFI`, not in
place of that parent. The parent hashes the child against the loader digest compiled into it and loads the verified bytes from a buffer before passing secrets.
After LoadImage set the child's LoadedImage.LoadOptions to writable memory
containing 16 raw softraid UUID bytes followed by 64 lowercase hex ASCII bytes
(no terminator), LoadOptionsSize 80. Retain the allocation through StartImage;
wipe it on every return, including a firmware failure before the hook runs.

The hook runs after stock disk probing and before boot configuration. It
detaches the options, selects the matching bootable CRYPTO or RAID 1C volume
(online or degraded, sr0–sr9, bcrypt as in the parent), and calls libsa's
sr_crypto_unlock_volume. The redirected input consumes and clears each byte
once, then returns only newlines so any retry aborts. The hook wipes the
whole 80-byte handoff on success and rejection. Normal unlock calls from the
disk driver are disabled, as are the softraid prompt and idle wait. Failure
exits to the parent with EFI_ACCESS_DENIED. After success the normal boot
prompt remains; libsa device opens are restricted to that volume's `a`
partition. Stock key transfer to the kernel is unchanged.

The build checks the PE architecture, subsystem, hook calls and supported
relocations. A native fixture exercises the redirected libsa unlock against
synthetic metadata and checks returned keys, input rejection, retry termination
and wiping. It does **not** run firmware, probe a real disk, or boot a kernel.
This is not a verified boot chain. It inherits the stock metadata parser and
trusts the parent's independent disk checks. It does not disable stock rescue
media or change any on-disk credentials.
