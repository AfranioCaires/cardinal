//! Generic readers for the files that modeling tools save in, with no knowledge of any tool.
//!
//! - [`zip`]: entries of ZIP archives (Astah `.asta`, ArgoUML `.zargo`, Astah SysML `.axmz`).
//! - [`sqlite`] and [`jet`]: table rows of SQLite and Microsoft Jet databases, as [`table::Rows`].
//! - [`xml`]: a small XML tree parser; [`text`] decodes bytes that are not always UTF-8.
//! - [`javaser`]: Java Object Serialization streams (brModelo 3, Astah).
//!
//! Everything is plain Rust over byte slices, so it builds for the web too.

pub mod javaser;
pub mod jet;
pub mod sqlite;
pub mod table;
pub mod text;
pub mod xml;
pub mod zip;
