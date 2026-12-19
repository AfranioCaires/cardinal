//! Side panels and modal dialogs hosted by [`crate::workspace::Workspace`].
//!
//! Each submodule owns one panel and adds its `render_*` and action methods to `Workspace` through an `impl` block, so panel state lives in `Workspace::panes` rather than in the panel itself.
//! Panels read the active [`crate::doc::Document`] and edit it only through `Document::edit` or `Document::edit_project`, which keeps undo history uniform.
//! Strings go through `cardinal_i18n::tr!`.
/// The about dialog: version, platform and the update panel.
pub mod about;
pub mod check;
pub mod comments;
/// Comparing the open diagram with an older version and undoing chosen changes.
pub mod compare;
pub mod confirm;
pub mod connect;
pub mod crash;
/// The drawer beside the tool rail, holding what can be added to the diagram: the library and the service icons.
pub mod drawer;
/// The export dialog: format, scope, scale and a preview of the image.
pub mod export;
/// The service icons panel: AWS, Azure, Google Cloud and brand icons to drop on the canvas.
pub mod icons;
/// The layers panel: showing, locking, naming and ordering the diagram's layers.
pub mod layers;
/// The personal shape library: pieces of diagram saved to reuse in any document.
pub mod library;
pub mod palette;
pub mod review;
/// Binding system design shapes to the cloud services they stand for.
pub mod service;
/// The settings dialog: appearance, language and canvas preferences.
pub mod settings;
pub mod side;
pub mod sql;
pub mod syntax;
pub mod text;
/// Live two-way sync between the Text panel and the diagram, and the editor line of the selection.
pub(crate) mod text_sync;
pub mod unsupported;
