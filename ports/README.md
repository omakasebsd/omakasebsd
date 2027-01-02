# Ports

OpenBSD ports that OmakaseBSD needs and the OpenBSD ports tree does not have,
or has in an older version. So far that is Hyprland with the libraries it is
built from, a newer Crush, our updater, our defaults for Firefox, the
Zakura and Zebra Zcash nodes, the Zingod, Zinder and Ztreamer indexers,
Hermes Agent and its prompt-injection firewall, Forgejo, Biome, Flare,
signal-cli, Herdr, YubiKey Manager and the Routstr client with the helpers
of its confidential requests.

| Port | Version | What it is |
| --- | --- | --- |
| `devel/glaze` | 7.2.0 | JSON library, header only, build dependency |
| `wayland/hyprwayland-scanner` | 0.4.6 | protocol code generator, build dependency |
| `wayland/hyprland-protocols` | 0.8.0 | protocol definitions, build dependency |
| `wayland/hyprutils` | 0.14.5 | shared utility library |
| `wayland/hyprlang` | 0.6.8 | configuration language library |
| `wayland/hyprcursor` | 0.1.14 | cursor themes |
| `wayland/hyprgraphics` | 0.8.0 | image loading |
| `wayland/hyprwire` | 0.3.1 | IPC library used by `hyprctl` |
| `wayland/aquamarine` | 0.16.0 | backend: DRM/KMS, libinput, libseat |
| `wayland/hyprtoolkit` | 0.8.0 | GUI toolkit for Hyprland's own programs |
| `wayland/hyprland-guiutils` | 0.2.2 | Hyprland's dialogs (`hyprland-dialog`) and `hyprland-run` |
| `wayland/hyprland` | 0.57.2 | the compositor |
| `wayland/hyprpicker` | 0.4.8 | color picker (Omarchy's Capture > Color), not bundled |
| `wayland/hyprsunset` | 0.4.0 | blue light filter (Omarchy's nightlight), not bundled |
| `net/localsend-cli` | 1.19.1 | LocalSend, the official command line program (Omarchy's Share and Receive), not bundled |
| `net/localsend-gui` | 0.1.2 | small LocalSend app in Rust, drawn on the CPU (Omarchy's Share and Receive), not bundled |
| `sysutils/omakase-update` | 1.1 | `omakase-update`: base patches with syspatch, firmware with fw_update, then packages, ours first |
| `wayland/quickshell` | 0.3.2pl7 | toolkit Omarchy's shell (bar, launcher, menus) is written in |
| `wayland/omarchy` | 4.0.0alpha0 | the Omarchy desktop: Hyprland configuration, shell, themes |
| `devel/crush` | 1.2.1 | coding agent for the terminal |
| `www/omakasebsd-firefox` | 1.0 | Firefox defaults: uBlock Origin 1.78.2, default preferences |
| `net/zakura` | 1.11.0 | Zcash full node (`zakurad`) |
| `net/zebrad` | 8.0.1 | Zcash Foundation's full node (Zebra), not bundled |
| `net/zingod` | 1.3.0 | Zcash light wallet indexer, follows `zakurad` |
| `net/zinder` | 0.44.0 | Zcash indexer for wallets and block explorers, not bundled |
| `net/ztreamer` | 0.4.4pre20261218 | Zcash light wallet server with embedded or remote Zakura, not bundled |
| `devel/hermes-agent` | 1.1.0 | AI agent for the terminal, from Nous Research |
| `devel/hermes-firewall` | 0.6.2 | prompt-injection firewall plugin for Hermes Agent, not bundled |
| `www/forgejo` | 15.0.15 | self-hosted Git forge, not bundled |
| `devel/biome` | 2.6.12 | formatter, linter and language server for web projects, not bundled |
| `net/flare-messenger` | 0.23.3 | unofficial Signal desktop client, bundled in place of OpenBSD 8.0's 0.20.3 |
| `net/signal-cli` | 0.14.11 | unofficial Signal command line client, amd64 only, not bundled |
| `sysutils/herdr` | 0.9.5 | terminal workspace manager for coding agents, amd64 only, not bundled |
| `security/yubico/yubikey-manager` | 5.9.1p0 | `ykman` with OpenBSD USB OTP support, not bundled |
| `security/routstr-confidential-provers` | 0.1.0.20261224 | `cu-prover` and `cu-2pc` for routstrd's confidential requests (protocol 3, `split-public-3`), not bundled |
| `net/routstrd` | 0.6.3p1 | Routstr client: pay-per-request AI over Cashu, with the confidential mode, on Node.js, not bundled |

`hyprpicker`, `hyprsunset`, `localsend-cli`, `localsend-gui` and `herdr`
are not bundled with the install image or the Try image. The desktop
installs hyprpicker, hyprsunset, localsend-gui and, on amd64, herdr on
first use, and routstrd, with the provers and Node.js, the first time
Setup > AI is used.

Everything else Hyprland needs is in the OpenBSD 8.0 ports tree already.

## Status

- `wayland/hyprpicker` and `wayland/hyprsunset` build and package on
  OpenBSD 8.0/arm64 and their programs start (`--help`, `hyprsunset
  --version`). Patches: both drop `-lrt` and link `wayland-cursor` through
  pkg-config; hyprsunset also does not install its systemd unit, links
  epoll-shim (for `timerfd`), drops an unused `<sys/ucontext.h>` and replaces
  `std::chrono::zoned_time`, which OpenBSD's libc++ lacks, by
  `localtime_r(3)` and `mktime(3)`. In a live Try OmakaseBSD desktop
  (arm64) hyprsunset changes the colour temperature and hyprpicker draws
  its overlay.
- `net/localsend-cli` is the CLI of the official LocalSend project (Rust,
  Apache-2.0, 511 crates). It has one patch, a `cfg(target_os = "openbsd")`
  gate on the TCP keepalive interval that socket2 does not have there; the
  reasoning, for upstream, is in the port's Makefile. To receive, pf must
  pass 53317 tcp and udp (`pass in proto { tcp udp } to port 53317`), and
  discovery by multicast needs the interface to have the MULTICAST flag
  (see `ifconfig`); without it the program falls back to scanning the
  subnet, and `send --to` needs the target found. Its terminal
  program replaces the app: there is no `--headless` and no
  `receive` subcommand, so Omarchy's Share and Receive entries need
  commands of their own.
- `net/localsend-gui` is jooray's small LocalSend app (Rust, iced with the
  tiny-skia software renderer, MIT or Apache-2.0) on the same LocalSend
  core as `localsend-cli`. Its Cargo.toml takes the core from git at
  v1.19.1; the port unpacks the core from its own distfile in
  `modcargo-git/`, points Cargo.toml and Cargo.lock at it, and carries the
  same keepalive patch as `localsend-cli`. It installs the binary, the
  `.desktop` file and the icon. The pf and multicast notes for
  `localsend-cli` apply to it too.
- The ten Hyprland ports build, package and install on OpenBSD 8.0/arm64 with the base
  compiler, from unmodified upstream sources: there are no `patches/`.
  `portcheck` is clean. `port-lib-depends-check` is clean except for one
  complaint on `wayland/hyprland` that `libinotify` is "not reachable";
  the library lives in its own directory, the binary has the run path for
  it and loads it.
- `wayland/hyprtoolkit` and `wayland/hyprland-guiutils` build, package
  and install on OpenBSD 8.0/amd64 and arm64; `portcheck` is clean, and
  so is `port-lib-depends-check` but for the same `libinotify` complaint
  as `wayland/hyprland`. In the Try OmakaseBSD VM (arm64, llvmpipe)
  `hyprland-dialog` draws its window with title, text and buttons, and
  Hyprland starts without the warning about guiutils. Without
  `hyprland-dialog` from guiutils, Hyprland
  warns at every start, has no dialog for programs that stop responding
  and turns its permission control off. hyprtoolkit has one patch to its
  CMake file: it links `OpenGL::GL` in place of the GLVND
  `OpenGL::OpenGL`, takes `eventfd` from epoll-shim, and links
  iniparser directly because OpenBSD's iniparser 3.1 has no pkg-config
  file. It draws through GBM and dmabuf like Hyprland, so the missing
  Wayland platform for EGL (below) should not affect it.
- `Hyprland` starts, reads its configuration, opens a seat through `seatd`,
  finds the keyboards and mice through `libinput-openbsd`. In a VM with
  OpenBSD's kernel it stops there, because QEMU offers no graphics device
  that OpenBSD has a DRM driver for. The Try OmakaseBSD kernel
  (`try/README.md`) adds one for QEMU's bochs-display; with it Hyprland,
  Quickshell and Omarchy draw in an arm64 VM on a Mac, rendered in
  software by llvmpipe.
- `wayland/quickshell` is the commit Omarchy builds, with Omarchy's three
  patches and two of ours for OpenBSD (no `memfd_create`, no
  `sys/sysmacros.h`). PAM and greetd support are off: OpenBSD has neither.
  `portcheck` and `port-lib-depends-check` are clean, and it draws a
  layer-shell panel in a sway session without a GPU
  (`WLR_BACKENDS=headless WLR_RENDERER=pixman`, `QT_QUICK_BACKEND=software`),
  which is how the shell can be tested in the build VM.
- `wayland/omarchy` is work in progress. It installs Omarchy's tree under
  `/usr/local/share/omarchy` with the interpreters and paths corrected, a
  directory of GNU tools and stand-ins for a few Linux commands that only
  an Omarchy session has on its `PATH`, `omarchy-setup-user` (configuration
  and theme for a user) and `start-omarchy` (the session).
- Tested on a laptop with Intel graphics (Tiger Lake, 3840x2400), amd64:
  Hyprland starts from the console session, drives the display and draws.
  `start-omarchy` brings up the Omarchy desktop: Hyprland takes Omarchy's
  Lua configuration without errors (256 keybindings), the shell shows bar,
  workspaces, menu and launcher, and Omarchy's terminal command opens a
  themed terminal.
- **Wayland programs have no OpenGL on OpenBSD**: the system's Mesa is
  built without the Wayland platform for EGL. Hyprland itself is not
  affected, it draws through GBM. The shell is, so `start-omarchy` sets
  `QT_QUICK_BACKEND=software`; without it the screen stays black. The
  shell's shader effects are lost that way. kitty falls back to X11
  through Xwayland, where it is not scaled on a HiDPI display.
- The lock screen works: Quickshell's Pam module is patched to have a
  small setgid helper, `quickshell-bsdauth`, check the password with BSD
  Authentication. `libexec/omarchy/autologin` starts the desktop on a
  console in place of getty(8), locked, so the first thing it shows is
  the password prompt; the installer sets that up for the first console.
  Until the shell has drawn the lock, a second or two, Hyprland's key
  bindings are live.
- The password given at the lock also unlocks gnome-keyring's login
  keyring, which programs such as Flare keep their secrets in; with no
  PAM, `quickshell-bsdauth` does what `pam_gnome_keyring` does
  elsewhere. It tells a running daemon over its control socket or starts
  one, and the daemon creates the keyring with that password the first
  time. A password changed with passwd(1) is not passed on: the keyring
  keeps the old one and asks for it.
- GTK programs follow the theme's light or dark mode, also when the theme
  changes while they run. `start-omarchy` applies it to GSettings once the
  session bus is up (Omarchy's first theme is set before there is one),
  and the port depends on dconf, which carries GSettings to other
  programs, and on `xdg-desktop-portal-gtk`: libadwaita, and browsers,
  read the mode only from the portal.
- Crush is the default agent and is listed under Setup > Defaults > Agent.
  Super+Shift+Ctrl+A opens it (`omarchy-agent --pick`), in yolo mode, as
  Omarchy has it.
- The agents know they are on OpenBSD. Omarchy's skills are patched: where
  they taught sudo, pkexec, pacman, the AUR, systemd, UWSM, Limine,
  snapshots or coredumpctl, they now say doas, pkg_add, rcctl,
  `~/.profile`, lldb, or that the feature is not here. `omarchy-make-game`
  is left out, as Game Vibes is. Two skills are OmakaseBSD's: `omakasebsd`
  (what it is, where its code lives) and `omakasebsd-admin` (packages,
  updates, services, network, sound, keyboard, displays, theme, time
  zone, locale, users, doas, a Linux-to-OpenBSD map, and what to ask
  before doing). `libexec/omarchy/setup-agents` links them all into
  `~/.agents/skills`, where Crush reads them, and the other agents'
  directories, with Omarchy's `omarchy-agent-skills-link`; it runs at
  every login (`start-omarchy`; the first through `omarchy-setup-user`)
  and after every `omakase-update`. It also copies `CRUSH.md` and
  `crush.json` into `~/.config/crush` unless the user has a file of that
  name; an existing `crush.json` is left as it is, without our settings. `CRUSH.md` is short and always loaded: OpenBSD, not Linux; local
  manuals first; root through doas in Crush's terminal tool; what to ask
  before. `crush.json` takes doas, pkg_add, pkg_delete, ifconfig, route
  and netstat off Crush's list of dangerous commands, adds bioctl,
  disklabel, newfs, installboot, sysupgrade, reboot, shutdown and halt to
  it, and has Crush run the system's tools instead of its built-in
  coreutils. doas needs a terminal and Crush's bash tool has none: there
  doas stops at once with "a tty is required". The terminal tool runs it
  in a pseudo-terminal where the user types the password, which is the
  approval of every root command. In yolo mode the terminal tool refuses
  the listed commands outright, through doas too (checked against Crush
  1.1.0's own code on arm64). The terminal tool exists only in Crush's
  interactive session: `crush run`, which `omarchy-agent` uses when it is
  given a prompt, cannot run anything as root.
- The user picks the agents' AI under Setup > AI. Own API Key or Login
  (`omakasebsd-ai-setup key`) only opens the agents' own choice of
  provider, Crush's model dialog or `hermes model`, which know dozens of
  providers and keep the key themselves; nothing of Routstr is installed.
  Keys exported in `~/.profile` reach agents started from the desktop,
  whose session is a login shell's.
- Without a key, AI works after one Lightning payment, with no account
  and no KYC: Setup > AI > Routstr over Lightning runs `omakasebsd-ai-setup` (in `bin/`,
  POSIX sh with Omarchy's `gum` stand-in, jq and curl). It installs
  routstrd on first use, creates its Cashu wallet and shows the wallet's
  backup, asks for 2100, 10000, 21000 sats or another amount and shows
  routstrd's Lightning invoice as a QR code and as text until it is paid
  (Ctrl-C stops waiting; the daemon keeps watching the invoice). It then
  gives the agents a routstrd client key and writes two providers, both
  on `http://127.0.0.1:8008/v1` with the models routstrd lists on
  `/v1/models`: `routstr-confidential`, whose requests carry
  `x-routstr-verify: confidential` and are encrypted to the provider or
  refused (400 `no_confidential_provider`), with only the models a node
  offers confidentially; and `routstr`, the plain path, with every model
  that answers in text. In Crush they are `completions` providers in
  `~/.config/crush/crush.json`, with prices per million tokens and
  `discover_models` off; jq merges them in and keeps the rest of the file
  (an existing file that is not plain JSON is left alone). In Hermes they
  are entries of `providers:` in `~/.hermes/config.yaml`, merged with
  ruamel.yaml from Hermes' own venv, so the user's keys and comments
  stay; the plain one is on `localhost`, because Hermes looks up
  `extra_headers` by a provider's address and the confidential header
  must not reach it. A Venice entry (`key_env: VENICE_API_KEY`) is added
  when the user has that key; Crush knows Venice by the same variable on
  its own. The default is confidential: Crush's large model
  `deepseek-v4-1-flash-1017-uncensored` and small `gemma-4-uncensored`
  when nodes offer them so (otherwise the cheapest confidential ones),
  Hermes' `model.provider: custom:routstr-confidential`. There is no
  automatic fallback: when no node serves a model confidentially the
  request fails closed, and the user picks a `routstr` model in Crush or
  `/model` in Hermes, or switches both with Setup > AI > Normal
  (`omakasebsd-ai-setup mode normal`), which also changes the model
  Crush saved in `~/.local/share/crush/crush.json`. With a balance, the
  setup ends with a test prompt to the small model. Running it again
  tops up and refreshes the models; it keeps the wallet, the other
  settings and, if the user chooses, a default model of another
  provider. Setup > AI also has Balance, Back Up Wallet (the recovery
  phrase and every mint the wallet uses, as a phrase alone does not
  restore Cashu ecash, optionally saved to a 0600 file) and Reclaim from
  Nodes, which tries again while a node still holds a deposit. Send Sats
  over Lightning (`withdraw`, also offered after reclaiming) pays an
  invoice or a Lightning address from the wallet, after showing the
  amount and the highest fee; it tells a payment not settled yet from a
  sent one, which takes our patch of routstrd's `/wallet/send/bolt11`. `start-omarchy` starts routstrd in the
  background at every login once the wallet exists; a running daemon is
  left alone. routstrd's management API has no authentication on
  loopback: any local user or program can spend the wallet of a running
  daemon (the package readme says so).
  Tested on arm64 with the built packages, as a throwaway user, without
  paying: the whole setup up to the invoice's QR code and Ctrl-C, then
  the agents' settings; `crush models` lists both providers; with a fake
  OpenAI-compatible server in routstrd's place, `crush run` and
  `hermes chat -q` send `x-routstr-verify: confidential` with the
  client key in confidential mode, for Crush's small model too, and no
  such header in normal mode; `hermes doctor` reads the config; the
  backup shows the phrase and the mints; a second and a concurrent
  `start` leave one daemon; a second setup keeps the wallet and the
  user's other settings. Not tested: a paid top-up, a real confidential
  or plain inference, the menu in a running desktop, amd64.
- Where the desktop speaks about itself it shows OmakaseBSD, not Omarchy.
  The fugu of our font `omakasebsd.ttf` (`artwork/`) is the bar's menu
  button (U+E900) and, larger (U+E903), is drawn on every theme's
  wallpaper, which the lock screen shows too; the startup cover shows the fugu and the OMAKASEBSD
  wordmark, and Reboot and Shut Down fade to the fugu on black
  (`artwork/shutdown/build.sh`); `icon.txt` and `logo.txt`, the About window's and the
  terminal's logos, are ours. The Update menu's entry, the cheat sheet's
  menu, the bar's pending updates and the first-run tips say OmakaseBSD
  in every language. Learn > Omarchy still opens Omarchy's manual, with
  Learn > OmakaseBSD beside it. Omarchy's names for its own scripts,
  paths and settings are left as they are. `omarchy.ttf` is untouched.
  The themes' previews are screens of an OmakaseBSD desktop
  (`artwork/previews/stage.sh`).
- The shell's shader effects are lost with the software renderer, and
  with them anything drawn only through one: the theme and background
  pickers showed empty frames. Where that happens the shell now draws
  without the effect (`Style.softwareRenderer`): the pickers' cards are
  plain rectangles, symbolic tray icons and notification pictures are not
  recoloured or rounded. With a GPU the shell is as Omarchy has it.
- The pickers' previews are made by `vipsthumbnail` (libvips, which
  libadwaita already brings) and, of videos, `ffmpegthumbnailer`;
  `ionice` is a stand-in that runs the command without an I/O class.
- The pointer is Adwaita's (`XCURSOR_THEME` in `start-omarchy`), which
  comes with GTK; without a theme Hyprland drew its fallback teardrop.
- A theme switch reaches the running desktop: wallpaper, bar, foot
  terminals and GTK programs. Two patches make it: without Omarchy's
  packaged wallpapers every theme gets a drawn one, which is now named
  for its colors (with one name for all, the shell kept the old image),
  and foot's terminals are found with ps(1), as there is no /proc.
- Omarchy's scripts reach D-Bus through `busctl`, which is systemd's: a
  stand-in does its `call` and `get-property` through `gdbus`, so their
  notifications show, and the tray's context menu and the shell restart
  find what they ask for. What they ask of systemd, logind, UPower or
  NetworkManager still fails, as those are not there.
- Update > OmakaseBSD, and the bar's update button, run `omakase-update`:
  OpenBSD's base patches, the firmware drivers load, then the packages.
  The button shows while there are any patches or package updates; it
  learns of them from the mirror's list of patches and from
  `pkg_add -u -n`, without root. While it runs Hyprland does not reload
  its configuration by itself, which pkg_add replaces file by file; it
  reloads once at the end, and the session's setting is put back.
  `omakase-update` typed in a terminal of the desktop goes the same way.
  It is a package of its own, which Omarchy depends on and a server
  installs too.
- Reboot and Shut Down run `shutdown`, which the group `_shutdown` may
  run; the installer puts the desktop's user in it. Suspend runs `zzz`,
  which asks apmd, enabled on desktops, and apmd takes it from the
  members of wheel. Neither needs a doas rule; a user who may not is
  asked for a password by doas in a terminal. Suspend locks the screen
  first. Hibernate would run `ZZZ`, but its entry stays hidden, as
  Omarchy looks in /sys for whether it can. Log Out leaves Hyprland, and init starts the
  desktop again; the shell's supervisor, which nothing ended with the
  session, is stopped first and no longer starts a second bar in the next
  session.
- The keyboard layout chosen in the installer (`/etc/kbdtype`) is the
  desktop's too, until layouts are picked under Setup > Keyboard >
  Layouts, which lists XKB's layouts and variants and takes several. With
  more than one, Switch picks the keys that change between them (Alt+Shift
  unless another is chosen), and the bar shows the current one. Compose
  puts the Compose key on Right Alt, Menu or Caps Lock, and Caps Lock can
  instead be Ctrl or Escape. Input Methods is shown only when fcitx5 is
  installed. Hyprland reads `~/.XCompose` when it starts, so Setup >
  Keyboard > XCompose only opens it in the editor.
- Screenshots (Print, Capture > Screenshot) are taken with grim and slurp
  and copied with wl-copy, saved in `~/Pictures`.
- Sound: the session starts PipeWire and WirePlumber, and PipeWire's
  sndio plugin makes a sink and a source of sndiod's default device. The
  volume keys, the bar's volume and the audio panel work on those.
  Update > Hardware > Audio restarts sndiod (through doas) and PipeWire.
  What Omarchy does with `pactl`, PulseAudio's, such as switching outputs
  and speaker tunings, does not work; sndiod has one device at a time.
- Battery, lid, backlight and camera are found OpenBSD's way: apm(8) and
  acpibat(4)'s sensors for the power panel's battery line, acpibtn(4)'s
  lid sensor, wsconsctl(8)'s `display.brightness` for the brightness keys
  (through a `brightnessctl` stand-in), and a video(4) device the user may
  open. The bar's battery comes from UPower, a dependency, which needs
  the system's D-Bus (messagebus) and apmd; the installer enables both on
  desktops.
- Setup > Network > DNS writes the provider's servers to
  `/etc/resolv.conf` and stops resolvd, and DHCP starts resolvd again;
  OpenBSD's resolver has no DNS over TLS. Hostname writes `/etc/myname`
  and sets it, Region > Timezone links `/etc/localtime` to a zone of
  `zone.tab`, and Update > Time restarts ntpd. All of them go through
  doas.
- What only one feature needs is not a dependency: `omarchy-require-pkg`
  installs it the first time the feature is used. It opens a terminal that
  says what is missing and for what, runs pkg_add through doas, and goes
  on with the action. That is hyprpicker for Capture > Color,
  hyprsunset for Nightlight, tesseract and tesseract-eng for
  Capture > Text, localsend-gui for Share and Receive, and herdr for
  the Herdr launcher and keybindings on amd64. Without
  ffmpegthumbnailer, video backgrounds have no previews.
- Passwords (`Super+Shift+/`) installs rbw, Fuzzel,
  pinentry and pinentry-gnome3 on first use. In a terminal, run
  `rbw config set email YOUR_EMAIL`, `rbw register` and `rbw sync`. For
  Vaultwarden, set `rbw config set base_url YOUR_SERVER_URL` before syncing
  and skip registration. Search by name or username. Enter copies the
  password, Shift+Enter the username and Ctrl+Enter the TOTP code. Escape
  cancels. Copies bypass Omarchy's clipboard history and expire after 30
  seconds without clearing anything copied since.
- Share and Receive use localsend-gui, a LocalSend app of our own. Share
  opens it with the picked files or folder, and the user picks the device
  in its window. Share > Clipboard opens it to send the clipboard with its
  Paste button, as it takes no text on its command line. Receive opens it
  with `--receive`. Its window has no app id, so Hyprland has no rule for
  it. localsend-cli stays in the tree. Receiving needs
  pf to pass port 53317 on TCP and UDP. OpenBSD's default `pf.conf` lets
  it in; a stricter rule set needs `pass in proto { tcp udp } to port
  53317`.
- Desktop and server installs include `fastfetch` for a system summary
  in a terminal. About runs it with Omarchy's configuration, which the port
  installs in its own tree instead of `/etc/fastfetch`, changed for
  OpenBSD: OmakaseBSD's release and Omarchy's package version, the
  uptime from `kern.boottime`, and the last update from the packages and
  base patches. The logo is ours (Setup > Branding can change it).
- Desktop and server installs include Git and the GitHub CLI (`gh`).
  On the desktop, Setup > Git (`omarchy setup git`) asks for a commit
  name and email, then offers to sign in to GitHub. If `github-cli` is
  missing, setup offers to install it through doas. It opens GitHub's token
  page or prints the link without a browser. Review the permissions and expiry before
  generating the token. Paste it at the hidden prompt to sign in with
  `gh` and use it for Git over HTTPS.
- Install > Package and Remove > Package pick with fzf from `pkg_info -Q`
  and `pkg_info -m`, and run pkg_add and pkg_delete through doas;
  removing leaves unused dependencies and says how many there are and
  that `doas pkg_delete -a` removes them. Omarchy's other package checks
  ask pkg_info.
  Install offers only what OpenBSD packages: Firefox and Chromium; Helix,
  Vim and Emacs; Foot, Alacritty and Kitty; Crush as the coding agent;
  Tailscale as the one service, started with rcctl; GitHub's gh
  (github-cli) as the one CLI. Web App, TUI and Style stay. AUR, Preinstalls, Windows, Development, Gaming and the
  other AI apps are gone. Remove keeps the package picker and the removal
  of themes, icons, web apps and TUIs. The defaults under Setup > Defaults
  are the same browsers, editors (and Plain and Neovim) and terminals.
- Update > Firmware runs fw_update(8) through doas. Update has no Channel
  or Kernel.
- The Hyprland configuration does not run Omarchy's NVIDIA and Apple
  Silicon detectors while it loads: they read Linux's sysfs and `uname -m`
  aarch64, so they never succeed here, and the shells they start counted
  against Hyprland's 1.5 seconds for loading the configuration, which a
  first boot ran out of.
- Not on the desktop, because OpenBSD lacks what they need: Bluetooth;
  System > Snapshots, Reboot to BIOS and Reboot into Tiny; hybrid GPU,
  Dell touchpad haptics and the trackpad restart; under Setup > Security,
  fingerprint, FIDO2 security keys, Secure Boot, TPM, passwordless login,
  sudoless Docker and the SSH agents (SSH logins can still be stopped and
  started, through rcctl); Region > Edition and Formats; dictation and
  voice; Crash Capture; screen recording with the webcam;
  the screensaver, which is also off when idle (its ASCII art stays in
  the tree).
- The package installs no launchers of proprietary web apps (ChatGPT,
  Discord, Google's, Netflix, Spotify, WhatsApp, X, YouTube, Zoom and the
  others) and none of their icons, nor those of gaming and Docker. Of the
  coding agents' icons only Crush's stays.
- The bar has no agents panel. It signs in to subscriptions through their
  vendors' CLIs and saves provider keys for OpenCode, none of which
  OpenBSD has, and it reads no usage of Crush. Crush is in the menu and
  is the default agent.
- Web apps open in Firefox, in a window of their own, where there is no
  Chromium-based browser. Learn has two community entries: OmakaseBSD's
  Signal group ("OmakaseBSD community" in every language) and Omarchy's
  Discord ("Omarchy community", in other languages their word with
  "(Omarchy)").
- `gum`, the prompts Omarchy's terminal scripts use, has no OpenBSD
  package; a stand-in asks the same questions plainly on the terminal.
- Network: the bar's icon and the panel's address, gateway, traffic and
  pings come from route(8), ifconfig(8) and netstat(1) instead of
  NetworkManager. Setup > Network > Wi-Fi, shown where there is a Wi-Fi
  interface, scans, lets the user pick a network in a terminal, and writes
  it to `/etc/hostname.if` as a `join` line, so that it is joined again
  by itself; Update > Hardware > Wi-Fi runs netstart(8) again. The
  panel's own list of networks, its Wi-Fi switch and band choice, and the
  QR code of the network's password still need NetworkManager.
- Not working yet in Omarchy: everything that talks to systemd.
- `devel/crush` updates OpenBSD 8.0's port from 0.96.1 to 1.2.1. The port
  lowers the minimum Go version in Crush's `go.mod` from 1.27.5 to 1.27.1
  to use OpenBSD 8.0's compiler.
- OmakaseBSD is for amd64. The ports are also built for arm64
  (`OMAKASE_ARCH=arm64`), in an OpenBSD/arm64 VM on an Apple Silicon Mac,
  for the Try OmakaseBSD image, and those packages are published too, in
  `aarch64/` of the package repository next to `amd64/`. Every port here
  has an arm64 package except `net/signal-cli` and `sysutils/herdr`,
  which are amd64 only. `devel/biome` is linked with thin LTO on arm64:
  with full LTO rustc runs out of memory in the VM (12 GB, 4 GB of swap).
- `wayland/libinput-openbsd`, in `try/ports/` and not here, is OpenBSD's
  port of 8.0 with one change: absolute pointer motion from tablets
  (`WSMOUSE_TYPE_TPANEL`), such as QEMU's usb-tablet, scaled from the
  device's calibration. OpenBSD's version drops those events, and the
  pointer does not move. Built and tested on arm64 only, for the Try
  image; `scripts/ports.sh` sees it only with `OMAKASE_ARCH` set, so that
  for amd64 Hyprland keeps depending on OpenBSD's.
- `www/omakasebsd-firefox` adds to OpenBSD's Firefox package, which it
  depends on. It builds and packages natively on OmakaseBSD/amd64,
  `make update-plist` leaves its PLIST as it is and `portcheck` is clean.
  With Firefox and what only Firefox needs (mostly ffmpeg and its codecs)
  the install image grows by about 223M, to 1862M. It puts uBlock Origin, the
  Mozilla-signed file from addons.mozilla.org, in
  `lib/firefox/distribution/extensions/`, from where Firefox copies it into
  each new profile and then updates it itself; a user who removes it keeps
  it removed. `lib/firefox/defaults/pref/omakasebsd.js` sets default
  preferences (no first-run and "what's new" pages, no data reporting or
  sponsored suggestions, HTTPS-only mode) on top of what the OpenBSD package
  already sets in `distribution/policies.json` and
  `browser/defaults/preferences/all-openbsd.js`. To move to a
  newer uBlock Origin, change `UBO_V` and `UBO_FILE` (the number in the
  file's download URL on addons.mozilla.org), bump `REVISION` and run
  `make makesum`.
- `net/zakura` is Zakura, a Zcash full node forked from Zebra, built
  from its crate on crates.io with the Rust of OpenBSD 8.0 (1.98.1; it
  needs 1.97). Mainnet support for 1.10.2 ended at block 3,728,739.
  [Zakura 1.11.0](https://github.com/zakura-core/zakura/releases/tag/v1.11.0)
  supports Mainnet until block 3,752,904 (around January 4, 2027).
  On amd64, upgrading from 1.10.2 to 1.11.0 left `/etc/zakura.toml`
  unchanged. `portcheck` and `port-lib-depends-check` are clean.
  RocksDB and libsecp256k1 are built from the sources in their crates;
  RocksDB without bzip2 and zlib compression. The rc.d(8) script runs
  `zakurad` as `_zakura` with its
  data in `/var/zakura` and its log in syslog; tested with `rcctl start`,
  a minute of syncing and `rcctl stop`. Its user and group, ID 990,
  are not in OpenBSD's `infrastructure/db/user.list`, which
  pkg_create(1) checks; `ports/user.list` has our users and the build
  scripts add them to the tree's list.
- `net/zebrad` is the Zcash Foundation's full node, built from its crate
  on crates.io. [Zebra 8.0.1](https://github.com/ZcashFoundation/zebra/releases/tag/v8.0.1)
  stops after Mainnet block 3,777,123 (around January 12, 2027). The
  `zebrad` service runs as `_zebrad` (ID 983) with data in `/var/zebrad`.
  See the [package readme](net/zebrad/pkg/README) for disk space, RPC
  and how to run it alongside `zakurad`. As in `net/zinder`, the port
  reorders the RocksDB includes for arm64. The Cargo patches restore
  test dependencies omitted from the published manifest. Six library
  tests are skipped: four need the upstream metrics workspace, one binds
  to `127.0.0.2` and one expects source paths in Sentry stack frames.
  On OpenBSD 8.0/amd64 the other 460 passed. On Regtest the packaged
  node rejected unauthenticated RPC, generated a block and recovered it
  after a restart with a new RPC cookie.
- `net/zingod` is Zingod, Zingo Labs' Zcash indexer for light wallets,
  built from its 1.3.0 tag on GitHub. Upgrading from 1.2.0 requires
  resyncing the transparent-address and compact-block indexes. See the
  [package readme](net/zingod/pkg/README) before restarting the service.
  Two of its dependencies are forks that its Cargo.lock takes from git, which
  the cargo module cannot fetch. They come as distfiles of their own,
  unpacked to `modcargo-git/`, and the patches turn the git entries in
  Cargo.toml into path entries and drop their sources from Cargo.lock.
  For OpenBSD the patches also leave out jemalloc (the system's malloc
  instead), procfs (physical memory from sysctl(8)) and the TCP
  statistics of the connections, which Linux reads over netlink. And
  OpenBSD has no unified buffer cache: zingod appends to its index
  files with pwrite(2) and reads them through mmap(2), and a new
  mapping did not see what was written to a page that an older mapping
  held, so zingod stopped on a page checksum mismatch within a minute.
  Each new mapping is now invalidated with msync(2). Built on amd64,
  `port-lib-depends-check` is clean; tested with `rcctl` against `zakurad`,
  syncing for minutes and restarted, with `zingod verify` clean afterwards.
  On arm64, 1.3.0 followed Zakura 1.11.0 for a minute and verified clean.
  It cannot read `zakurad`'s cookie (mode 0600), so the package readme has
  `zakurad`'s RPC on loopback without cookie authentication. A login class
  raises its open-file limit to 4096: it refuses to start below 1280. User
  and group `_zingod`, ID 989.
- `net/zinder` is the Zcash Foundation's indexer. The `zinder` service
  runs as `_zinder` (ID 985) and stores its indexes in `/var/zinder`.
  The wallet preset follows a local `zakurad` over authenticated JSON-RPC
  and serves lightwalletd and native gRPC on loopback. The package readme
  covers the RPC cookie and space needed for the initial sync. Upstream
  specifies Rust 1.100. For OpenBSD 8.0's 1.98.1 the port overrides the
  version check, lets `zinder-segments` inherit the workspace features
  already enabled by the server and narrows a Rust re-export. OpenBSD's
  `renameat(2)` can publish a snapshot over an empty directory but not
  over a file or a populated directory. For backups and restores, which
  require an absent destination, the port reserves the name with a
  private directory first. Tested on amd64 against Zakura on Regtest:
  all three presets reached readiness and the wallet preset followed a
  new block and reopened its indexes after a restart. On arm64, where
  RocksDB needs its includes reordered to build, the wallet preset
  followed Zakura 1.11.0 on Mainnet for a minute during the initial sync.
- `net/ztreamer` is Zcash Labs' indexer and light wallet server. The
  December 18 snapshot embeds Zakura 1.10.0; the nodes in the tagged
  releases had already reached their Mainnet stop height. The `ztreamerd`
  service runs as `_ztreamer` (ID 984) and stores its index and node data
  in `/var/ztreamer`. The [package readme](net/ztreamer/pkg/README) also
  covers following an existing `zakurad` over authenticated JSON-RPC.
  As in OpenBSD's `databases/lmdb`, the bundled LMDB uses `MDB_WRITEMAP`
  so reads and writes go through the same mapping on a system without a
  unified buffer cache. Tested on OpenBSD 8.0/amd64 on Regtest: embedded
  and remote modes served the same genesis block over gRPC, and the
  embedded node reopened its index after a restart.
- `devel/hermes-agent` is Hermes Agent from Nous Research, which neither
  OpenBSD nor any other port has. Upstream runs it from its source tree
  and builds no wheels outside Nix, so the port installs the tree under
  `libexec/hermes-agent` with a venv over the system's site-packages
  (Hermes guards the prefix of its interpreter against deletion; in its
  own venv that is not all of `/usr/local`). The modules come from the
  ports tree of 8.0, Python 3.14 included; Hermes' own installs of missing
  ones are switched off. Interactive chats start an unmanaged gateway
  as on Termux. The optional `hermes` service runs a separate gateway as
  `_hermes` in `/var/hermes` and preserves its command line so rc.d(8)
  can identify it. `hermes plugins enable` and `disable` write
  only `plugins.enabled` and `plugins.disabled` in config.yaml (with
  `HERMES_EXTERNAL_DEPENDENCIES`, which the `hermes` command sets),
  instead of syncing an environment of Hermes' own through its package
  manager, which would download a uv binary OpenBSD cannot run. A
  plugin's modules come from packages too. `hermes update` says that
  pkg_add updates it.
  It builds, packages and installs on amd64, and `portcheck` is clean.
  Tested with a fake OpenAI-compatible server: a one-shot `hermes chat
  -q` and the interactive CLI run a tool call (`terminal`) and answer;
  the gateway exits when idle. Not included: the web dashboard and the
  Ink TUI, which need a Node.js build, the provider extras whose modules
  8.0 lacks (anthropic, exa, firecrawl, fal, edge-tts, acp, mcp 2.x),
  the browser tools and NeMo Relay. Python's hashlib has no scrypt with
  LibreSSL, so the dashboard's password plugin does not load, and
  truststore falls back to OpenSSL's trust paths, which are the system's
  on OpenBSD. 8.0 has urllib3 1.26 and pydantic 2.12, where Hermes pins
  newer ones.
- `devel/hermes-firewall` is the prompt-firewall plugin of
  [hermes-firewall](https://github.com/jooray/hermes-firewall), pinned to
  a commit (upstream has no tags; the plugin calls itself 0.6.2). It
  scans tool results for prompt injection before the model sees them and
  logs every scan to `~/.hermes/firewall/scans.jsonl`. The package puts
  it among Hermes' bundled plugins,
  `libexec/hermes-agent/plugins/prompt-firewall`, so every user's Hermes
  finds it without `hermes plugins install` from GitHub; each user turns
  it on with `hermes plugins enable prompt-firewall`. Scoring defaults to Jev on Venice, with a key the user writes
  into a file named by `PROMPT_FIREWALL_VENICE_KEY_FILE` in
  `~/.hermes/.env`; the package readme says how, and how to score
  locally instead. Without a key, scanning fails open and logs
  `passed-unavailable`. Tesseract (`pkg_add tesseract`) reads text in
  images; it is not a dependency, because it pulls in ICU, Pango and
  Leptonica for something only image results need, and without it
  images are logged as not fully scanned. Built, packaged and installed
  on arm64; `portcheck` is clean. Upstream's 76 plugin tests passed on
  arm64 with the installed Hermes 1.1.0 and on amd64 with the staged
  Hermes 1.0.8. With a fake OpenAI-compatible server a `hermes chat -q` that runs a
  `terminal` tool call goes through the plugin, which logs
  `passed-unavailable` without a key and passes the result unchanged.
- `www/forgejo` builds the Forgejo 15 LTS release with SQLite and embedded
  web assets. The source archive includes the Go dependencies and compiled
  frontend, so the build needs neither network access nor Node.js after
  extraction. The service runs as `_forgejo` (ID 988), listens on loopback
  port 3000 and stores its data in `/var/forgejo`. See the package readme
  for initial setup.
- `devel/biome` builds the `biome` command from the upstream CLI release.
  The React compiler comes from a separate distfile pinned to the revision
  in `Cargo.lock`, so Cargo can build offline. Install with `pkg_add biome`.
- `net/signal-cli` uses the upstream Java distribution with OpenJDK 25 and
  OpenBSD's `sqlite-jdbc`. The port removes the bundled native libraries
  and builds the matching libsignal 0.108.8 JNI library from Rust sources.
  When updating, match the libsignal version to the client JAR and the
  BoringSSL revision to the submodule in Signal's fork of `boring`.
  `scripts/ports.sh make net/signal-cli test` lists accounts in an isolated
  configuration directory without linking a phone. The `signal_cli`
  service runs as `_signal` in `/var/signal-cli`. Its unauthenticated
  loopback API is accessible to every local user. On a trusted machine,
  follow the signal-cli and hermes-agent package readmes in that order
  to use Hermes from Signal.
- `sysutils/herdr` is Herdr 0.9.5, the terminal workspace manager for
  coding agents (Rust, Apache-2.0, 294 crates), which OpenBSD 8.0 has
  neither a package nor a port of. Herdr builds its terminal emulation,
  libghostty-vt, from the Ghostty source it carries, with Zig 0.16.0,
  the version OpenBSD 8.0 has. The seven Zig packages that this build
  takes from the network are distfiles, staged for `zig build --system`.
  Two patches, with the reasoning for upstream in the port's Makefile:
  the build script of the library learns the OpenBSD targets, and
  Herdr's platform module for systems other than Linux, macOS and
  Windows gets the ten items it lacked on Unix, without which the build
  stops. With that module Herdr does not look at the processes of a
  pane, so it does not recognise an agent from its process and does
  not know the working directory of a pane, does not use the clipboard
  and does not open URLs. The port builds offline after fetching the
  distfiles and packages on OpenBSD 8.0/amd64 with Rust 1.98.1 and
  Zig 0.16.0. `portcheck` and `port-lib-depends-check` are clean, and
  `make update-plist` leaves the packing list unchanged. After installation
  with `pkg_add`, Herdr starts a server, creates a workspace and pane,
  runs a shell command, reads its output and stops cleanly with a
  temporary home and private sockets. On amd64, the Omarchy session makes
  the Herdr launcher visible in both regions through `XDG_DATA_DIRS`.
  Learn > Herdr and Super+Ctrl+K show the terminal program's keybindings.
  Opening Herdr or asking for its keybindings installs it on first use.
  The separate Herdr Desktop app has Linux binaries only and stays out.
- `security/yubico/yubikey-manager` adds an OTP backend to OpenBSD 8.0's
  `ykman`. It uses `uhid(4)` feature reports, leaving FIDO and CCID on
  their existing backends. With the default `/dev/uhidN` permissions, run
  `doas ykman otp info` to check the slots. For CCID, run `doas rcctl
  enable pcscd` and `doas rcctl start pcscd`. The port tests exercise
  `ykman info` and `ykman otp info` against simulated USB reports from a
  YubiKey 5C NFC. Tested on amd64 and arm64, not yet with a physical key.
- `security/routstr-confidential-provers` builds `cu-prover` and `cu-2pc`
  from jooray/routstr-confidential at commit d02096e (2026-12-24), the
  commit the nodes' `cu-sidecar` runs: protocol 3, 2PC `split-public-3`.
  They go to `libexec/routstr/`, where routstrd looks for them. The
  provers must speak the sidecar's version, or every request fails with
  `twopc_version_mismatch`; when the nodes move, set `COMMIT` (and
  `MPZ2_COMMIT` if the Cargo.toml files name another mpz2 rev) to the
  sidecar's commit, as the package readme says. mpz2, the MPC library,
  is a fork taken from git; it comes as a distfile in `modcargo-git/`,
  beside the `crypto/` workspace because it is a workspace of its own.
  On arm64 the AES, PMULL and SHA-2 instructions are found at run time
  only on Linux and Apple systems; two patches teach the vendored
  cpufeatures crates to read `machdep.id_aa64isar0` on OpenBSD, and
  `--cfg aes_armv8` gives the aes 0.8 crate its ARMv8 code. That halves
  the time, as compiling with `+aes,+sha2` would, without stopping the
  programs on arm64 CPUs that lack the instructions. Carry-less
  multiplication in mpz2 stays portable on arm64 (its PMULL code needs a
  nightly compiler). Built and packaged on OpenBSD 8.0/arm64 (in the VM
  on an M-series Mac, 4 jobs: about 4.5 minutes; package 3.8 MB);
  `port-lib-depends-check` is clean. Offline benchmarks, which contact
  no node: `cu-prover --bench` proves each of the three statements in
  0.7 to 1.1 s on a local link (2.1 to 2.4 s without the patches), and
  twopc's `bench` example runs a cold 2PC session, both sides in one
  process, in about 3.1 s on a local link (7 s without) and 6.9 s on a
  40 ms, 7/50 Mbit/s link, of which 5.5 s is preprocessing that a
  pre-warmed connection does before the request. Tried on arm64
  against a node with paid requests, over HTTP/1.1 and HTTP/2. amd64 is
  untested; there cpufeatures detects AES-NI and PCLMULQDQ
  with CPUID, so no instruction is assumed.
- `net/routstrd` is routstrd, the client daemon of Routstr, with the
  routstr-confidential client (protocol v3): jooray/routstrd, branch
  `confidential-upstream-node`, which is the owner's
  `confidential-upstream` with two commits on top. The first makes
  routstrd run on Node.js as well as Bun, which does not run on OpenBSD:
  Bun's `bun:sqlite` is mapped to a small wrapper over `node:sqlite`, and
  esbuild bundles the program into one file, so no native module is
  needed and the package is architecture independent. The same change on
  Routstr's `main` is the branch `node-runtime`, for upstream. The second
  adds to the 400 `no_confidential_provider` error that nothing was sent
  and that the user can switch model or provider. The npm dependencies
  and the build of jooray/routstr-sdk (branch `confidential-2pc`) come as
  one distfile, made by `files/make-vendor.sh` from `bun.lock`, with only
  the files the bundle reads; the build runs esbuild offline. A patch
  sets OmakaseBSD's defaults: confidential requests on, `api.venice.ai`
  the only trusted provider host, the provers in
  `libexec/routstr` (security/routstr-confidential-provers, a run
  dependency), no update checks. No node is named: nodes come from Nostr announcements and
  reviews. The `routstrd` command runs node with umask 077, so
  `~/.routstrd` is private to the user. It runs per user, without an rc
  script.
  It builds, packages and installs on arm64 (Node 24.21, esbuild 0.28.2).
  With the installed package, in a temporary home: `onboard` creates the
  wallet and starts the daemon, `~/.routstrd` is 0700 with 0600 files,
  `models` lists the models found through Nostr, `/v1/models` answers,
  `clients add` makes an API key, `wallet receive bolt11` prints an
  invoice with its QR code (not paid), and a confidential request for a
  model no node serves confidentially gets the 400
  `no_confidential_provider` with the new text. With an empty wallet every
  inference request stops at 402 before routing, so no inference was
  tested with that package. An upgrade from 0.6.2p4 keeps the wallet.
  `routstrd stop` lets a running confidential request finish, and waits
  for one whose client has left; this was tested on Node with the
  daemon's HTTP handler and a stand-in for the node. On Node the daemon
  ends up to about 5 seconds later than on Bun when a client keeps an
  idle connection open.
- `scripts/pkg-publish.sh` signs the built packages with `pkg_sign` on the
  build machine of each architecture (the build server for amd64, the
  arm64 VM for arm64), the only places they are signed, and publishes them to
  the public package repository, http://pkg.omakasebsd.org/ (the
  `omakasebsd/pkg` repository on GitHub). The public key is
  `signify/omakasebsd-80-pkg.pub`; a system that installs from there needs
  it in `/etc/signify/`. See "Package repository" in `HACKING.md`.

## Changes to the desktop

What a user of `wayland/omarchy` sees change from 4.0.0alpha0p6, the
package in the first Try OmakaseBSD image, to 4.0.0alpha0p12:

- **OmakaseBSD's look.** The fugu is the bar's menu button. It is drawn on
  every theme's wallpaper, which the lock screen shows too, in any locale.
  The startup cover shows the fugu and wordmark, and Reboot and Shut Down
  fade to the fugu on black. About shows OmakaseBSD's release, the
  package version and the uptime. The theme previews are OmakaseBSD
  screens, and the pointer is Adwaita's. The menus, the bar and the
  first-run tips say OmakaseBSD in every language. A wallpaper drawn
  before the update keeps Omarchy's logo until a theme is picked again.
- **System.** Reboot, Shut Down and Suspend work without a password for
  the desktop's user (`_shutdown`, apmd). Log Out leaves a single bar in
  the next session. Update > OmakaseBSD and the bar's update button
  install base patches and packages. Hyprland no longer shows a
  configuration error while they are installed. Update > Firmware runs
  fw_update.
- **Hardware and network.** The volume keys and the audio panel work
  through PipeWire on sndiod. The battery, lid, brightness and camera
  are found the OpenBSD way, and the bar shows the battery through
  UPower. The network icon and panel use route and ifconfig, and Wi-Fi
  networks are joined through `/etc/hostname.if`. DNS, hostname,
  timezone and time are set the OpenBSD way.
- **Keyboard.** The desktop starts with the installer's layout. Setup >
  Keyboard takes several layouts with a switch key, which the bar shows,
  a Compose key, and Caps Lock as Ctrl or Escape.
- **Screenshots and capture.** Screenshots use grim and slurp. The colour
  picker, Nightlight and Capture > Text install hyprpicker, hyprsunset
  and tesseract the first time they are used.
- **Packages.** Install > Package and Remove > Package use pkg_add and
  pkg_delete. Install offers only what OpenBSD packages: Firefox,
  Chromium, Helix, Vim, Emacs, Foot, Alacritty, Kitty, Crush, Tailscale
  and gh. Web apps open in Firefox.
- **Share and Receive** open localsend-gui, installed on first use.
- **Gone**, because OpenBSD lacks what they need:
  - Bluetooth.
  - Snapshots, Reboot to BIOS and Reboot into Tiny.
  - Hybrid GPU, Dell haptics and the trackpad restart.
  - Fingerprint, FIDO2, Secure Boot, TPM and passwordless login.
  - Edition and Formats.
  - Update channel and kernel.
  - Dictation and voice.
  - Crash Capture.
  - Herdr (the terminal program returns on amd64 in 4.0.0alpha0p17).
  - Webcam screen recording.
  - The screensaver.
  - The launchers of proprietary web apps.
  - AUR, Windows, gaming and the development toolchains.

## Known gaps

- **Monitor hotplug.** aquamarine learns about plugged and unplugged displays
  from udev "change" events. `libudev-openbsd` does not send those for DRM
  devices; OpenBSD's wlroots port adds a `kqueue(2)` `EVFILT_DEVICE` watch on
  the DRM file descriptor instead (`wayland/wlroots/*/patches/
  patch-backend_drm_backend_c`). aquamarine will need the same. Not written
  yet, because it cannot be tested without hardware.
- **hyprpm** (the plugin manager) is switched off (`-DNO_HYPRPM=ON`). It
  compiles plugins on the user's machine against the Hyprland headers and has
  not been looked at.
- The version string says "commit unknown": the build is from a release
  tarball, not a git checkout.

## Building

Ports are built natively on an OmakaseBSD machine, as a normal user who may
use `doas`:

    scripts/ports.sh build                    # all ports, in dependency order
    scripts/ports.sh build wayland/hyprland   # or only the named ones

`build` fetches the ports tree of the release on first use, verifies it and
unpacks it to `work/ports/`; the framework's build directories, distfiles
and packages live there too, so `/usr/ports` and `/etc/mk.conf` are not
touched. Our ports are built where they are, in `ports/`:
`PORTSDIR_PATH` puts that directory in front of the tree. The script
installs the build dependencies as packages, then builds, packages and
installs our ports one after the other, because the later ones need the
earlier ones installed. A package that is already installed in the same
version is replaced. That order is the order of the table above. The
package files end up in `work/packages/<arch>/ours/`, and the build logs in
`work/ports-log/`.

To work on a single port, `make` runs make(1) in its directory with the
same settings:

    scripts/ports.sh make wayland/hyprland reinstall
    scripts/ports.sh make wayland/hyprland update-plist

## Trying it on real hardware

    pkg_add ./hyprland-0.57.2.tgz    # with the other packages next to it
    rcctl enable seatd && rcctl start seatd
    usermod -G _seatd <user>
    export XDG_RUNTIME_DIR=/tmp/run-$(id -u); mkdir -m 700 -p $XDG_RUNTIME_DIR
    start-hyprland

Log in on the console (not in X) first. The log is in
`$XDG_RUNTIME_DIR/hypr/*/hyprland.log`; set
`hl.config({ debug = { disable_logs = false } })` in
`~/.config/hypr/hyprland.lua` to get all of it.
