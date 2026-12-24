# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Static HTML/CSS (no build step required) in `web/` of the monorepo
`omakasebsd/omakasebsd` (private). The published output is pushed to a
separate public GitHub Pages repository under the `omakasebsd` organization
(`omakasebsd/omakasebsd.github.io`), so whatever is served must exist there as
plain static files.

## Users

Curious tinkerers: Linux and Omarchy users, privacy and security nerds, people
who admire OpenBSD from a distance but never installed it because the
installer (many questions, no wifi firmware on the media, encryption as an
opt-in ritual) scared them off. They want to try it on a real laptop this
weekend without reading `install.sub`.

Secondary: existing OpenBSD users who are curious what an opinionated, thin
fork looks like, and potential contributors/testers (wifi has to be tested on
real hardware).

## Product Purpose

OmakaseBSD is an opinionated OpenBSD distribution, to OpenBSD what Omarchy is
to Arch Linux. "Omakase": the chef chooses. The whole distribution is the
product: a beautiful, preconfigured, secure-by-default OpenBSD desktop that is
a joy to install and ready to work in, including first-class support for AI
coding harnesses (agents like Claude Code run well out of the box). Thinned
where OpenBSD carries what a modern laptop user does not need, opinionated
everywhere a newcomer would otherwise face a blank `cwm` and a man page.

The site markets the distribution, not the installer. The installer is only
the feature set of version 0.1 (the first milestone), for amd64:

- a few questions up front (keyboard layout; wifi network and password,
  skipped if ethernet has link; username and one password, reused as the disk
  passphrase; target disk only if there is more than one, plus one "this
  erases the disk" confirmation), then zero-touch;
- full disk encryption by default (softraid CRYPTO), not opt-in; two disks
  of the same size become an encrypted mirror (softraid RAID 1C) by default;
- wifi works out of the box: firmware bundled on the image, loaded in the
  installer, installed to the target;
- offline install: sets on the image, wifi credentials carried into the
  installed system.

Roadmap beyond 0.1 (vision, not shipped; the site states it as planned):
the desktop layer (preconfigured user interface, packages, configs) shipped as
`siteXX.tgz` plus an `rc.firsttime` script; AI coding harness support; a
thinned, secure-by-default base. Exact desktop components, package lists and
harness integrations are undecided; do not name them as fact.

Success for the site: a tinkerer understands within seconds that this is
OpenBSD made into a ready, beautiful, AI-friendly daily driver, trusts that it
is still OpenBSD underneath, sees that 0.1 (the installer) is where it starts,
and follows the project (repo, testing, releases).

## Positioning

A thin fork, not a rewrite, at least at first. Each release is pinned to one OpenBSD release
(currently 8.0); changes are a small patch stack confined to the installer
(`distrib/miniroot/`, `distrib/amd64/`). OpenBSD's base and X sets ship
unmodified, so `pkg_add` and `syspatch` keep working. The front-end only asks
the questions, writes an `autoinstall(8)` response file and hands off to the
existing unattended install path.

Cultural stance: OpenBSD famously rejects AI-generated code; OmakaseBSD is
built with heavy AI assistance, openly. The site treats this tension with
affection, not hostility: a loving pun on OpenBSD culture (Puffy, man pages,
"secure by default", terse defaults), never mockery of the people.

## Operating Context

- Build host: OmakaseBSD/amd64 machines, natively; no longer VMs on a Mac
  (cannot cross-build from macOS or Linux). Only ramdisk and image are
  rebuilt.
- Testing: scripted QEMU installs over serial console, run on OmakaseBSD
  machines; wifi only on real hardware.
- Signing: image and site set signed with OmakaseBSD's own `signify(1)` keys.
- Milestones: (1) image boots in QEMU, asks only for a passphrase, produces an
  encrypted bootable system; (2) wifi with bundled firmware on real hardware;
  (3) front-end with full question set; (4) desktop layer.

## Capabilities and Constraints

- Target: amd64 only, for now.
- Versioning: 0.1 = the installer milestones; later versions add the desktop
  layer, AI harness support, thinning.
- Status: early. README states nothing is buildable yet; the user describes an
  installer prototype as existing or close. **Open:** the site must not offer
  a downloadable image, release numbers, checksums or signify public keys until
  they exist. It may describe the plan, the milestones and the approach.
- Not affiliated with the OpenBSD project. OpenBSD and Puffy are theirs; the
  site may reference and pun on them but must not use OpenBSD's own logo
  artwork or imply endorsement.

## Brand Commitments

- Name: OmakaseBSD (README spelling). Domain/org: `omakasebsd`.
- Voice: terse, dry, technically exact, warm toward OpenBSD. Man-page
  precision with a wink. Honest about status.
- Binding visual direction from the user: puns on OpenBSD design and culture
  done with love, but the visual world is cypherpunk, modern, AI-driven.

## Evidence on Hand

- `README.md`: idea, approach, installer changes, build/test, milestones.
- Logo: the pixel fugu (see DESIGN.md). Nostr: `omakasebsd@omakasebsd.org` (served from `web/.well-known/nostr.json`).
- Releases: the amd64 install image (GitHub releases of omakasebsd/omakasebsd,
  prereleases, unsigned, with a SHA256 file) and the Try OmakaseBSD Mac app
  (omakasebsd/omakasebsd-try). Three screens of the Try OmakaseBSD 0.1.3
  desktop are in `web/assets/desktop/` (see DESIGN.md, "Desktop pictures").
  No recordings, testers or benchmarks yet.
  Do not fabricate any of them. Demonstration content (e.g. an installer
  session transcript) must be labeled as illustrative.

## Product Principles

1. The chef chooses: every question removed and every default made is a
   feature; from installer to desktop, the newcomer never faces a blank slate.
2. Secure by default, actually by default: encryption is not a checkbox.
3. Stay OpenBSD: thin patch stack, upstream sets, rebase each release.
4. Honest status over hype: say what works, what is planned, what is not.
5. AI-built and AI-ready, openly, and respectful of the upstream that doesn't
   want it.

## Accessibility & Inclusion

WCAG 2.2 AA. Respect `prefers-reduced-motion`. Terminal-style content must
remain real, selectable, screen-reader-readable text.
