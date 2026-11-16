---
paths:
  - "crates/cardinal/src/**/*.rs"
---

# GPUI (the `cardinal` crate)

The crate uses `gpui-pre` (pinned in `crates/cardinal/Cargo.toml`) and `gpui-component`.

## Context and windows

- `App` is the root context. `Context<T>` is what you get while updating an `Entity<T>`, and it derefs to `App`.
  `AsyncApp` is what `cx.spawn` gives you, and it can be held across awaits.
- Name the context `cx` and the window `window`. `window` comes before `cx`, and callbacks come after `cx`.

## Entities

- Inside `entity.update(cx, |this, cx| …)`, use the inner `cx`, never the outer one.
- Never update an entity while it is already being updated: it panics. This happens when a listener calls back into
  the entity that is rendering.
- `WeakEntity::update` returns `Result`, so a released entity is an error, not a panic. Prefer
  `if let Some(entity) = weak.upgrade() { entity.update(cx, …) }` over discarding that `Result`.
- Call `cx.notify()` whenever state that `render` reads changes. A missing notify shows up as a UI that only refreshes
  on the next mouse move.

## Async

- Foreground work goes in `cx.spawn(async move |this, cx| …)`, background work in `cx.background_spawn(…)`.
- A dropped `Task` is cancelled. Await it, `.detach()` it, `.detach_and_log_err(cx)` it, or store it in a field.

## Views and input

- Wire element handlers to the view with `cx.listener(|this, event, window, cx| …)`.
- For conditional attributes or children, use `.when(cond, |this| …)` and `.when_some(option, |this, value| …)`.
- Colors and sizes come from the theme tokens (`crate::theme`). See `DESIGN.md` before adding a color or a component.

## Where things go

- Model changes go through `Document::edit` (or `Workspace::edit_doc`), so undo, autosave and the dirty flag keep
  working. Never mutate `doc.diagram` directly from a view.
- Status messages go through `Workspace::say(text, Tone)`, with `tr!` text.
