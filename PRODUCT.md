# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop (native, cross-platform: Windows, macOS, Linux), plus a WebAssembly build for the browser.

## Stack

Rust + GPUI (Zed's GPU-accelerated UI framework).

## Users

- **Developers, architects and analysts** who draw diagrams as part of their work: database schemas, system design, flows and processes.
- **Data modelers** (developers, DBAs) who design relational schemas, from a conceptual ER diagram to a logical model and SQL.
- **Students and teachers** of database modeling who learned on brModelo and keep using its notation and files.

## Product Purpose

Cardinal is a free, open-source diagramming tool with first-class data modeling. You can:

- draw conceptual ER diagrams (Heuser/Chen notation, with unions and specializations);
- convert them to a logical model through a guided conversion, and keep the two in sync;
- generate SQL DDL and migrations, or reverse-engineer a model from a live database;
- draw flowcharts, activity diagrams, WBS charts and free-form diagrams;
- draw UML class, use case, sequence and state machine diagrams, and export them to Mermaid and PlantUML.

The scope widened on 2026-11-09 from a brModelo successor to a general diagramming tool. Data modeling becomes one mode among many. Next on the roadmap: draw.io support, with its shape libraries including system design, then Excalidraw, implemented natively without a webview.

Success means:

- every brModelo 3 file opens;
- the app is as fast and light as native code;
- diagramming feels as direct as the best tools in the category.

## Positioning

A native, fast, open-source alternative to web diagramming tools. It goes deeper on data modeling (conversion, sync, SQL, migrations, reverse engineering) and reads and writes text formats developers already use: Mermaid, DBML, PlantUML, Prisma, TikZ and its own [text format](docs/text-format.md).

## Operating Context

- Used on personal and work machines, sometimes on modest hardware.
- Former brModelo users have years of `.brM3` (Java-serialized) and `.xml` diagram files. The app must open them.
- Diagrams get exported as images, PDF or text, and pasted into documents, wikis and pull requests.

## Capabilities and Constraints

- **Legacy compatibility is mandatory.** Open `.brM3` files through a native Rust parser of the Java serialization stream (no Java runtime required), and open the legacy `.xml` files and templates.
- **Native format:** `.cardinal` (JSON). Files saved by earlier versions (`.brm4`) still open.
- **Interface languages:** English and Brazilian Portuguese, through `cardinal-i18n`. New languages are a folder of TOML catalogs.
- **Out of scope:** teaching features (exercises, grading, presentation mode) and a database playground. These were removed on 2026-11-09. Other tools in the suite, such as an HTTP client and a database client, are separate projects.
- The detailed inventory of the legacy app is in `docs/legacy-inventory.md`.

## Brand Commitments

- **Name and mark.** The name is **Cardinal**. The name brModelo belongs to the original author: it appears only where it names the legacy file format. The mark is the crow's-foot cardinality symbol, monochrome. The files are in `crates/cardinal/assets/logo/`.
- **Notation.** ER notation follows Heuser and Peter Chen (entities, relationships, attributes, cardinalities, specialization, union, associative entity). It must stay recognizable to anyone who learned it from the textbooks.
- **Visual standard.** The standing preference is the category standard, executed at full fidelity (chosen 2026-11-08 over themed directions). The craft bar, delegated by the user:
  - Zed: native shell, density, keyboard-first, command palette;
  - Figma: canvas plus property inspector;
  - dbdiagram and DataGrip: schema, types, DDL.

  It must not read as a generic web SaaS dashboard, and must not feel childish.
- Light and dark themes are equally first-class and follow the OS.

## Evidence on Hand

- The behaviour of the legacy app: the brModelo 3 source and `docs/legacy-inventory.md`.
- Real legacy data in `crates/cardinal-legacy/fixtures/`: sample diagrams, `Template.brMt`, `Ajuda.brMh` and `autosave.chc`.
- No adoption metrics or testimonials. Do not invent any.

## Product Principles

1. **Never strand a user's work.** Any file made by brModelo 3 or an older Cardinal opens.
2. **Make decisions visible.** Modeling steps, especially the conversion, explain themselves instead of happening silently.
3. **Fast is a feature.** Native startup, a smooth canvas and low memory, even on modest machines.
4. **Text is a first-class view.** Every model can be read and edited as text, and the text round-trips with the diagram.
5. **Clean core.** Port the behaviour, not the legacy workarounds.

## Accessibility & Inclusion

Diagrams must stay legible on projectors and in print, and the whole app must be operable from the keyboard. No formal standard was set.
