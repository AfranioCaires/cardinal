# Cardinal mark

Symbol: the crow's foot of the cardinality notation (one-to-many).
Geometry on a 64-unit grid:

- stem `(6,32) → (34,32)`
- three prongs leaving `(34,32)` and ending at `x = 58`, at `y` 12, 32 and 52
- the "one" bar at `x = 20`, from `y = 22` to `y = 42`, in the accent colour
- stroke width 5, round caps and joins (standalone symbol)
- in the icon the stroke thickens to stay legible: 6 from 48 px up, and its
  own tuning at 32 and 24 px (`icon_params` in `generate.py`); 16 px is
  drawn by hand on the pixel grid (`icon16`), with a 2 px stem and the "one"
  bar as a 2 px column in the accent colour

## Files

| File | Use |
|---|---|
| `cardinal-mark.svg` / `cardinal-mark-dark.svg` | symbol with blue accent, for light / dark backgrounds |
| `cardinal-mark-mono.svg` / `cardinal-mark-mono-dark.svg` | single-colour symbol (print, stamp, favicon) |
| `cardinal-icon.svg` | app icon (dark rounded square) |
| `cardinal-icon-{16..512}.png` | rasterised icon (16 px fitted to the pixel grid) |
| `cardinal.ico` | Windows icon (16 to 256 px) |
| `cardinal-mark-512.png` / `-dark-512.png` / `-mono-512.png` / `-mono-dark-512.png` | symbol as transparent PNG |
| `cardinal-cover-{dark,light}-1200x627.png` | cover for posts and links (logo with the name) |

In the logo with the name, the name is lowercase Inter SemiBold. The symbol's
stroke width equals the stem of the letters and the prong height equals the
text height.

Source: every PNG and the `.ico` here come from `generate.py`; do not edit the
PNGs by hand. The SVGs are hand-written and must match `SEGMENTS`/`BAR` in the
script. To regenerate: `python generate.py . ../fonts/Inter-SemiBold.ttf`
(needs Pillow).

## Accent palettes (app themes)

Same fields as `Tokens` in `src/theme.rs`. The rest of the theme
(backgrounds, text, canvas, danger…) does not change between palettes.
`selection_wash` = `selection` with alpha 0.08 in light and 0.12 in dark
(Solarized: 0.10 and 0.16, as in `theme.rs`). All pass 4.5:1 on buttons
(`accent` × `on_accent`) and on text (`accent_text` × `accent_wash` and × panel).

| Palette | Theme | accent | accent_hover | accent_text | on_accent | accent_wash | selection |
|---|---|---|---|---|---|---|---|
| **Blue (default)** | light | `2448D8` | `1C3CBF` | `1F40C8` | `FFFFFF` | `E5EBFD` | `2448D8` |
| | dark | `5B7CFF` | `7390FF` | `8EA5FF` | `0B1030` | `222C4F` | `6F8CFF` |
| Indigo | light | `4F46E5` | `4338CA` | `4338CA` | `FFFFFF` | `EAE8FD` | `4F46E5` |
| | dark | `818CF8` | `99A2FA` | `A5B4FC` | `12103A` | `27264F` | `8F98F9` |
| Violet | light | `7C3AED` | `6D28D9` | `6D28D9` | `FFFFFF` | `F1E9FE` | `7C3AED` |
| | dark | `A78BFA` | `B9A2FB` | `C4B5FD` | `1C0F3D` | `2E2550` | `B197FB` |
| Teal | light | `0F766E` | `0D645D` | `0D6B64` | `FFFFFF` | `E0F2F0` | `0F766E` |
| | dark | `2DD4BF` | `4FDCCB` | `5EEAD4` | `042F2B` | `133A37` | `6F8CFF` |
| Graphite | light | `2E3440` | `1F242C` | `2E3440` | `FFFFFF` | `E7E9ED` | `2448D8` |
| | dark | `D5D9E0` | `E4E7EC` | `E7E9ED` | `16181C` | `2E323A` | `6F8CFF` |
| Cardinal | light | `C41E3A` | `A8182F` | `B01A33` | `FFFFFF` | `FBE8EB` | `C41E3A` |
| | dark | `F2555A` | `F57075` | `FF8A8E` | `2A0A0D` | `47212A` | `F46368` |
| Orange | light | `C2410C` | `A6370A` | `B23C0B` | `FFFFFF` | `FDEDE4` | `C2410C` |
| | dark | `FB8B4C` | `FCA06B` | `FDB38A` | `2E1203` | `45281A` | `6F8CFF` |

**Selection:** the selection border must stand out from the diagram ink
(`ink`). When the accent is under 2:1 against the ink, the selection stays
blue: Graphite (light and dark), dark Teal and dark Orange.

Cardinal is close to `danger` (`B8322A` / `F07167`): selection and the primary
button can look like an error. If offered, warn or adjust `danger` in that theme.

### Solarized

Solarized offers its own eight colours. The canonical shade goes on the
selection; the button and text are adjusted towards base02 / white until they
pass 4.5:1 (button × `on_accent`, text × `raised` and × `accent_wash`).
`on_accent` is base3 or base03, whichever contrasts more.

| Colour | Theme | accent | accent_hover | accent_text | on_accent | accent_wash | selection |
|---|---|---|---|---|---|---|---|
| **Blue** | light | `3794D6` | `3189C4` | `1B6C9E` | `002B36` | `DFE7E1` | `268BD2` |
|  | dark | `3794D6` | `4FA1DB` | `6BB0E0` | `002B36` | `0A435D` | `268BD2` |
| Cyan | light | `2AA198` | `26948E` | `1B7272` | `002B36` | `DFEAD8` | `2AA198` |
|  | dark | `2AA198` | `44ACA4` | `66BBB5` | `002B36` | `0A484E` | `2AA198` |
| Green | light | `859900` | `768D08` | `53711A` | `002B36` | `ECE9C3` | `859900` |
|  | dark | `859900` | `94A51F` | `A2B13D` | `002B36` | `214628` | `859900` |
| Yellow | light | `B58900` | `A07F08` | `736919` | `002B36` | `F3E7C3` | `B58900` |
|  | dark | `B58900` | `BE971F` | `C5A338` | `002B36` | `2D4228` | `B58900` |
| Orange | light | `C34A18` | `AC481D` | `A8471E` | `FDF6E3` | `F6DEC6` | `CB4B16` |
|  | dark | `C34A18` | `CA6034` | `DC8561` | `FDF6E3` | `33332E` | `CB4B16` |
| Red | light | `D33230` | `BB3232` | `B63332` | `FDF6E3` | `F8DBCA` | `DC322F` |
|  | dark | `D33230` | `D84B49` | `E87876` | `FDF6E3` | `372D34` | `DC322F` |
| Magenta | light | `C7367E` | `B03677` | `AA3675` | `FDF6E3` | `F7DBD5` | `D33682` |
|  | dark | `C7367E` | `CE4E8D` | `E176AA` | `FDF6E3` | `352E49` | `D33682` |
| Violet | light | `626BB7` | `5765A9` | `5262A2` | `FDF6E3` | `E9E3DF` | `6C71C4` |
|  | dark | `626BB7` | `757DC0` | `9EA1D8` | `FDF6E3` | `1B3C5A` | `6C71C4` |

Solarized issues the palette alone does not solve:

- The current Blue in `theme.rs` fails: button 3.41:1 (light) and 4.08:1
  (dark), text on `accent_wash` 4.30:1. The values above fix it.
- In dark, the ink (`A6B3B3`) is a mid tone and no accent exceeds 2.2:1
  against it. The selection needs another cue (thicker border or a stronger
  `selection_wash`).
- Red is 1.24:1 from `danger`: same warning as Cardinal.
- `menu_heading` (`text_muted` on `raised`) gives 4.44:1 in dark Solarized.

In the mark, the "one" bar uses the `accent` of the active palette (light
variant on a light background, dark variant on a dark one).
