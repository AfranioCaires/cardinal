Fonts for the web build (a browser canvas has no system fonts), plus the hand-drawn font every build embeds.

- `Inter-*.ttf`: Inter (SIL OFL 1.1, `Inter-LICENSE.txt`), static instances
  of the variable font at weights 400/500/600, subset to Latin.
- `Inter-SystemAlias.ttf`: Inter Regular under the family name GPUI's web
  text system uses as the system UI font, so text without an explicit
  family still resolves.
- `FiraMono-Medium.ttf`: Fira Mono (SIL OFL 1.1, `FiraMono-LICENSE.txt`),
  subset to Latin.
- `Geist-Regular.ttf`, `Geist-SemiBold.ttf`: Geist by Vercel (SIL OFL 1.1, `Geist-OFL.txt`), the face of titles from 28 px up.
- `AncoliaMono-Regular.ttf`: Ancolia Mono (MIT, `AncoliaMono-LICENSE.txt`), the family of data, values, code and
  identifiers in the interface and in documents.
- `Excalifont-Regular.ttf`: Excalifont by Excalidraw (SIL OFL 1.1, `Excalifont-OFL.txt`), the font of hand-drawn
  diagrams, converted from the WOFF2 Excalidraw serves. Registered on desktop and web and loaded for PNG/PDF export.
  Virgil, Excalidraw's older font, is not shipped: its license is freeware for personal use only, so scenes that
  use it are drawn in Excalifont.
