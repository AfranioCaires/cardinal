# Plugins

Cardinal is meant to grow through what other people add to it: a format it doesn't read yet, a set of shapes, a
pack of templates, a language. This page describes how that works today and where it is going.

## What a plugin can add

| Kind | What it brings | Runs code | Status |
| --- | --- | --- | --- |
| Format | Opening and saving a file format, such as PlantUML or Lucidchart | Yes, sandboxed | Contract ready; built-in formats use it |
| Shapes | A named set of shapes with their icons | No | Planned |
| Templates | Diagrams offered on the start screen | No | Planned |
| Language | A translation of the interface | No | Planned |

Plugins never add panels, menus or buttons of their own. Everything they bring shows up in the places that already
exist: the open and save dialogs, the shape rail, the start screen and the language list. That keeps the interface
consistent and keeps a plugin from breaking the editor.

## Formats

A format is anything that implements the `Format` trait of the `cardinal-plugin` crate:

```rust
pub trait Format: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> String;
    fn extensions(&self) -> Vec<String>;
    fn recognizes(&self, bytes: &[u8], ext: &str) -> bool;
    fn read(&self, bytes: &[u8], name: &str) -> Result<Vec<Opened>, String>;
    fn write(&self, project: &Project, active: &Diagram) -> Option<Result<Vec<u8>, String>>;
}
```

A format only speaks in `Project`s, the same model the editor and the native `.cardinal` file use. It never sees the
editor. `read` returns one or more documents, each with an `Origin` that says what saving it should do: write it back
(`Own`), ask for a new file because it came from a picture (`Picture`), or ask for a new file because it was imported
from another program (`Imported`, with a label and the warnings of the import).

The formats live in a `Registry`, tried in order when a file is opened. Cardinal's own formats are registered the same
way a plugin's is: the native file, pictures with a diagram inside, Excalidraw, draw.io and the files of the old Java
app (`crates/cardinal/src/formats.rs`). Opening a file, saving it and the filters of the open dialog all come from the
registry, so a new format needs no change anywhere else.

## Format plugins

Plugins from the community run as WebAssembly modules in a sandbox. A module gets bytes in and gives bytes out; it has
no access to files, the network, the clock or anything else on the machine. A module that runs too long is stopped.

The module exports:

| Export | Signature | Meaning |
| --- | --- | --- |
| `cardinal_alloc` | `(len: i32) -> i32` | Memory for Cardinal to write the input into |
| `cardinal_recognizes` | `(ptr: i32, len: i32) -> i32` | 1 when the bytes are in this format |
| `cardinal_read` | `(ptr: i32, len: i32) -> i64` | The project as JSON, as `ptr << 32 \| len` |
| `cardinal_write` | `(ptr: i32, len: i32) -> i64` | The file, given the project as JSON |

The JSON is the native file format (see `cardinal_core::format`), so a plugin can be written in any language that
compiles to WebAssembly and reads JSON.

Next to the module sits a manifest, `plugin.toml`:

```toml
id = "plantuml"
name = "PlantUML"
version = "0.1.0"
extensions = ["puml", "plantuml"]
module = "plantuml.wasm"
```

Plugins are installed by putting their folder in the `plugins` folder of Cardinal's settings. They are registered after
the built-in formats, so they can't take over a file Cardinal already reads, and before the fallback that tries the
files of the old Java app.

## Data plugins

Shapes, templates and languages are plain files with a manifest and no code: SVG icons, `.cardinal` diagrams and the
same TOML catalogs the built-in languages use (`crates/cardinal-i18n/locales`). They are read once at startup.

## Roadmap

1. Done: the `Format` contract and registry, with every built-in file format going through it.
2. Next: the WebAssembly runtime for format plugins. This needs a WebAssembly interpreter as a new dependency
   (`wasmi`, which also runs in the web build), and loading plugins from the settings folder.
3. Then: the imports that read into a model (SQL, Mermaid, Prisma, BPMN) and the text exports move onto the same
   registry.
4. Then: data plugins. The shape catalogue, the templates and the languages are fixed at build time today and become
   registries the same way.
