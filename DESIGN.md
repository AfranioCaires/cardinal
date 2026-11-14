---
name: Cardinal
description: Native, keyboard-first database modelling workbench (Heuser ER, logical, SQL). Cool-neutral shell, one accent, ink-on-sheet canvas.
colors:
  # Default family, light mode (Tokens::light in crates/cardinal/src/theme.rs)
  cobalt: "#2448D8"
  cobalt-hover: "#1C3CBF"
  cobalt-text: "#1F40C8"
  on-cobalt: "#FFFFFF"
  cobalt-wash: "#E5EBFD"
  chrome: "#ECEEF2"
  panel: "#F6F7F9"
  raised: "#FFFFFF"
  hover: "rgba(26, 34, 51, 0.06)"
  hairline: "#DCE0E7"
  hairline-strong: "#C5CBD6"
  text: "#171A21"
  text-muted: "#535B69"
  text-faint: "#687080"
  danger: "#B8322A"
  danger-wash: "#FBECEA"
  warning: "#8A5A00"
  success: "#1D7046"
  sheet: "#FFFFFF"
  grid: "#D3D8E1"
  ink: "#15171C"
  ink-muted: "#5C6370"
  shape-fill: "#FFFFFF"
  header-fill: "#F1F3F7"
  selection: "#2448D8"
  selection-wash: "rgba(36, 72, 216, 0.08)"
  # Default family, dark mode (Tokens::dark)
  cobalt-dark: "#5B7CFF"
  cobalt-hover-dark: "#7390FF"
  cobalt-text-dark: "#8EA5FF"
  on-cobalt-dark: "#0B1030"
  cobalt-wash-dark: "#222C4F"
  chrome-dark: "#16181C"
  panel-dark: "#1B1E23"
  raised-dark: "#23272E"
  hover-dark: "rgba(232, 236, 244, 0.06)"
  hairline-dark: "#2C3038"
  hairline-strong-dark: "#3A3F49"
  text-dark: "#E7E9ED"
  text-muted-dark: "#A3A9B4"
  text-faint-dark: "#8A919E"
  danger-dark: "#F07167"
  danger-wash-dark: "#3A2022"
  warning-dark: "#E0B252"
  success-dark: "#5DCB8E"
  sheet-dark: "#111316"
  grid-dark: "#2A2E35"
  ink-dark: "#E9EBEF"
  ink-muted-dark: "#9AA1AD"
  shape-fill-dark: "#17191D"
  header-fill-dark: "#1E2126"
  selection-dark: "#6F8CFF"
  selection-wash-dark: "rgba(111, 140, 255, 0.12)"
typography:
  headline:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "26px"
    fontWeight: 600
  title:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "13.5px"
    fontWeight: 500
  body:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "13px"
    fontWeight: 400
  body-control:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "12.5px"
    fontWeight: 400
  label:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "11.5px"
    fontWeight: 400
  label-strong:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "11.5px"
    fontWeight: 600
  caption:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "11px"
    fontWeight: 400
  type-chip:
    fontFamily: "Segoe UI, .SystemUIFont, Inter, sans-serif"
    fontSize: "10.5px"
    fontWeight: 600
  mono:
    fontFamily: "Cascadia Mono, Menlo, Fira Mono, DejaVu Sans Mono, monospace"
    fontSize: "12.5px"
    fontWeight: 400
  mono-kbd:
    fontFamily: "Cascadia Mono, Menlo, Fira Mono, DejaVu Sans Mono, monospace"
    fontSize: "11px"
    fontWeight: 400
rounded:
  chip: "3px"
  row: "4px"
  control: "5px"
  container: "6px"
  large: "8px"
  palette: "10px"
spacing:
  "2": "2px"
  "4": "4px"
  "6": "6px"
  "8": "8px"
  "10": "10px"
  "12": "12px"
  rail: "44px"
  inspector: "280px"
  status: "24px"
components:
  button-primary:
    backgroundColor: "{colors.cobalt}"
    textColor: "{colors.on-cobalt}"
    typography: "{typography.body-control}"
    rounded: "{rounded.control}"
    padding: "0 10px"
    height: "26px"
  button-primary-hover:
    backgroundColor: "{colors.cobalt-hover}"
  button-quiet:
    textColor: "{colors.text}"
    typography: "{typography.body-control}"
    rounded: "{rounded.control}"
    padding: "0 10px"
    height: "26px"
  button-quiet-hover:
    backgroundColor: "{colors.hover}"
  button-danger:
    textColor: "{colors.danger}"
    typography: "{typography.body-control}"
    rounded: "{rounded.control}"
    padding: "0 10px"
    height: "26px"
  button-danger-hover:
    backgroundColor: "{colors.danger-wash}"
  icon-button:
    textColor: "{colors.text-muted}"
    rounded: "{rounded.control}"
    size: "28px"
  icon-button-active:
    backgroundColor: "{colors.cobalt-wash}"
    textColor: "{colors.cobalt-text}"
  rail-tool:
    textColor: "{colors.text-muted}"
    rounded: "{rounded.container}"
    size: "32px"
  rail-tool-active:
    backgroundColor: "{colors.cobalt-wash}"
    textColor: "{colors.cobalt-text}"
  tab:
    textColor: "{colors.text-muted}"
    typography: "{typography.body-control}"
    rounded: "{rounded.control}"
    padding: "0 4px 0 10px"
    height: "26px"
  tab-active:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.text}"
  menu-box:
    backgroundColor: "{colors.raised}"
    rounded: "{rounded.container}"
    padding: "4px"
    width: "190px"
  menu-row:
    textColor: "{colors.text}"
    typography: "{typography.body-control}"
    rounded: "{rounded.row}"
    padding: "0 8px"
    height: "28px"
  menu-heading:
    textColor: "{colors.text-muted}"
    typography: "{typography.caption}"
    padding: "6px 8px 2px"
  segmented-track:
    backgroundColor: "{colors.chrome}"
    rounded: "{rounded.container}"
    padding: "2px"
    height: "26px"
  segmented-item-selected:
    backgroundColor: "{colors.raised}"
    textColor: "{colors.text}"
    typography: "{typography.mono}"
    rounded: "{rounded.row}"
  chip-brmodelo:
    backgroundColor: "{colors.cobalt-wash}"
    textColor: "{colors.cobalt-text}"
    typography: "{typography.type-chip}"
    rounded: "{rounded.chip}"
    padding: "0 5px"
  status-bar:
    backgroundColor: "{colors.chrome}"
    textColor: "{colors.text-muted}"
    typography: "{typography.label}"
    padding: "0 10px"
    height: "24px"
  command-palette:
    backgroundColor: "{colors.raised}"
    rounded: "{rounded.palette}"
    width: "560px"
---

# Design System: Cardinal

Recorded from the built code in `crates/cardinal` (theme.rs, themes.rs, ui.rs, shell/*, canvas/mod.rs, panels/palette.rs) and the brand folder `crates/cardinal/assets/logo`. The frontmatter is normative. The "Proposed (not built)" section at the end is the only place where planned work appears.

## Overview

**Creative North Star: "The Drafting Workbench"**

Cardinal is a native modelling tool. It is not a web dashboard. The shell is a quiet, cool-neutral frame: gray with a trace of blue, hairline separators and dense rows. The canvas inside it is ink on a sheet. One accent marks what is selected, focused or primary, and nothing else. State colours (danger, warning, success) appear only for state. The craft bar is the category standard: Zed's shell, Figma's canvas and inspector, dbdiagram's schema clarity.

Density is Zed-like. Controls are 26 px, rows 28 px, the rail 44 px and the status bar 24 px, at a 13 px system UI face. Depth comes from tonal layering (chrome, then panel, then raised) and 1 px hairlines. Floating surfaces (popovers, the command palette, dialogs, comment cards) are the only things that cast a shadow. Light and dark are both first-class: every token is defined by hand for each mode, and nothing is computed by inverting.

The start screen has no cards and no hero. It is a 560 px column of keyboard-labelled actions and a recent-files list.

**Key Characteristics:**
- A cool-neutral shell in three tonal layers (chrome, panel, raised), separated by 1 px hairlines.
- One accent, used only for selection, focus, the active tool and the primary action.
- Ink-on-sheet canvas: 1.5 px notation strokes on a low-contrast dot grid.
- Native system UI face at 13 px, with monospace for keys, types, zoom and SQL.
- Shadows only on floating surfaces.
- Keyboard hints (mono, 11 px) sit beside every primary entry point.

## Colors

Cool, low-chroma neutrals carry the shell. A single saturated accent (deep cobalt in the default family) does the work of selection and action.

### Primary
- **Deep Cobalt** (`cobalt`, `cobalt-dark`): the primary button fill, the active rail tool and icon button (on `cobalt-wash`), the toggle track when on, the input ring and caret, and the canvas selection stroke. `cobalt-text` is the readable variant for accent-coloured text and glyphs on panels and washes. `on-cobalt` is the text on a cobalt fill. `cobalt-wash` is the tinted ground for the active state, the brModelo chip and the recovery banner.

### Neutral
- **Chrome** (`chrome`): the title bar, tool rail, status bar and segmented track.
- **Panel** (`panel`): side panels, the start screen ground, the active tab and the command button field.
- **Raised** (`raised`): popovers, rail menus, the command palette and the selected segment.
- **Hover wash** (`hover`): a translucent tint for hover on every row and button. It is never a solid colour.
- **Hairline / Hairline Strong** (`hairline`, `hairline-strong`): `hairline` is used for separators and container borders. `hairline-strong` is used for control borders (quiet and danger buttons, inputs, swatch rims) and the scrollbar thumb.
- **Text / Muted / Faint** (`text`, `text-muted`, `text-faint`): primary copy, secondary copy (labels, kbd hints, inactive tools and tabs), and disabled text.

### Semantic (state only)
- **Danger** (`danger`, `danger-wash`): destructive buttons and error status messages. Error messages stay in the status bar until replaced.
- **Warning** (`warning`) and **Success** (`success`): status tones. `success` colours the "Ok" status message.

### Canvas
- **Sheet / Ink** (`sheet`, `ink`, `ink-muted`): the diagram paper and notation strokes. `shape-fill` fills shapes and `header-fill` fills table headers.
- **Grid** (`grid`): dots (the default) or lines at 0.55 of the token alpha.
- **Selection** (`selection`, `selection-wash`): `selection` is the outline stroke and `selection-wash` is the highlighted field row. In the default family it equals the accent (dark mode uses a lighter `selection-dark`).

### Theme model: Family × Mode × Accent (built)
`themes.rs` combines three independent choices, and the theme menu on the tool rail shows all of them at once:

- **Family:**
  - `cardinal`, the default. It uses the frontmatter values in light mode and the `-dark` values in dark mode.
  - `solarized`.
- **Mode:** `light`, `dark` or `system`. `system` follows the OS.
- **Accent:** a palette swapped over the family's neutrals. Each accent defines `accent`, `accent_hover`, `accent_text`, `on_accent`, `accent_wash` and `selection` for light and dark.
  - `cardinal`: `blue` (the default, equal to cobalt), `indigo`, `violet`, `teal`, `graphite`, `cardinal` and `orange`.
  - `solarized`: the eight Solarized hues, adjusted for contrast.
- **Selection rule:** when an accent is under 2:1 against `ink`, selection stays blue. This applies to graphite in light and dark, teal in dark and orange in dark.
- **Older settings:** the theme ids saved by earlier versions (`claro`, `escuro`, `solarized-claro`, `solarized-escuro`) still load.

The Solarized values are built in `Tokens::solarized_light` and `Tokens::solarized_dark`. Both use the canonical blue `#268BD2` as the accent and selection. Light uses base3 paper `#FDF6E3` with base02 text `#073642`. Dark uses base03 paper `#002B36` with text `#A6B3B3`, one step lighter than canonical base1 for small labels. The full token set lives in `theme.rs`, and it is not repeated here.

### Named Rules
**The One Accent Rule.** The accent marks selection, focus, the active tool and the single primary action per view. It is never used for decoration, headings or category colour.

**The Hand-Tuned Pair Rule.** Every token is defined explicitly for light and for dark. Do not derive a dark value by inverting a light one.

**The Wash, Not Fill Rule.** Active and hover states are tints (`hover`, `cobalt-wash`) behind content that keeps its colour. Solid accent fill is reserved for the primary button and the toggle track.

## Typography

**Body Font:** the platform's system UI face. Segoe UI on Windows, the system font (`.SystemUIFont`) on macOS, and bundled Inter on the web build and on Linux.
**Mono Font:** Cascadia Mono on Windows, Menlo on macOS, Fira Mono on the web and DejaVu Sans Mono on Linux.

**Character:** the app speaks in the native voice of the operating system. Monospace marks anything the user types or presses: shortcuts, cardinalities, zoom and SQL.

### Hierarchy
- **Headline** (600, 26 px): the product name on the start screen only.
- **Title** (500, 13.5 px): start-screen action labels. At 400 weight, 13.5 px is also used for the start-screen subtitle.
- **Body** (400, 13 px, `UI_SIZE`): the base size for the whole shell and gpui-component widgets. It also sets recent-file names.
- **Body Control** (400, 12.5 px): button labels (weight 500 on Primary), tab titles, menu rows and toggle rows.
- **Label** (400, 11.5 px): the status bar, paths in the recent list and dense panel text. **Label Strong** (600, 11.5 px) is for section labels such as "Recentes".
- **Caption** (400, 11 px): rail menu headings.
- **Type Chip** (600, 10.5 px): the diagram-type code in tabs, translated per language (CON, LOG, FLW, ACT, WBS, FRE in English), drawn in `cobalt-text` when the tab is active. At 400 weight, the same size is used for the legacy "brModelo 3" chip on the start screen.
- **Mono** (12.5 px): mono text in inputs and segmented choices (12 px there). **Mono Kbd** (11 px): shortcut hints.
- Canvas labels use 11.5 px inside notation shapes and fit down when the room is short.

### Named Rules
**The Mono Means Input Rule.** Monospace is used only for keys, shortcuts, types, cardinalities, zoom and code. Prose and labels never use it.

## Layout

The window is a fixed frame around a canvas:
- **Title bar:** the brand mark, document tabs, a new-tab button, the "Comandos" palette button (with Ctrl K) and, at the right edge, the single primary action.
- **Left rail:** 44 px of tool buttons. Display settings (canvas background, theme, organise) are pinned to the rail's foot.
- **Centre:** the canvas.
- **Right:** a 280 px inspector.
- **Bottom:** a 24 px status bar.

**Spacing:** the rhythm uses steps of 2 px (2, 4, 6, 8, 10, 12). Gaps of 2 px appear between rail tools, tabs and segments. 6 to 8 px is used inside controls. The 10 px step is the edge padding of the title bar cluster and the status bar. Separators in the rail are 20 × 1 px hairlines with 4 px of vertical margin.

**Heights:** 24 px for the status bar, 26 px for buttons, tabs, the palette button and segmented controls, and 28 px for menu rows, toggle rows and icon buttons. Rail tools are 32 px. Start-screen rows are 36 px for recent files and 44 px for actions.

**Start screen:** a centred column 560 px wide, with 88 px of top padding and 48 px at the bottom. Rows bleed 12 px into the gutter so the hover wash extends past the text edge.

**Canvas grid:** the base step is 20 diagram units, doubled until it is at least 12 px on screen. There are three backgrounds: Pontos (dots, the default), Quadriculado (lines) and Liso (plain).

## Elevation & Depth

The shell is flat and tonal. Depth is read from the chrome → panel → raised layering and from 1 px hairlines. gpui-component's own shadows are turned off (`th.shadow = false`). Shadows appear only on surfaces that float above the work area. Each mode carries its own shadow colour: light uses a cool navy at 0.16 alpha, Solarized light a warm brown at 0.14, and both dark modes black at 0.5.

### Shadow Vocabulary
- **Popover** (gpui `shadow_md`): the rail menus and the minimap.
- **Overlay** (`0 12px 32px` in the shadow token colour): the command palette, plus confirm and connect dialogs and comment cards, which use the same token with their own offsets.

### Named Rules
**The Float-Only Shadow Rule.** A surface casts a shadow only if it floats over the canvas or shell (a popover, palette, dialog or comment card). Docked panels, bars and rows never do.

## Shapes

Corners are small and graded by size: 3 px for chips and swatches, 4 px for rows inside containers, 5 px for controls (buttons, tabs, icon buttons), 6 px for containers and rail tools, 8 px for gpui `radius_lg` and the toggle track, and 10 px for the command palette. Borders are always 1 px. Separators use `hairline` and control borders use `hairline-strong`. Notation on the canvas is stroked at 1.5 px (`STROKE`). The selection outline is 1.25 px at screen scale, hover outlines are 1 px with the selection colour at 0.45 alpha, and resize handles are `sheet`-filled squares stroked in `selection`.

## Components

### Buttons
Dense and plain, they look like they belong in a native toolbar.
- **Shape:** 26 px high with 10 px of horizontal padding, a 6 px gap and gently rounded corners (5 px).
- **Primary:** a cobalt fill with `on-cobalt` text at weight 500. Hover moves to `cobalt-hover`. There is one per view: "Converter para lógico" on conceptual diagrams and "Gerar SQL" / "Fechar SQL" on logical ones. Its Ctrl ↵ hint is tinted `on-cobalt`.
- **Quiet:** `text` with a 1 px `hairline-strong` border and the hover wash.
- **Danger:** `danger` text with a `hairline-strong` border. Hover moves to `danger-wash`.
- **Icon button:** a 28 px square at 5 px radius with a 15 px icon in `text-muted`. When active, the icon turns `cobalt-text` on `cobalt-wash`.

### Tabs (title bar)
26 px high, at most 220 px wide, with 10 px of padding on the left and 4 px on the right. Each tab holds the type chip, the title and an 18 px close slot. That slot shows a 7 px `text-muted` dot when the document is unsaved and a 12 px X otherwise. The active tab takes a `panel` fill with a `hairline` border. Inactive tabs show only the hover wash.

### Tool Rail
44 px wide on `chrome`, with a right hairline. Tools are 32 px squares at 6 px radius, each with an 18 px glyph painted as a path in the notation's own stroke language. Active tools are `cobalt-text` on `cobalt-wash`. Every tool's tooltip shows its label and its one-key shortcut. Hairline separators split the tool groups.

### Rail Menus (popover)
- **Box:** 190 px wide, 4 px padding, 6 px radius, `raised` with a `hairline` border and the popover shadow. It is anchored 6 px to the right of the rail, and its bottom is aligned to the rail button that opens it.
- **Heading:** 11 px `text-muted`, padded 6 / 8 / 2 px.
- **Row:** 28 px, 8 px padding, 8 px gap, 4 px radius, 12.5 px `text`. A 14 px slot holds the `cobalt-text` check mark. An optional 16 px swatch follows: the theme's `sheet` at 3 px radius with a `hairline-strong` rim and a 6 px dot of the theme's `accent`. The label truncates.
- The theme menu currently lists the four catalogue entries flat.

### Segmented Control
A 26 px track in `chrome` with a `hairline` border, 2 px padding and a 6 px radius. Segments are 4 px radius in 12 px mono. The selected segment is `raised` and `text`. The others are `text-muted` with the hover wash.

### Toggle
A 28 px row in label-and-switch form. The track is 26 × 15 px: `cobalt` when on and `hairline-strong` when off. The knob is 11 px: `on-cobalt` when on and `raised` when off. A disabled toggle shows `text-faint` text and a track at 0.5 opacity.

### Chips
- **brModelo chip:** "brModelo 3" in the start list and the imported-file label in the status bar. It is `cobalt-text` on `cobalt-wash`, 3 px radius, 10.5 to 11 px. It names the legacy file format, so it stays when the product is renamed.
- **Type chip:** the bare 10.5 px semibold code in tabs. It has no fill.

### Status Bar
24 px on `chrome` with a top hairline and 10 px padding. Text is 11.5 px with 12 px gaps. The left side shows the diagram type, the brModelo chip, the selection count and the transient status message, which stays for 8 s (errors persist). The right side shows autosave state, the element count and the zoom in mono, which is clickable to fit.

### Command Palette
560 px wide and at most 480 px tall, 10 px radius, `raised` with a `hairline-strong` border and the overlay shadow. It opens from Ctrl K or from the title-bar "Comandos" field, which is 26 px, `panel`-filled and bordered with a search icon and a kbd hint.

### Brand Mark
The mark is the crow's foot of cardinality notation (one-to-many), drawn on a 64-unit grid:
- **Shaft:** from (6,32) to (34,32).
- **Prongs:** three prongs run from (34,32) to x = 58, at y 12, 32 and 52.
- **"One" bar:** at x = 20, from y = 22 to y = 42, in the active accent.
- **Stroke:** 5 units wide with round caps and joins. The stroke thickens in the app icon (6 from 48 px, with tuned weights at 32 and 24 px), and the 16 px icon is hand-drawn on the pixel grid.
- **Name:** in the wordmark, the name is lowercase Inter SemiBold. The stroke width equals the letter stem and the prong height equals the text height.
- **Accent:** the "one" bar always takes the active palette's `accent`: the light value on light grounds and the dark value on dark grounds.
- **Source:** the SVG assets are hand-written. Every PNG and the `.ico` are generated by `generate.py`.
- **In the app:** `brand_mark_sized()` in `shell/titlebar.rs` paints the same geometry, with the "one" bar in the active accent.

## Do's and Don'ts

### Do:
- **Do** take every colour from `Tokens`, and define any new token for all four built themes.
- **Do** keep the accent to selection, focus, the active tool and one primary action per view.
- **Do** build dense controls on the existing heights (24 / 26 / 28 / 32 px) and radii (3 / 4 / 5 / 6 / 8 / 10 px).
- **Do** separate regions with 1 px `hairline`, and border controls with `hairline-strong`.
- **Do** show keyboard shortcuts in 11 px mono `text-muted` next to entry points and in tooltips.
- **Do** keep canvas notation at 1.5 px ink strokes, and keep selection visibly distinct from ink.

### Don't:
- **Don't** put a shadow on docked panels, bars, rows or tabs. Shadows are for floating surfaces only.
- **Don't** add cards or a hero to the start screen. It is a column of actions and recent files.
- **Don't** use semantic colours (danger, warning, success) for anything but state.
- **Don't** set prose or labels in monospace.
- **Don't** derive dark values by inverting light ones.
