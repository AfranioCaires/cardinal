---
paths:
  - "crates/cardinal/src/**"
---

# Phone app and desktop

- The phone app (`src/phone.rs`, `src/phone/`) is its own root view. It reuses the model, `Document`, the drawing
  (`canvas::surface`, `render/`), the theme and the kit pieces, and none of the desktop's screens.
- Desktop code never asks whether it runs on a phone: no `if phone`, no narrow-screen branch added for the phone. When
  both apps need a piece, move it out of `Workspace` into a shared one (as `canvas::surface::Surface` and
  `workspace::zoom_at` were) and call it from both.
- Phone screens use 44 px tap targets, read the window insets for the notch and the home indicator, and show no
  keyboard shortcuts.
