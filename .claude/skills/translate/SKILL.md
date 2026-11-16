---
name: translate
description: Add a tr! key with its English text to every Cardinal catalog, translated.
argument-hint: "<area.key> <English text>"
arguments: [key, text]
disable-model-invocation: true
context: fork
agent: translator
---

Add the key `$key` with the English text "$text" to every catalog. The area is the part of the key before the first
dot, and it names the file (`<area>.toml`). If the text has `{placeholders}`, keep them as they are in every
language.

Then show where the key was added and its pt-BR translation.
