<p align="center">
  <a href="https://cardinal.afran.io">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme/banner-dark.svg">
      <img src="assets/readme/banner-light.svg" width="100%" alt="Cardinal: diagrams and documents in one native app, on the desktop and in the browser">
    </picture>
  </a>
</p>

<p align="center">
  <a href="https://cardinal.afran.io">Open in the browser</a> ·
  <a href="https://github.com/AfranioCaires/cardinal/releases/latest">Download</a> ·
  <a href="CONTRIBUTING.md">Contributing</a> ·
  <a href="docs/text-format.md">Text format</a>
</p>

Cardinal is a diagram and document editor written in Rust with [GPUI](https://www.gpui.rs/). The desktop app and the
web app share one code base, and every diagram, document and presentation of a project lives in one `.cardinal` file.

- [Highlights](#highlights)
- [Install](#install)
- [Command line](#command-line)
- [Build it yourself](#build-it-yourself)
- [How the code is organized](#how-the-code-is-organized)
- [License](#license)

## Highlights

| | |
|---|---|
| **22 diagram kinds** | Flowcharts, system design, C4, BPMN, data flow, UML, mind maps, org charts, wireframes, whiteboards, conceptual and logical database models, and more |
| **Documents** | Pages with live diagram blocks, figures and cross-links, exported to PDF, Word, HTML and Markdown |
| **Presentations** | Slides built from the diagrams of the same project |
| **Other tools' files** | Opens and saves draw.io, Excalidraw, brModelo 3, Mermaid, PlantUML, DBML, Prisma and SQL; reads Astah, StarUML, UMLet and ArgoUML |
| **Export** | PNG, SVG, PDF, Visio and PowerPoint, plus code from data models: SQL DDL and migrations, Django, SQLAlchemy, Drizzle, EF Core and OpenAPI |
| **Models as text** | A [text format](docs/text-format.md) that round-trips with the diagram, for review in git or for an agent to edit |
| **Everywhere** | Windows, macOS and Linux, and an installable web app that works offline |
| **Languages** | English, Portuguese, Spanish and Italian |

## Install

**On your computer.** Download the [latest release](https://github.com/AfranioCaires/cardinal/releases/latest) for
Windows, macOS or Linux. The app checks for updates on its own.

**In the browser.** Open [cardinal.afran.io](https://cardinal.afran.io). To keep it as an app, choose *Install* in the
browser's menu; it then opens in its own window and works without a connection.

**Portable.** Put an empty file named `portable` next to the executable. Settings and autosaves then stay in a `data`
folder beside it, so Cardinal runs from a USB stick.

## Command line

The same binary works without a window:

```sh
cardinal export diagram.cardinal --png -o diagram.png        # or --svg, --pdf
cardinal describe diagram.cardinal                           # the model as text
cardinal apply diagram.cardinal --text changes.txt -o out.cardinal
cardinal convert schema.sql -o model.cardinal --arrange      # from SQL, Prisma, DBML, Mermaid…
cardinal import-repo ./my-app -o my-app.cardinal             # data models found in a repository
```

Add `--json` for output a script can read.

## Build it yourself

You need [Rust](https://rustup.rs) (stable).

```sh
cargo build --release -p cardinal
```

The binary is written to `target/release/cardinal` (`cardinal.exe` on Windows). On Debian or Ubuntu, install GPUI's
system libraries first:

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev \
  libx11-xcb-dev libxcb1-dev libfontconfig1-dev libfreetype-dev libssl-dev pkg-config
```

The web app is built with Vite; see [`crates/cardinal/web/README.md`](crates/cardinal/web/README.md).

## How the code is organized

| Crate | Role |
|---|---|
| `cardinal` | The app: canvas, panels and shell, on the desktop and in the browser |
| `cardinal-core` | The model, editing, geometry, routing and the `.cardinal` format |
| `cardinal-layout` | Automatic layout |
| `cardinal-paper` | Documents, compiled to PDF and written as Word, HTML and Markdown |
| `cardinal-sql`, `cardinal-reverse` | SQL generation and migrations; reverse engineering from DDL, Prisma and live databases |
| `cardinal-analysis` | Model validation and normalization |
| `cardinal-interop` | Mermaid, DBML, PlantUML, Prisma, TikZ and the text format |
| `cardinal-drawio`, `cardinal-excalidraw`, `cardinal-brmodelo`, `cardinal-astah`, `cardinal-uml` | Other tools' formats |
| `cardinal-office` | Visio and PowerPoint export |
| `cardinal-readers` | The containers those tools save in: ZIP, SQLite, XML and Java serialization |
| `cardinal-i18n` | Translation catalogs |
| `cardinal-perf` | Performance measurement |

`AGENTS.md` has the rules every change follows, for people and coding agents alike.

## License

[GPL-3.0](LICENSE).
