---
name: OmakaseBSD
description: Algorave-stage terminal design system for an opinionated OpenBSD distribution.
world: "medium-native-algorave-source-floor"
colors:
  phosphor-green: "#5cff3d"
  phosphor-ink: "#062000"
  syntax-magenta: "#ff45cf"
  cue-amber: "#ffb000"
  projector-black: "#000000"
  buffer-charcoal: "#0a0b0a"
  pane-dark: "#121412"
  hairline-rule: "#2b2f2b"
  grid-plum: "#3a1534"
  ink-primary: "#e9eee7"
  ink-body: "#cdd3ca"
  ink-dim: "#939b90"
  ink-ghost: "#3b403a"
typography:
  display:
    fontFamily: "\"Martian Mono\", ui-monospace, \"SFMono-Regular\", Menlo, monospace"
    fontSize: "clamp(2.6rem, 6.4vw, 6rem)"
    fontWeight: 800
    lineHeight: 1.02
    letterSpacing: "-0.04em"
  headline:
    fontFamily: "\"Martian Mono\", ui-monospace, \"SFMono-Regular\", Menlo, monospace"
    fontSize: "clamp(2rem, 5vw, 4.5rem)"
    fontWeight: 800
    lineHeight: 1.05
    letterSpacing: "-0.04em"
  title:
    fontFamily: "\"Martian Mono\", ui-monospace, \"SFMono-Regular\", Menlo, monospace"
    fontSize: "clamp(1.35rem, 2.4vw, 2.1rem)"
    fontWeight: 700
    lineHeight: 1.25
    letterSpacing: "-0.03em"
  body:
    fontFamily: "\"Martian Mono\", ui-monospace, \"SFMono-Regular\", Menlo, monospace"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.7
    letterSpacing: "0em"
  label:
    fontFamily: "\"Martian Mono\", ui-monospace, \"SFMono-Regular\", Menlo, monospace"
    fontSize: "0.74rem"
    fontWeight: 600
    lineHeight: 1.4
    letterSpacing: "0.1em"
rounded:
  none: "0px"
  dot: "9999px"
spacing:
  gutter: "clamp(1.25rem, 4vw, 3.5rem)"
  section-y: "clamp(4rem, 9vw, 7rem)"
  panel-x: "1.6rem"
  panel-y: "1rem"
components:
  button-primary:
    backgroundColor: "{colors.phosphor-green}"
    textColor: "{colors.phosphor-ink}"
    rounded: "{rounded.none}"
    padding: "1.1em 1.5em"
  button-primary-hover:
    backgroundColor: "{colors.projector-black}"
    textColor: "{colors.phosphor-green}"
  button-outline:
    backgroundColor: "{colors.projector-black}"
    textColor: "{colors.phosphor-green}"
    rounded: "{rounded.none}"
    padding: "0.85em 1.2em"
  button-outline-hover:
    backgroundColor: "{colors.phosphor-green}"
    textColor: "{colors.phosphor-ink}"
  tag-live:
    backgroundColor: "{colors.buffer-charcoal}"
    textColor: "{colors.phosphor-green}"
    rounded: "{rounded.none}"
    padding: "0.2em 0.55em"
  tag-cued:
    backgroundColor: "{colors.buffer-charcoal}"
    textColor: "{colors.cue-amber}"
    rounded: "{rounded.none}"
    padding: "0.2em 0.55em"
---

# Design System: OmakaseBSD

## Overview

**Creative North Star: "The Algorave Console"**

OmakaseBSD treats the web surface as a live performance console projected onto a black wall: high-contrast phosphor signals, hairline magenta framing, step-sequencer notation, and OpenBSD man-page precision. It honors OpenBSD's terse, audited culture with warmth while placing it firmly inside a modern, cypherpunk, AI-native visual world.

Every element earns its presence through structure rather than decoration. There are no drop shadows, no rounded SaaS cards, no gradients, and no easing curves; state changes snap on a shared 96 BPM sixteenth-note clock (or immediately when reduced motion is enabled).

**Key Characteristics:**
- Pure projector-black ground with dark buffer surfaces and razor-sharp 0px corners.
- One self-hosted variable monospace family (`Martian Mono`) stretched wide and heavy for stage display, normal width for prose.
- High-discipline signal palette: phosphor green for live/active state, syntax magenta for structural framing and counter-statements, and amber reserved exclusively for the live step cursor and beat-quantized cues.
- Stepped, beat-quantized motion grammar driven by a single shared clock.

## Colors

The palette behaves like an oscilloscope and live-coding stage: absolute black field, two near-black buffer steps, and three high-contrast phosphor signals with strict semantic roles.

### Primary
- **Phosphor Green** (`#5cff3d`, paired with **Phosphor Ink** `#062000` on solid fills): Live status, active 0.1 milestones, primary display statements, interactive links, and primary call-to-action buttons.

### Secondary
- **Syntax Magenta** (`#ff45cf`): Structural stage framing, hairline section dividers, man-page section headings, inline code, and counter-statements in two-part headlines.

### Tertiary
- **Cue Amber** (`#ffb000`): Transient live-clock signal only — the active step cursor on playing lanes and a channel cued to swap on the next beat.

### Neutral
- **Projector Black** (`#000000`): Primary page ground and recessed ledger interiors.
- **Buffer Charcoal** (`#0a0b0a`): Secondary band ground for the live mixer console, menu section, caveats, and diffstat table.
- **Pane Dark** (`#121412`): Console header strip (`tonight's set`).
- **Hairline Rule** (`#2b2f2b`): Quiet structural dividers and default borders.
- **Grid Plum** (`#3a1534`): Low-contrast magenta-tinted row dividers inside the mixer, menu, roadmap, and ledgers.
- **Ink Primary** (`#e9eee7`): High-contrast headings, selected channel titles, and emphasis text.
- **Ink Body** (`#cdd3ca`): Long-form prose on dark grounds.
- **Ink Dim** (`#939b90`): Metadata, muted/planned courses, captions, and secondary labels.
- **Ink Ghost** (`#3b403a`): Dashed outlines for planned step bars and resting dot notation.

### Named Rules
**The Amber Discipline Rule.** Cue Amber (`#ffb000`) never marks static emphasis, decorative borders, or permanent tags. It appears only on the moving step cursor and on a channel cued for the next beat, so every flash of amber means something is happening in time right now.

**The No-Slate Rule.** Neutrals stay strictly on the black-green-charcoal axis (`#000000`, `#0a0b0a`, `#121412`). Never introduce cool blue-gray or slate tints.

## Typography

**Display Font:** Martian Mono (self-hosted WOFF2, fallback `ui-monospace, "SFMono-Regular", Menlo, monospace`)
**Body Font:** Martian Mono (same family, normal width)
**Label/Mono Font:** Martian Mono (tabular numerals enabled globally via `font-variant-numeric: tabular-nums`)

**Character:** A single variable monospace face carries the entire hierarchy by shifting width (`font-stretch: 112.5%` for display, headings, buttons, and channel names; `100%` for prose) and weight (`800` vs `400`), producing an unmistakably chunky, stage-scale silhouette without loading a second font family.

### Hierarchy
- **Display** (`800`, `clamp(2.6rem, 6.4vw, 6rem)`, `line-height: 1.02`, `letter-spacing: -0.04em`, `font-stretch: 112.5%`): Hero statement split into two stacked color blocks (green over magenta).
- **Headline** (`800`, `clamp(2rem, 5vw, 4.5rem)`, `line-height: 1.05`, `letter-spacing: -0.04em`, `font-stretch: 112.5%`): Major section titles and the full-width agent thesis statement.
- **Title** (`700`, `clamp(1.35rem, 2.4vw, 2.1rem)`, `line-height: 1.25`, `letter-spacing: -0.03em`): Man-page lead sentences and course names.
- **Body** (`400`, `15px` desktop / `14px` mobile, `line-height: 1.7`, `max-width: 68ch`): All prose paragraphs, explanations, and descriptions.
- **Label** (`600`, `0.72rem–0.78rem`, `letter-spacing: 0.08em–0.1em`, uppercase): Navigation links, status strip readouts, man-page section labels, and ledger keys.

### Named Rules
**The Single-Family Width Shift Rule.** Never introduce a sans-serif or serif companion font. Create contrast between display and body by combining `font-stretch: 112.5%`, `font-weight: 800`, and `-0.04em` tracking against `100%` normal-weight body copy.

## Layout

The page is a full-bleed vertical stack of edge-to-edge bands separated by 1px horizontal rules (`#ff45cf` between major shifts, `#2b2f2b` between quieter sections). Horizontal padding scales smoothly via `--pad: clamp(1.25rem, 4vw, 3.5rem)` with no centered narrow wrapper box.

- **Stage (Hero):** Asymmetric 2-column grid (`1.2fr 1fr`) at `min-height: calc(100svh - 4.4rem)` with a 1px magenta vertical divider separating the display statement on the left from the full-height live mixer console on the right.
- **Man-page Spine:** 2-column grid (`14rem 1fr`) mimicking `man(1)` indentation (`NAME`, `DESCRIPTION`, `CAVEATS`, `BUGS`, `SEE ALSO`), collapsing to 1 column at `<= 960px`.
- **The Menu:** 3-column course rows (`15rem 1fr 22rem`) pairing course name/status, prose explanation, and a `decided / open` ledger box. Collapses to 2 columns at `<= 1180px` and 1 column at `<= 700px`.
- **Responsive Breakpoints:** `1180px` (hide top-bar status, 2-col menu), `960px` (stack hero, man-page, statement, and release grids), `700px` (mobile type 14px, hide top nav, stack diffstat rows, wrap status strip cleanly), `420px` (hide top-bar CTA button so wordmark breathes).

## Elevation & Depth

This system is completely flat. Depth and grouping are communicated exclusively through surface value stepping (`#000000` -> `#0a0b0a` -> `#121412`) and 1px hairline borders (`#2b2f2b`, `#3a1534`, `#ff45cf`). Drop shadows and backdrop blur are never used.

### Named Rules
**The Zero-Shadow Rule.** Never add `box-shadow` blur or elevation layers. Active states use subtle dark-tint fills (`#141a12` for selected, `#1c1608` for cued) and 1px inset borders (`box-shadow: inset 0 0 0 1px ...`).

## Shapes

Every structural element uses razor-sharp `0px` corners: buttons, tags, tables, ledgers, mixer rows, and step bars. The sole circular form in the system is the `0.55rem` live status indicator dot (`border-radius: 50%`). Planned/unbuilt step bars use `1px dashed #3b403a` outlines instead of solid fills to distinguish planned work from in-progress layers at a glance.

## Components

Components feel like hardware-console switches and terminal tables: crisp 1px edges, stepped 2-frame hover inversions (`120ms steps(2)`), and unmistakable keyboard focus (`2px solid #5cff3d`, `outline-offset: 3px`).

### Buttons
- **Shape:** Sharp rectangle (`0px` radius), `1.5px solid #5cff3d` border, wide heavy uppercase label (`700`, `0.8rem`, `font-stretch: 112.5%`, `letter-spacing: 0.08em`).
- **Primary (Solid):** Phosphor Green (`#5cff3d`) fill with Phosphor Ink (`#062000`) text, `1.1em 1.5em` padding.
- **Secondary (Outline):** Transparent/black fill with Phosphor Green (`#5cff3d`) text and border, `0.85em 1.2em` padding in the sticky top bar.
- **Hover / Focus:** Hard 2-step color inversion (`120ms steps(2)`); solid becomes black-on-green-border, outline becomes solid green.
- **Text Action:** Unbordered wide uppercase green link with inline SVG triangle; shifts to Syntax Magenta on hover.

### Tags
- **Style:** Sharp `0px` rectangle with `1px solid` border, uppercase `0.72rem` label, `0.2em 0.55em` padding.
- **States:** Live/in-progress uses Phosphor Green border and text; planned uses Ink Dim; cued uses Cue Amber.

### Navigation
- Sticky top bar (`rgb(0 0 0 / 0.92)` over `1px solid #2b2f2b` bottom border) housing the `omakasebsd` wordmark with beat-linked square dot, live status cluster, uppercase anchor links, and outlined primary CTA.

### Live Mixer Console (Signature Component)
- Right-hand hero pane framed in `1px solid #ff45cf` hairlines (`set-head`, `ch-panel` top rule, and bottom `strip`).
- Six equal-height (`flex: 1`) channel tab buttons, each showing channel name, a 16-step `x . o` notation row above 16 vertical step bars, and a status tag (`0.1` or `planned`).
- Clicking or arrow-keying a channel cues it in Cue Amber (`cued` tag + `#1c1608` tint) and swaps the detail panel on the next beat boundary (instant under `prefers-reduced-motion: reduce`).
- Bottom status strip (`PLAYING · BAR 0001 · BEAT 1/4 · 96 BPM`) ticks in lockstep with the lanes and the ASCII `fugu(6)` figure.

### Decided / Open Ledger
- Recessed `#000000` box framed in `1px solid #3a1534` inside each menu course, presenting a two-row definition list (`decided` vs `open`) so each layer communicates concrete architectural status without duplicating the hero mixer.

### Diffstat Table
- Full-width `1px solid #2b2f2b` table on `#0a0b0a` ground with an uppercase magenta caption (`WHERE THE FORK TOUCHES OPENBSD`), green fork-change descriptions, and a magenta horizontal divider separating upstream unmodified components. Stacks to block rows on mobile (`<= 700px`) with matching `0.8rem 1.1rem` caption padding.

### Desktop Pictures
- Real screens only: the image of a Try OmakaseBSD release, booted in a VM with nothing personal on the screen and captured with QEMU's `screendump`. Take them again when the desktop looks different.
- They show only our own drawn wallpapers. Do not show Puffy: where fastfetch still draws OpenBSD's logo, that is Puffy, so use `omarchy-show-logo`. btop reports 163 PiB of swap on OpenBSD, so leave it out.
- Flat, `1px solid #2b2f2b` border, green on hover. WebP in widths 800, 1600 and full size, lazy loaded, each opened by a button in a native popover over the whole page (`.shot-full`). It works without JavaScript, and one click anywhere or Esc closes it. Do not link to the image file.

### USB Guide Rows
- One `<details>` row per system, closed, `[+]`/`[-]` in magenta. They work without JavaScript. The id is on the steps inside (`#usb-linux`), so a link to it opens the row.
- The checksum commands and the warning that `dd` overwrites the drive stay outside the rows.

## Logo

The mark is an original pixel fugu (`web/logo.svg`, `web/favicon.svg` for the header mark): phosphor green body, amber belly, magenta tail, square cells. It rests puffed; the header mark bursts once on hover or focus, and the `fugu(6)` figure puffs, bursts and reassembles on the clock. Reduced motion leaves it still. The amber belly is the one static use of Cue Amber.

`web/logo-static.png` is the official logo wherever the animated mark does not fit: the fugu caught mid-burst, 600×600 on black, in the palette's green, amber, magenta and white. It is the GitHub organization avatar (uploaded by hand, GitHub has no API for that). `web/favicon.png` (64 px) and `web/apple-touch-icon.png` (180 px) are scaled from it. Regenerate them after changing it:

    magick web/logo-static.png -filter box -resize 64x64 -strip web/favicon.png
    magick web/logo-static.png -filter box -resize 180x180 -strip web/apple-touch-icon.png
    oxipng -o max --strip all -Z web/favicon.png web/apple-touch-icon.png

## Do's and Don'ts

### Do:
- **Do** keep all motion stepped (`steps(2)` or clock-quantized ticks) and disable clock animation under `prefers-reduced-motion: reduce`.
- **Do** reserve Cue Amber (`#ffb000`) strictly for the live step cursor and cued channel transitions.
- **Do** theme native browser surfaces (`::selection` in magenta/black, `:focus-visible` in green, `caret-color` in green, `color-scheme: dark`).
- **Do** label planned capabilities honestly (`planned`, `planned · next`, `planned · then`) and never present unbuilt features as shipped.
- **Do** self-host `Martian Mono` WOFF2 files and keep zero third-party requests, except the Nostr section, which reads public relays and the profile picture (`nostr-live.js`, vendored; media in posts stays as links).

### Don't:
- **Don't** add border-radius, drop shadows, glass blur, or gradient fills to any container or headline.
- **Don't** introduce a second font family or fall back to system sans-serif for display headings.
- **Don't** use OpenBSD's official logo or Puffy artwork, or imply upstream affiliation.
- **Don't** add smooth easing curves (`ease-in-out`) to clock-driven transitions; this world steps on the beat.
- **Don't** repeat decorative step-sequencer lanes in sections where structured content (like `decided / open` ledgers) communicates more.
