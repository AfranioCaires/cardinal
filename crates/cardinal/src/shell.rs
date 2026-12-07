//! Window chrome around the canvas: title bar with the workspace, project and item path, tool rail, project panel,
//! status bar, start screen and the app and context menus.
//!
//! Everything here is a `render_*` method on [`crate::workspace::Workspace`] plus the small amount of state it needs (`app_menu`).
//! The shell reads the workspace but performs actions by running a [`crate::commands::Cmd`], so menus, shortcuts and the palette share one code path.
pub mod appearance;
pub mod appmenu;
/// Hosts the workspace's modal dialogs on the kit's dialog.
pub mod modal;
pub mod models;
/// First-run setup: language, look and canvas, one question per screen.
pub mod onboarding;
/// The project panel: the open project's diagrams with their views, and its documents.
pub mod project_panel;
pub mod rail;
/// The rail mode cards of the settings dialog, each with a miniature of the rail.
pub mod railmode;
/// The start screen shown when no document is open: templates by category and recent files.
pub mod start;
pub mod status;
pub mod titlebar;
pub mod toast;
pub mod views;
