# Cardinal

Cardinal is a native, open-source diagramming and data-modeling tool written in Rust with [GPUI](https://www.gpui.rs/).

- Conceptual ER modeling (Heuser/Chen notation): entities, relationships, attributes, specializations and unions.
- Guided conversion from conceptual to logical model, kept in sync afterwards.
- SQL DDL generation and migrations for several dialects, plus reverse engineering from live databases.
- Flowcharts, activity diagrams, WBS and free-form drawings.
- UML class, use case, sequence and state machine diagrams, exported to Mermaid and PlantUML.
- Import and export: Mermaid, DBML, PlantUML, Prisma, TikZ, PNG, SVG and PDF.
- Models as text: a [text format](docs/text-format.md) that round-trips with the diagram.
- Opens files made with brModelo 3 (`.brM3`, `.xml`).
- Runs as a desktop app (Windows, macOS, Linux) and in the browser (WebAssembly).

## Building

```sh
cargo build --release -p cardinal
```

The binary is written to `target/release/cardinal` (`cardinal.exe` on Windows).

On Linux, install the GPUI system dependencies first (Debian/Ubuntu):

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev \
  libx11-xcb-dev libxcb1-dev libfontconfig1-dev libfreetype-dev libssl-dev pkg-config
```

### Web

See [`crates/cardinal/web/README.md`](crates/cardinal/web/README.md).

### Command line

```sh
cardinal --png|--svg|--pdf [--arrange] input output
```

## Portable mode

Put an empty file named `portable` next to the executable. Settings and autosaves are then kept in a `data` folder beside it instead of the user profile, so the app runs from a USB stick.

## Repository layout

| Crate | Role |
|---|---|
| `cardinal-core` | Diagram model, native `.cardinal` format, editing, conversion and sync |
| `cardinal-brmodelo` | Reader for brModelo 3 files |
| `cardinal-sql` | SQL generation and migrations |
| `cardinal-reverse` | Reverse engineering (DDL, live databases) |
| `cardinal-interop` | Mermaid, DBML, PlantUML, Prisma, TikZ and the [text format](docs/text-format.md) |
| `cardinal-analysis` | Model validator and normalization |
| `cardinal-layout` | Automatic layout |
| `cardinal-i18n` | Translation catalogs and lookup |
| `cardinal` | The application (GPUI) and the web build |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
