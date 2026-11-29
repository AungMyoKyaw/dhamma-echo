---
version: "2.0"
name: Dhamma Echo — Bagan Manuscript
description: A quiet native desktop listening room for Myanmar Dhamma talks, built in pure Rust with GPUI Kit 0.11 using the Bagan Manuscript ("Monastic Lacquer & Raw Cotton") design system.
colors:
  paper: "#FAF8F3"
  surface: "#FFFFFF"
  surface-soft: "#F2EFE7"
  ink: "#1A1918"
  ink-muted: "#635E57"
  ink-subtle: "#8A8378"
  lacquer: "#B24A2B"
  lacquer-strong: "#8F371D"
  lacquer-soft: "#F5E4DC"
  on-lacquer: "#FAF8F3"
  gold: "#9A742B"
  gold-soft: "#F4ECDB"
  sage: "#4E6E58"
  sage-soft: "#E4EFE7"
  rule: "#E3DDD2"
  danger: "#A63329"
  danger-soft: "#F8E2DF"
  video-canvas: "#000000"
  on-video-canvas: "#FFFFFF"
  paper-dark: "#141210"
  surface-dark: "#1D1A17"
  surface-soft-dark: "#26221E"
  ink-dark: "#F3EFE8"
  ink-muted-dark: "#A69E92"
  ink-subtle-dark: "#7A7368"
  lacquer-dark: "#E38A6B"
  lacquer-strong-dark: "#F0A58B"
  lacquer-soft-dark: "#3A241C"
  on-lacquer-dark: "#141210"
  gold-dark: "#D4B06A"
  gold-soft-dark: "#332B1B"
  sage-dark: "#86B394"
  sage-soft-dark: "#1F3025"
  rule-dark: "#332E28"
  danger-dark: "#F28B82"
  danger-soft-dark: "#3B1E1C"
typography:
  display:
    fontFamily: "Source Serif 4"
    fontSize: "28px"
    fontWeight: 600
    lineHeight: 1.2
  heading:
    fontFamily: "Source Serif 4"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: 1.25
  body:
    fontFamily: "System UI / Myanmar Sans"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "System UI / Myanmar Sans"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1.35
rounded:
  control: 8px
  card: 12px
  badge: 6px
  pill: 9999px
spacing:
  page-max: 1200px
  sidebar: 236px
  sidebar-collapsed: 72px
  player-height: 82px
  min-window: "860x620"
---

## Overview

**Bagan Manuscript ("Monastic Lacquer & Raw Cotton")** is the unified visual system for Dhamma Echo across desktop (pure Rust / GPUI Kit 0.11) and mobile (Flutter). The interface feels like a quiet, well-kept Burmese monastic library: warm raw-cotton paper, crisp white manuscript cards, warm hairline rules, monastic lacquer red-ochre for primary action and active state, muted gold for featured teachers and metadata accents, and calm sage for offline/privacy reassurance.

There is no visual noise — no gradients, no glassmorphism, no neon, no decorative drop shadows. The 47,000+ talk catalogue is the focus, and the chrome stays calm and legible across both light (Raw Cotton) and dark (Monastic Lacquer) appearances.

**Platform.** Native cross-platform desktop application built in Rust with **GPUI Kit 0.11** for macOS, Linux, and Windows. Native window titlebar chrome (`TitleBar`), native system appearance tracking (`System / Light / Dark`), native media playback (macOS `AVFoundation`, portable `rodio`/`symphonia`), and platform-native modifier labels (`⌘` on macOS, `Ctrl` on Windows/Linux).

## Colors

Source of truth: `crates/theme/src/lib.rs` (`BaganTokens`).

### Surfaces & Ink

| Token | Light (Raw Cotton) | Dark (Monastic Lacquer) | Role |
|---|---|---|---|
| `paper` | `#FAF8F3` | `#141210` | App canvas and titlebar background |
| `surface` | `#FFFFFF` | `#1D1A17` | Primary cards, list containers, popovers, player bar |
| `surface_soft` | `#F2EFE7` | `#26221E` | Sidebar background, hover wash, muted chips |
| `ink` | `#1A1918` | `#F3EFE8` | Primary text |
| `ink_muted` | `#635E57` | `#A69E92` | Secondary text, teacher names, timestamps, counts |
| `ink_subtle` | `#8A8378` | `#7A7368` | Tertiary metadata and disabled hints |
| `rule` | `#E3DDD2` | `#332E28` | 1px structural hairline borders and row dividers |

### Semantic Accents

| Token | Light | Dark | Role |
|---|---|---|---|
| `lacquer` / `lacquer_strong` | `#B24A2B` / `#8F371D` | `#E38A6B` / `#F0A58B` | Primary CTA, active sidebar item, active track highlight, focus ring |
| `lacquer_soft` / `on_lacquer` | `#F5E4DC` / `#FAF8F3` | `#3A241C` / `#141210` | Active row tint, video/eBook badge fill, ink on lacquer buttons |
| `gold` / `gold_soft` | `#9A742B` / `#F4ECDB` | `#D4B06A` / `#332B1B` | Featured teacher border/accent, audio format badges |
| `sage` / `sage_soft` | `#4E6E58` / `#E4EFE7` | `#86B394` / `#1F3025` | Offline/downloaded badge, local-first privacy card |
| `danger` / `danger_soft` | `#A63329` / `#F8E2DF` | `#F28B82` / `#3B1E1C` | Playback/download errors, destructive hover states |

### Teacher Seal Palette

For teachers without an embedded portrait (`assets/teachers/{id}.png`), `BaganTokens::seal_tint(is_dark, id)` deterministically assigns one of 6 muted manuscript seal pairings (lacquer, gold, sage, plum, slate, umber) for circular monogram avatars.

## Typography

Two typographic voices:

- **Display & Section Headings (`Source Serif 4`)**: Bundled in `assets/fonts/source-serif-4-latin.ttf` and registered via `register_bundled_fonts`. Used strictly for `page_title` (28px Semibold), `section_heading` (22px Semibold), sidebar brand title, and teacher monogram seals.
- **UI & Body (System UI / Myanmar Sans)**: Used for talk titles, teacher names, metadata, buttons, search inputs, and labels.
- **Bilingual Myanmar (`my-MM`) Discipline**:
  - Every user-visible string, placeholder, notification, shortcut description, and count must respect `Locale::EnUs` and `Locale::MyMm` via `crates/i18n`.
  - Numbers, durations, and byte sizes localize digits (`format_number`, `format_duration`, `format_bytes`).
  - Containers holding Burmese text must allow enough vertical clearance so stacked Myanmar diacritics never clip.
  - Never use all-caps styling on Burmese text.

## Layout & Shell

Three-region native desktop shell (minimum window `860×620`, default `1240×820`):

1. **TitleBar**: Native window chrome with contextual back navigation, route breadcrumb, quick theme toggle, and keyboard shortcuts (`?`) trigger.
2. **Sidebar** (`236px` expanded, `72px` collapsed via `Cmd+B`): Brand mark, Quick Jump (`Cmd+K`) trigger, 6 primary routes (Home, Explore, Teachers, Collections, Library, Settings), and Collapse toggle. Collapsed state shows icon-only buttons with tooltips.
3. **Main Canvas**: Centered readable measure (`max-width: 1200px` on wide displays) with consistent padding and native scrollbars. Virtualized lists (`v_virtual_list`) power large catalogues (Explore, Collection Detail).
4. **Bottom Player Bar** (`82px` height): Anchored across the bottom with track info + favorite + error/retry on the left, transport (`-15s`, Play/Pause, `+15s`, buffering spinner, Next) + scrubber in the center, and playback speed, volume/popovers, video fullscreen, and Up Next queue sheet trigger on the right.

## Shapes & Elevation

- **Flat surface hierarchy**: `paper` → `surface` with `1px` `rule` borders. No decorative drop shadows on cards or list rows.
- **Radius grammar**:
  - `6px`: format and status badges (`MP3`, `MP4`, `PDF`, `Downloaded`), keycap chips.
  - `8px`: controls, buttons, inputs, sidebar nav items, queue rows.
  - `12px`: grouped cards (resume card, teacher cards, collection cards, settings sections, list containers).
  - `9999px`: circular avatars and play controls.

## Do's and Don'ts

**Do**
- Keep `crates/theme/src/lib.rs` (`BaganTokens`) as the single source of truth for all colors — never hardcode hex values inside view files except the video canvas (`#000000` / `#FFFFFF`).
- Render real embedded portraits from `assets/teachers/{id}.png` when present; fall back to `BaganTokens::seal_tint` monograms.
- Keep list rows scannable, calm, and directly clickable to play.
- Show explicit loading, empty (with query echo + CTA), and error (with retry + dismiss) states on every async surface.
- Localize 100% of strings, placeholders, toasts, and numeric counters in both `en-US` and `my-MM`.

**Don't**
- Don't introduce gradients, glassmorphism, glow, or drop shadows on cards.
- Don't let fixed-width wrapping grids leave ragged empty margins or clip Myanmar glyphs inside tight fixed-height boxes.
- Don't silently truncate catalogues without pagination or a clear "Load more" / "View all" path.
- Don't execute destructive actions (`Clear queue`, `Remove download`) without confirmation or an Undo path.
