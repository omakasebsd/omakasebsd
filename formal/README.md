# TLA+ model of the installer

`Installer.tla` models the question and answer flow of the OmakaseBSD
installer and the secrets it handles. It is a small state machine, not a
model of shell text processing or the OpenBSD installer's package and disk
code.

## What it models

- The interactive front-end asks for the profile, network (including a WPA
  passphrase), SSH key, unlock mode, user password, root password and disk or
  `/data` passphrase.
- The three unlock modes: `console` (encrypted root disk), `ssh` (encrypted
  `/data`) and `yubikey` (no disk passphrase).
- Writing `/auto_install.conf` with the response keys the installer expects.
- Replaying the response file in autoinstall, the answer log and `ai.log`.
- Cleanup after installation and the mail sent to root.

The invariants in `Installer.tla` check that:

- every required secret role is asked separately, and the values are distinct;
- the response file contains exactly the required keys and values for the
  chosen profile, unlock mode, SSH key and Wi-Fi choice;
- secrets never appear in `ai.log`, the answer log, the mail or plaintext on
  the installed system;
- the response file and answer log are removed when installation finishes.

`InstallerLegacy.cfg` models the old behaviour, with one shared password and
the response answers mailed to root. It is expected to fail the invariants;
`Installer.cfg` is the current design and should pass.

## Running TLC

On OpenBSD, with the JDK and `tla2tools.jar`:

    formal/run.sh Installer.cfg

or directly:

    cd formal
    java -XX:+UseParallelGC -cp ../work/tla2tools.jar \
        tlc2.TLC -config Installer.cfg Installer.tla

`tla2tools.jar` is from the TLA+ tools release. On OpenBSD 8.0, OpenJDK 17
needs `-XX:+UseParallelGC`; TLC also writes `states/` in the current
directory.
