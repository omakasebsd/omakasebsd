---
name: omakasebsd
description: >
  Understand and work with OmakaseBSD — what it is, where its repositories live, how it differs from
  stock OpenBSD and from Arch-based Omarchy, and how to administer, debug, update, or contribute to
  it. Triggers: OmakaseBSD, omakasebsd, omakase-update, pkg.omakasebsd.org, OpenBSD differences from
  Arch/Omarchy, doas vs sudo, rcctl vs systemctl, pkg_add, seatd, softraid encryption, or where
  OmakaseBSD code and ports live. For everyday administration (packages, services, network, sound,
  keyboard, users, doas) use the omakasebsd-admin skill; for desktop customization in ~/.config/,
  the omarchy skill.
---

# OmakaseBSD

[OmakaseBSD](https://omakasebsd.org) is an opinionated OpenBSD distribution inspired by [Omarchy](https://omarchy.org): OpenBSD served finished — encrypted by default, with out-of-the-box Wi-Fi, a preconfigured Hyprland + Quickshell desktop, and first-class support for AI coding agents.

- **Main repository:** https://github.com/omakasebsd/omakasebsd
- **Package repository:** http://pkg.omakasebsd.org (served from https://github.com/omakasebsd/pkg)
- **Website:** https://omakasebsd.org (source in `web/` of `omakasebsd/omakasebsd`)
- **Base OS:** Pinned to a single OpenBSD release (currently **OpenBSD 8.0**). The installer is for `amd64`; Try OmakaseBSD runs `arm64` in a VM on an Apple Silicon Mac. Packages are built for both: `amd64/` and `aarch64/` of the package repository.

> **Respect OpenBSD upstream policy:** OpenBSD does not accept AI-generated code. OmakaseBSD keeps all of its changes in its own thin patch stack, ports, and `site/` overlay — never send AI-generated patches upstream to OpenBSD.

---

## How OmakaseBSD Differs from Stock OpenBSD

OmakaseBSD is a **thin fork**: OpenBSD's kernel, `base`, `comp`, `x*`, and `game` sets ship unmodified so `syspatch(8)` and upstream `pkg_add(1)` continue to work. Divergences are confined to:

1. **Opinionated installer (`patches/` on `distrib/miniroot/` and `distrib/amd64/`, amd64 only):**
   - Asks only a few questions up front (keyboard layout, Wi-Fi network + password if ethernet has no link, username + password reused as disk passphrase, target disk if more than one, and erase confirmation), writes `/auto_install.conf`, and hands off to `autoinstall(8)`.
   - **Full-disk encryption by default** (`softraid` CRYPTO), or an encrypted mirror (`softraid` RAID 1C) when two disks of the same size are present.
   - **Bundled Wi-Fi firmware & offline install:** firmware is included on the install image, loaded in the ramdisk, and installed to the target; sets are on the image.

2. **Additional OpenBSD ports (`ports/`):**
   - Packages not in the OpenBSD ports tree (or newer than upstream): `hyprland` (0.57.2) and its ecosystem (`aquamarine`, `hyprutils`, `hyprlang`, `hyprcursor`, `hyprgraphics`, `hyprwire`, `hyprland-protocols`, `hyprwayland-scanner`, `glaze`), `quickshell`, `omarchy`, `crush`, `hermes-agent` and others; `ports/README.md` lists them.
   - Served from `http://pkg.omakasebsd.org/<release>/packages/<arch>/` (`amd64` and `aarch64`) and signed with OmakaseBSD's `signify(1)` key. Every port has an `aarch64` package except `net/signal-cli`, `sysutils/herdr` and `devel/biome`.

3. **System overlay (`site/`):**
   - `/etc/doas.conf` for privilege elevation (`doas(1)`).
   - `/usr/local/sbin/omakase-update` (the package `omakase-update`, from `ports/sysutils/omakase-update`) for updating base + packages:
     - Runs `syspatch` for OpenBSD base security patches.
     - Runs `fw_update` for the firmware that drivers load.
     - Runs `pkg_add -u` with `PKG_PATH='http://pkg.omakasebsd.org/%v/packages/%a/:installpath'` so OmakaseBSD packages take precedence over stock OpenBSD mirrors.

4. **Preconfigured Wayland desktop:**
   - `/etc/ttys` starts `/usr/local/libexec/omarchy/autologin <user>` on `ttyC0`, which launches `start-omarchy` with `OMARCHY_START_LOCKED=1` (`dbus-run-session -- start-hyprland`).
   - `seatd` is enabled via `rcctl` and the user belongs to `_seatd`.

5. **Coding agents (the `omarchy` package):**
   - This skill and `omakasebsd-admin` are in `/usr/local/share/omarchy/default/agents/skills/`, beside Omarchy's own skills, which are patched for OpenBSD. `omarchy-agent-skills-link` links them into `~/.agents/skills`, `~/.claude/skills`, `~/.codex/skills` and the other agents' directories, at every login and after each `omakase-update`.
   - Crush is the default agent. Its global instructions are `~/.config/crush/CRUSH.md` and its settings `~/.config/crush/crush.json`, copied from `/usr/local/share/omarchy/default/agents/crush/` unless the user has their own.
   - Which AI the agents use is the user's choice, under Setup > AI. Own API Key or Login (`omakasebsd-ai-setup key`) opens the agent's own provider choice: Ctrl+L in Crush, `hermes model` in Hermes; keys exported in `~/.profile` are seen by the desktop after the next login.
   - AI without an account: Setup > AI > Routstr over Lightning (`omakasebsd-ai-setup`, `--help` lists its commands) tops up a Routstr wallet (routstrd, `~/.routstrd`, API on 127.0.0.1:8008) over Lightning and writes the providers `routstr-confidential` (header `x-routstr-verify: confidential`: encrypted to the provider, or refused with 400 `no_confidential_provider`) and `routstr` (plain) into Crush's and Hermes' settings. `omakasebsd-ai-setup mode normal` or `confidential` switches both agents; `status`, `backup` and `refund` show the balance, back up the wallet and reclaim sats from nodes; `withdraw` sends sats out over Lightning, which cannot be undone: leave it to the user. Never print or copy the wallet's recovery phrase unless the user asks for it.

---

## How OmakaseBSD Differs from Linux Omarchy (Arch)

The desktop layer (`omarchy-*` CLI, Hyprland Lua config, Quickshell bar/dock/lockscreen, themes) is shared with Omarchy, but **the underlying OS is OpenBSD, not Arch Linux**. Do not assume Linux/Arch tooling exists:

| Area | Arch Linux Omarchy | OmakaseBSD (OpenBSD) |
| --- | --- | --- |
| **Privilege escalation** | `sudo` / `pkexec` | `doas` |
| **Packages** | `pacman`, `yay` / AUR | `pkg_add`, `pkg_info`, `pkg_delete`, `omakase-update` (no AUR) |
| **Init & services** | `systemd` (`systemctl`, `journalctl`) | `rc(8)` / `rcctl(8)`, logs in `/var/log/messages` & `/var/log/daemon` |
| **Session & seat** | `systemd-logind` + `uwsm` | `seatd` + `libseat` + `dbus-run-session -- start-hyprland` |
| **Device discovery** | Linux `udev` / `sysfs` | `libudev-openbsd` + `wscons` (`/dev/wskbd*`, `/dev/wsmouse*`, `/dev/dri/card0`) |
| **Swap & hibernation** | `swapon --show`, swapfiles, `zram` | `swapctl(8)` / `softraid` (GNU `swapon --*` flags are invalid on OpenBSD) |
| **Qt Quick rendering** | OpenGL/Vulkan via Wayland EGL | `QT_QUICK_BACKEND=software` (OpenBSD Mesa lacks Wayland EGL) |
| **Realtime scheduling** | `rtkit` | Disabled (`HYPRLAND_NO_RT=1`) |
| **Shell & coreutils** | `bash` + GNU coreutils | `ksh` / `sh` + BSD userland. In the desktop session `PATH` starts with `/usr/local/libexec/omarchy/compat`, GNU `ls`, `sed`, `grep`, `find`, `awk` and others under their plain names, for Omarchy's scripts; `/bin` and `/usr/bin` hold OpenBSD's. `bash` is `/usr/local/bin/bash`. |
| **Sandboxing** | namespaces / seccomp | `pledge(2)` and `unveil(2)` |

When using the `omarchy` skill on OmakaseBSD:
- End-user customization in `~/.config/` (Hyprland Lua configs, themes, Quickshell, hooks) works the same way.
- Ignore Arch-specific instructions such as `omarchy pkg aur add`, `pacman`, `systemctl`, or `uwsm` systemd units; use `pkg_add`, `rcctl`, and `doas` instead.
- Desktop session logs live in `~/.omarchy-session.log` and `$XDG_RUNTIME_DIR/hypr/*/hyprland.log` (where `XDG_RUNTIME_DIR=/tmp/run-$(id -u)`).

---

## Repository Layout (`omakasebsd/omakasebsd`)

```text
upstream.conf     Pinned OpenBSD release and bundled firmware list
upstream/         Release signing keys and signed SHA256.sig files
patches/          Installer patch stack applied on top of OpenBSD distrib/
scripts/          Host-side tooling (fetch, patch stack, ports build, pkg repo)
build/            Builds the install image inside an OpenBSD builder VM
ports/            OpenBSD ports added by OmakaseBSD (Hyprland stack, Omarchy, Crush, ...)
test/             Automated QEMU install, encrypted boot, and mirror tests
site/             Files overlaid onto the installed system (doas.conf)
web/              Static website source for omakasebsd.org
```

Key docs in the repo:
- `README.md` — Project overview, installer design, milestones
- `HACKING.md` — Patch stack workflow, building images, QEMU tests, package repo publishing
- `ports/README.md` — Port inventory, native ports build (`scripts/ports.sh`), and known gaps (e.g., monitor hotplug)

---

## Troubleshooting & Contributing

- **Session / Hyprland logs:** Check `~/.omarchy-session.log`. For verbose Hyprland/Aquamarine logs, set `hl.config({ debug = { enable_stdout_logs = true, disable_logs = false } })` in `~/.config/hypr/hyprland.lua` and run with `AQ_TRACE=1 HYPRLAND_TRACE=1`.
- **Seat / GPU permissions:** `Hyprland` requires `seatd` running (`rcctl check seatd`), user in `_seatd`, and read/write access to `/dev/dri/card0` (check `ls -la /dev/dri/` and `/etc/fbtab`).
- **Filing bugs & PRs:** Report OmakaseBSD-specific bugs (installer, ports, `site/` files, OpenBSD compatibility) at https://github.com/omakasebsd/omakasebsd/issues and submit PRs against `omakasebsd/omakasebsd`.
